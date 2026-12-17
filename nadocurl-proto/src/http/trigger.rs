//! Transport-blind Nado Trigger Service v1 execute and query operations
//! (`POST /trigger/v1/execute` and `POST /trigger/v1/query`).

use std::boxed::Box;

use nadocurl_types::{
  Empty, InvalidSignatureHexError, TriggerKind, Utf8Bytes,
  gateway::execute::CancelOrdersResponse,
  trigger::{
    CancelProductTriggerOrdersExecute, CancelTriggerOrdersExecute, ListTriggerOrdersQuery,
    ListTriggerOrdersResponse, ListTwapExecutionsQuery, ListTwapExecutionsResponse,
    PlaceTriggerOrderExecute, TriggerCriteria, TriggerExecute, UpdateDependencyExecute,
  },
};
use serde::Serialize;
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_gateway_response, decode_gateway_void,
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
  type Response = Empty;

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
        if time.interval() == 0 {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "TWAP time_trigger interval must be greater than zero",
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
    decode_gateway_void(status, body, codec)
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
  type Response = CancelOrdersResponse;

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
    validate_sig(self.execute.signature())?;
    let weight = u32::try_from(tx.digests().len()).unwrap_or(u32::MAX);
    encode_trigger_execute(
      &TriggerExecute::CancelOrders(self.execute.clone()),
      weight,
      true,
      codec,
    )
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
  type Response = CancelOrdersResponse;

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
      true,
      codec,
    )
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

/// Updates or detaches a conditional trigger order's parent dependency (`POST /trigger/v1/execute`).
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
      true,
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
