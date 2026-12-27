//! Transport-blind Nado Trigger Service v1 execute and query operations
//! (`POST /trigger/v1/execute` and `POST /trigger/v1/query`).

use std::boxed::Box;

use nadocurl_types::{
  Empty, EnvelopeError, GatewayResponse, InvalidSignatureHexError, TriggerKind, Utf8Bytes,
  gateway::execute::PlaceOrderResponse,
  trigger::{
    CancelProductTriggerOrdersExecute, CancelTriggerOrdersExecute, ListTriggerOrdersQuery,
    ListTriggerOrdersResponse, ListTwapExecutionsQuery, ListTwapExecutionsResponse,
    PlaceTriggerOrderExecute, PlaceTriggerOrderResponse, TriggerCancelResponse, TriggerCriteria,
    TriggerExecute, TriggerRoutingMode, UpdateDependencyExecute,
  },
};
use serde::Serialize;
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, http::is_success_status};
use vitrina::View;

use crate::{
  error::{ApiErrorResponse, DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_gateway_optional_response,
    decode_gateway_response, decode_gateway_void, decode_nado_error,
  },
  network::EndpointService,
  rate_limit::RateLimitBucket,
};

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum TriggerQueryWire<'a> {
  ListTriggerOrders(&'a ListTriggerOrdersQuery),
  ListTwapExecutions(&'a ListTwapExecutionsQuery),
}

fn validate_sig(sig: &nadocurl_types::SignatureHex) -> Result<(), EncodeError> {
  if !sig.is_valid() {
    return Err(EncodeError::InvalidSignatureHex(
      InvalidSignatureHexError::new(),
    ));
  }
  Ok(())
}

fn encode_trigger_execute<C: JsonCodec>(
  exec: &TriggerExecute,
  weight: u32,
  idempotent: bool,
  codec: &C,
) -> Result<EncodedRequest, EncodeError> {
  let bytes = codec.encode_vec(exec)?;
  Ok(EncodedRequest::new(
    EndpointService::TriggerV1,
    HttpMethod::Post,
    Utf8Bytes::from_static("/execute"),
    EncodedBody::Json(bytes),
    AuthRequirement::Eip712Signed,
    RateLimitBucket::WalletExecute,
    weight,
    idempotent,
  ))
}

/// Places a conditional TP/SL or TWAP trigger order (`POST /trigger/v1/execute`, max 25 pending
/// per product per subaccount).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceTriggerOrder {
  /// Signed trigger order execute payload.
  execute: PlaceTriggerOrderExecute,
}

impl From<PlaceTriggerOrderExecute> for PlaceTriggerOrder {
  #[inline]
  fn from(execute: PlaceTriggerOrderExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for PlaceTriggerOrder {
  type Response = PlaceTriggerOrderResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let appendix = self.execute.order().appendix();
    appendix.validate()?;
    let kind = appendix.trigger_kind();
    if kind == TriggerKind::None {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "place_trigger_order appendix must specify a non-None trigger_kind",
      )));
    }
    match (self.execute.trigger(), kind) {
      (TriggerCriteria::TimeTrigger(time), TriggerKind::Twap | TriggerKind::RandomizedTwap) => {
        if (kind == TriggerKind::RandomizedTwap) != time.amounts().is_some() {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "TWAP custom amounts must match the appendix trigger kind",
          )));
        }
        if !(1..=3_600).contains(&time.interval()) {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "TWAP interval must be between 1 and 3600 seconds",
          )));
        }
        let count = appendix
          .twap_params()
          .expect("TWAP appendix has parameters")
          .twap_times();
        if !(1..=500).contains(&count) || u64::from(count - 1) * time.interval() > 86_400 {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "TWAP count or duration is out of range",
          )));
        }
        let total = self.execute.order().amount().raw();
        if let Some(amounts) = time.amounts() {
          if amounts.len() != count as usize {
            return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
              "TWAP amounts must match the execution count",
            )));
          }
          let mut sum = 0_i128;
          for amount in amounts {
            let raw = amount.raw();
            if raw == 0 || raw.signum() != total.signum() {
              return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
                "TWAP amounts must be non-zero and have the order's sign",
              )));
            }
            sum = sum.checked_add(raw).ok_or_else(|| {
              EncodeError::InvalidParameter(Utf8Bytes::from_static("TWAP amounts overflow"))
            })?;
          }
          if sum != total {
            return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
              "TWAP amounts must sum to the order amount",
            )));
          }
        } else if total % i128::from(count) != 0 {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "TWAP order amount must divide evenly across executions",
          )));
        }
      }
      (TriggerCriteria::TimeTrigger(_), _) => {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "time_trigger criteria requires TWAP or RandomizedTwap appendix trigger_kind",
        )));
      }
      (_, TriggerKind::Twap | TriggerKind::RandomizedTwap) => {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "TWAP appendix trigger_kind requires TimeTrigger criteria",
        )));
      }
      _ => {}
    }
    if matches!(
      self.execute.routing_mode(),
      Some(TriggerRoutingMode::OtcOnly | TriggerRoutingMode::SmartRouter)
    ) && (!matches!(self.execute.trigger(), TriggerCriteria::PriceTrigger(_))
      || appendix.order_type().is_post_only()
      || self.execute.borrow_margin().is_some()
      || self.execute.spot_leverage() == Some(false)
      || (self.execute.spot_leverage() == Some(true)
        && (appendix.is_isolated() || appendix.is_reduce_only()))
      || (!appendix.is_isolated() && appendix.value() != 0))
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "routing mode is incompatible with the trigger order",
      )));
    }
    if !self.execute.order().price_x18().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "place_trigger_order price_x18 must be positive",
      )));
    }
    if self.execute.order().amount().is_zero() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "place_trigger_order amount must be non-zero",
      )));
    }
    validate_sig(self.execute.signature())?;
    encode_trigger_execute(
      &TriggerExecute::PlaceOrder(Box::new(self.execute.clone())),
      1,
      false,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    if !is_success_status(status) {
      return Err(decode_nado_error(status, body, codec));
    }
    let envelope: GatewayResponse<PlaceOrderResponse> = codec.decode_slice(body)?;
    let id = envelope.id();
    let data = envelope.into_data().map_err(|err| match err {
      EnvelopeError::Api(api_err) => DecodeError::Api(ApiErrorResponse::new(status, api_err)),
      other => DecodeError::Envelope(other),
    })?;
    Ok(PlaceTriggerOrderResponse::new(data.digest(), id))
  }
}

/// Cancels specific trigger orders by digest (`POST /trigger/v1/execute`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelTriggerOrders {
  /// Signed trigger cancellation payload.
  execute: CancelTriggerOrdersExecute,
}

impl From<CancelTriggerOrdersExecute> for CancelTriggerOrders {
  #[inline]
  fn from(execute: CancelTriggerOrdersExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for CancelTriggerOrders {
  type Response = Option<TriggerCancelResponse>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let tx = self.execute.tx();
    if tx.digests().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_trigger_orders digests must not be empty",
      )));
    }
    if tx.product_ids().len() != tx.digests().len() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_trigger_orders product_ids and digests length mismatch",
      )));
    }
    if self.execute.required_unfilled_amount().is_some() && tx.digests().len() != 1 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "required_unfilled_amount requires exactly one digest",
      )));
    }
    validate_sig(self.execute.signature())?;
    let weight = u32::try_from(tx.digests().len()).unwrap_or(u32::MAX);
    encode_trigger_execute(
      &TriggerExecute::CancelOrders(self.execute.clone()),
      weight,
      false,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_optional_response(status, body, codec)
  }
}

/// Cancels all trigger orders on specified products (`POST /trigger/v1/execute`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelProductTriggerOrders {
  /// Signed bulk trigger cancellation payload.
  execute: CancelProductTriggerOrdersExecute,
}

impl From<CancelProductTriggerOrdersExecute> for CancelProductTriggerOrders {
  #[inline]
  fn from(execute: CancelProductTriggerOrdersExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for CancelProductTriggerOrders {
  type Response = Option<TriggerCancelResponse>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_sig(self.execute.signature())?;
    let len = self.execute.tx().product_ids().len();
    let weight = if len == 0 {
      50
    } else {
      u32::try_from(len).unwrap_or(u32::MAX).saturating_mul(5)
    };
    encode_trigger_execute(
      &TriggerExecute::CancelProductOrders(self.execute.clone()),
      weight,
      false,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_optional_response(status, body, codec)
  }
}

/// Updates a conditional trigger order's parent dependency (`POST /trigger/v1/execute`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct UpdateTriggerDependency {
  /// Signed dependency update execute payload.
  execute: UpdateDependencyExecute,
}

impl From<UpdateDependencyExecute> for UpdateTriggerDependency {
  #[inline]
  fn from(execute: UpdateDependencyExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for UpdateTriggerDependency {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_sig(self.execute.signature())?;
    encode_trigger_execute(
      &TriggerExecute::UpdateDependency(self.execute.clone()),
      1,
      false,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_void(status, body, codec)
  }
}

/// Queries authenticated trigger orders (`POST /trigger/v1/query`, `type = "list_trigger_orders"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ListTriggerOrders {
  /// EIP-712 signed list trigger orders query payload.
  query: ListTriggerOrdersQuery,
}

impl From<ListTriggerOrdersQuery> for ListTriggerOrders {
  #[inline]
  fn from(query: ListTriggerOrdersQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for ListTriggerOrders {
  type Response = ListTriggerOrdersResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_sig(self.query.signature())?;
    let bytes = codec.encode_vec(&TriggerQueryWire::ListTriggerOrders(&self.query))?;
    Ok(EncodedRequest::new(
      EndpointService::TriggerV1,
      HttpMethod::Post,
      Utf8Bytes::from_static("/query"),
      EncodedBody::Json(bytes),
      AuthRequirement::Eip712Signed,
      RateLimitBucket::StandardIp,
      2,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_response(status, body, codec)
  }
}

/// Queries individual slice executions of a TWAP trigger order
/// (`POST /trigger/v1/query`, `type = "list_twap_executions"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ListTwapExecutions {
  /// Parent TWAP order digest query.
  query: ListTwapExecutionsQuery,
}

impl From<ListTwapExecutionsQuery> for ListTwapExecutions {
  #[inline]
  fn from(query: ListTwapExecutionsQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for ListTwapExecutions {
  type Response = ListTwapExecutionsResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let bytes = codec.encode_vec(&TriggerQueryWire::ListTwapExecutions(&self.query))?;
    Ok(EncodedRequest::new(
      EndpointService::TriggerV1,
      HttpMethod::Post,
      Utf8Bytes::from_static("/query"),
      EncodedBody::Json(bytes),
      AuthRequirement::Public,
      RateLimitBucket::StandardIp,
      2,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_response(status, body, codec)
  }
}
