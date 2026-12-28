//! Transport-blind Nado Gateway v1 signed execute operations (`POST /execute`).

use std::boxed::Box;

use nadocurl_types::{
  Empty, InvalidSignatureHexError, Utf8Bytes,
  gateway::execute::{
    AddOrderSignerExecute, BurnNlpExecute, CancelAndPlaceExecute, CancelOrdersExecute,
    CancelOrdersResponse, CancelProductOrdersExecute, Cancellation, DeleteOrderSignerExecute,
    GatewayExecute, LinkSignerExecute, LiquidateSubaccountExecute, MintNlpExecute,
    PlaceOrderExecute, PlaceOrderResponse, PlaceOrdersExecute, PlaceOrdersResponse,
    TransferQuoteExecute, TransferQuoteV2Execute, WithdrawCollateralExecute,
    WithdrawCollateralV2Execute,
  },
};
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

fn validate_signature(sig: &nadocurl_types::SignatureHex) -> Result<(), EncodeError> {
  if !sig.is_valid() {
    return Err(EncodeError::InvalidSignatureHex(
      InvalidSignatureHexError::new(),
    ));
  }
  Ok(())
}

fn validate_place_order_execute(exec: &PlaceOrderExecute) -> Result<(), EncodeError> {
  exec.order().appendix().validate()?;
  if !exec.order().price_x18().is_positive() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "place_order price_x18 must be positive",
    )));
  }
  if exec.order().amount().is_zero() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "place_order amount must be non-zero",
    )));
  }
  validate_signature(exec.signature())
}

fn place_order_weight(exec: &PlaceOrderExecute) -> u32 {
  if exec.spot_leverage() == Some(false) {
    20
  } else {
    1
  }
}

fn withdrawal_weight(spot_leverage: Option<bool>) -> u32 {
  if spot_leverage == Some(false) { 20 } else { 10 }
}

fn validate_cancellation(
  tx: &Cancellation,
  required_unfilled: Option<nadocurl_types::I128X18>,
) -> Result<(), EncodeError> {
  if tx.digests().is_empty() || tx.product_ids().len() != tx.digests().len() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "cancellation requires matching non-empty product_ids and digests",
    )));
  }
  if required_unfilled.is_some() && tx.digests().len() != 1 {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "required_unfilled_amount requires exactly one digest",
    )));
  }
  Ok(())
}

/// Validates a Gateway execute before HTTP encoding or WebSocket enqueue.
pub(crate) fn validate_gateway_execute(execute: &GatewayExecute) -> Result<(), EncodeError> {
  match execute {
    GatewayExecute::PlaceOrder(order) => validate_place_order_execute(order),
    GatewayExecute::PlaceOrders(batch) => {
      let orders = batch.orders();
      if orders.is_empty() || orders.len() > 50 {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "place_orders must contain between 1 and 50 orders",
        )));
      }
      let sender = orders[0].order().sender();
      for order in orders {
        validate_place_order_execute(order)?;
        if order.order().sender() != sender {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "place_orders orders must have the same sender",
          )));
        }
      }
      Ok(())
    }
    GatewayExecute::CancelOrders(cancel) => {
      validate_cancellation(cancel.tx(), cancel.required_unfilled_amount())?;
      validate_signature(cancel.signature())
    }
    GatewayExecute::CancelProductOrders(cancel) => validate_signature(cancel.signature()),
    GatewayExecute::CancelAndPlace(replace) => {
      validate_cancellation(replace.cancel_tx(), replace.required_unfilled_amount())?;
      validate_signature(replace.cancel_signature())?;
      validate_place_order_execute(replace.place_order())
    }
    GatewayExecute::WithdrawCollateral(exec) => {
      check_withdraw(exec)?;
      validate_signature(exec.signature())
    }
    GatewayExecute::WithdrawCollateralV2(exec) => {
      check_withdraw_v2(exec)?;
      validate_signature(exec.signature())
    }
    GatewayExecute::TransferQuote(exec) => {
      check_transfer(exec)?;
      validate_signature(exec.signature())
    }
    GatewayExecute::TransferQuoteV2(exec) => {
      check_transfer_v2(exec)?;
      validate_signature(exec.signature())
    }
    GatewayExecute::LiquidateSubaccount(exec) => {
      check_liquidate(exec)?;
      validate_signature(exec.signature())
    }
    GatewayExecute::MintNlp(exec) => {
      check_mint_nlp(exec)?;
      validate_signature(exec.signature())
    }
    GatewayExecute::BurnNlp(exec) => {
      check_burn_nlp(exec)?;
      validate_signature(exec.signature())
    }
    GatewayExecute::LinkSigner(exec) => validate_signature(exec.signature()),
    GatewayExecute::AddOrderSigner(exec) => validate_signature(exec.signature()),
    GatewayExecute::DeleteOrderSigner(exec) => validate_signature(exec.signature()),
    _ => Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "unsupported Gateway execute",
    ))),
  }
}

fn encode_gateway_execute<C: JsonCodec>(
  execute: &GatewayExecute,
  weight: u32,
  idempotent: bool,
  codec: &C,
) -> Result<EncodedRequest, EncodeError> {
  validate_gateway_execute(execute)?;
  let bytes = codec.encode_vec(execute)?;
  Ok(EncodedRequest::new(
    EndpointService::GatewayV1,
    HttpMethod::Post,
    Utf8Bytes::from_static("/execute"),
    EncodedBody::Json(bytes),
    AuthRequirement::Eip712Signed,
    RateLimitBucket::WalletExecute,
    weight,
    idempotent,
  ))
}

/// Submits a single signed order (`place_order`, wallet weight `1` with spot leverage, `20`
/// without).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceOrder {
  /// Signed order execute payload.
  execute: PlaceOrderExecute,
}

impl From<PlaceOrderExecute> for PlaceOrder {
  #[inline]
  fn from(execute: PlaceOrderExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for PlaceOrder {
  type Response = PlaceOrderResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_place_order_execute(&self.execute)?;
    let weight = place_order_weight(&self.execute);
    encode_gateway_execute(
      &GatewayExecute::PlaceOrder(Box::new(self.execute.clone())),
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
    decode_gateway_response(status, body, codec)
  }
}

/// Submits a batch of signed orders (`place_orders`, incurs 50 ms sequencer batch penalty).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceOrders {
  /// Batch signed orders execute payload.
  execute: PlaceOrdersExecute,
}

impl From<PlaceOrdersExecute> for PlaceOrders {
  #[inline]
  fn from(execute: PlaceOrdersExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for PlaceOrders {
  type Response = PlaceOrdersResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.execute.orders().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "place_orders batch must not be empty",
      )));
    }
    let mut weight = 0_u32;
    for order in self.execute.orders() {
      validate_place_order_execute(order)?;
      weight = weight.saturating_add(place_order_weight(order));
    }
    encode_gateway_execute(
      &GatewayExecute::PlaceOrders(self.execute.clone()),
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
    let mut response: PlaceOrdersResponse = decode_gateway_response(status, body, codec)?;
    response.reconcile(self.execute.orders().len());
    Ok(response)
  }
}

/// Cancels specific resting orders by digest (`cancel_orders`, wallet weight `len(digests)`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelOrders {
  /// Signed cancellation execute payload.
  execute: CancelOrdersExecute,
}

impl From<CancelOrdersExecute> for CancelOrders {
  #[inline]
  fn from(execute: CancelOrdersExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for CancelOrders {
  type Response = CancelOrdersResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let tx = self.execute.tx();
    if tx.digests().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_orders digests must not be empty",
      )));
    }
    if tx.product_ids().len() != tx.digests().len() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_orders product_ids and digests length mismatch",
      )));
    }
    validate_signature(self.execute.signature())?;
    let weight = u32::try_from(tx.digests().len()).unwrap_or(u32::MAX);
    encode_gateway_execute(
      &GatewayExecute::CancelOrders(self.execute.clone()),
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
    decode_gateway_response(status, body, codec)
  }
}

/// Bulk cancels all orders on specified products (`cancel_product_orders`, wallet weight
/// `5 * len(product_ids)` or `50` when `product_ids` is empty to cancel all products).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelProductOrders {
  /// Signed bulk cancellation execute payload.
  execute: CancelProductOrdersExecute,
}

impl From<CancelProductOrdersExecute> for CancelProductOrders {
  #[inline]
  fn from(execute: CancelProductOrdersExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for CancelProductOrders {
  type Response = CancelOrdersResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_signature(self.execute.signature())?;
    let ids_len = self.execute.tx().product_ids().len();
    let weight = if ids_len == 0 {
      50
    } else {
      u32::try_from(ids_len).unwrap_or(u32::MAX).saturating_mul(5)
    };
    encode_gateway_execute(
      &GatewayExecute::CancelProductOrders(self.execute.clone()),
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
    decode_gateway_response(status, body, codec)
  }
}

/// Atomically cancels existing orders and places a replacement (`cancel_and_place`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelAndPlace {
  /// Signed cancel-and-place execute payload.
  execute: CancelAndPlaceExecute,
}

impl From<CancelAndPlaceExecute> for CancelAndPlace {
  #[inline]
  fn from(execute: CancelAndPlaceExecute) -> Self {
    Self { execute }
  }
}

impl HttpOperation for CancelAndPlace {
  type Response = PlaceOrderResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let cancel = self.execute.cancel_tx();
    if cancel.digests().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_and_place cancel_tx digests must not be empty",
      )));
    }
    if cancel.product_ids().len() != cancel.digests().len() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_and_place product_ids and digests length mismatch",
      )));
    }
    validate_signature(self.execute.cancel_signature())?;
    validate_place_order_execute(self.execute.place_order())?;
    let cancel_weight = u32::try_from(cancel.digests().len()).unwrap_or(u32::MAX);
    let weight = cancel_weight.saturating_add(place_order_weight(self.execute.place_order()));
    encode_gateway_execute(
      &GatewayExecute::CancelAndPlace(Box::new(self.execute.clone())),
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
    decode_gateway_response(status, body, codec)
  }
}

macro_rules! void_execute_op {
  (
    $(#[$meta:meta])*
    $op:ident($inner:ty),
    variant = $variant:ident,
    weight = $weight:expr,
    boxed = false,
    check_nonzero = $check:ident
  ) => {
    $(#[$meta])*
    #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
    #[view(new(const, attrs(inline)), get(const, attrs(inline)))]
    pub struct $op {
      /// Signed execute payload.
      execute: $inner,
    }

    impl From<$inner> for $op {
      #[inline]
      fn from(execute: $inner) -> Self {
        Self { execute }
      }
    }

    impl HttpOperation for $op {
      type Response = Empty;

      fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
        $check(&self.execute)?;
        validate_signature(self.execute.signature())?;
        encode_gateway_execute(
          &GatewayExecute::$variant(self.execute.clone()),
          ($weight)(&self.execute),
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
  };
  (
    $(#[$meta:meta])*
    $op:ident($inner:ty),
    variant = $variant:ident,
    weight = $weight:expr,
    boxed = true,
    check_nonzero = $check:ident
  ) => {
    $(#[$meta])*
    #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
    #[view(new(const, attrs(inline)), get(const, attrs(inline)))]
    pub struct $op {
      /// Signed execute payload.
      execute: $inner,
    }

    impl From<$inner> for $op {
      #[inline]
      fn from(execute: $inner) -> Self {
        Self { execute }
      }
    }

    impl HttpOperation for $op {
      type Response = Empty;

      fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
        $check(&self.execute)?;
        validate_signature(self.execute.signature())?;
        encode_gateway_execute(
          &GatewayExecute::$variant(Box::new(self.execute.clone())),
          ($weight)(&self.execute),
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
  };
}

fn check_withdraw(e: &WithdrawCollateralExecute) -> Result<(), EncodeError> {
  if e.tx().amount().is_zero() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "withdraw_collateral amount must be non-zero",
    )));
  }
  Ok(())
}

fn check_withdraw_v2(e: &WithdrawCollateralV2Execute) -> Result<(), EncodeError> {
  if e.tx().amount().is_zero() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "withdraw_collateral_v2 amount must be non-zero",
    )));
  }
  Ok(())
}

fn check_transfer(e: &TransferQuoteExecute) -> Result<(), EncodeError> {
  if e.tx().amount().is_zero() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "transfer_quote amount must be non-zero",
    )));
  }
  Ok(())
}

fn check_transfer_v2(e: &TransferQuoteV2Execute) -> Result<(), EncodeError> {
  if e.tx().amount().is_zero() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "transfer_quote_v2 amount must be non-zero",
    )));
  }
  Ok(())
}

fn check_liquidate(e: &LiquidateSubaccountExecute) -> Result<(), EncodeError> {
  if e.tx().amount().is_zero() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "liquidate_subaccount amount must be non-zero",
    )));
  }
  Ok(())
}

fn check_mint_nlp(e: &MintNlpExecute) -> Result<(), EncodeError> {
  if e.tx().quote_amount().is_zero() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "mint_nlp quote_amount must be non-zero",
    )));
  }
  Ok(())
}

fn check_burn_nlp(e: &BurnNlpExecute) -> Result<(), EncodeError> {
  if e.tx().nlp_amount().is_zero() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "burn_nlp nlp_amount must be non-zero",
    )));
  }
  Ok(())
}

fn check_noop<T>(_: &T) -> Result<(), EncodeError> {
  Ok(())
}

void_execute_op!(
  /// Withdraws collateral v1 (`withdraw_collateral`, wallet weight `10`, or `20` without spot leverage).
  WithdrawCollateralOp(WithdrawCollateralExecute),
  variant = WithdrawCollateral,
  weight = |exec: &WithdrawCollateralExecute| withdrawal_weight(exec.spot_leverage()),
  boxed = false,
  check_nonzero = check_withdraw
);

void_execute_op!(
  /// Withdraws collateral v2 (`withdraw_collateral_v2`, wallet weight `10`, or `20` without spot leverage).
  WithdrawCollateralV2Op(WithdrawCollateralV2Execute),
  variant = WithdrawCollateralV2,
  weight = |exec: &WithdrawCollateralV2Execute| withdrawal_weight(exec.spot_leverage()),
  boxed = false,
  check_nonzero = check_withdraw_v2
);

void_execute_op!(
  /// Transfers quote collateral v1 between subaccounts (`transfer_quote`, wallet weight `10`).
  TransferQuoteOp(TransferQuoteExecute),
  variant = TransferQuote,
  weight = |_| 10,
  boxed = false,
  check_nonzero = check_transfer
);

void_execute_op!(
  /// Transfers quote collateral v2 between subaccounts (`transfer_quote_v2`, wallet weight `10`).
  TransferQuoteV2Op(TransferQuoteV2Execute),
  variant = TransferQuoteV2,
  weight = |_| 10,
  boxed = false,
  check_nonzero = check_transfer_v2
);

void_execute_op!(
  /// Liquidates an unhealthy subaccount (`liquidate_subaccount`, wallet weight `20`).
  LiquidateSubaccountOp(LiquidateSubaccountExecute),
  variant = LiquidateSubaccount,
  weight = |_| 20,
  boxed = true,
  check_nonzero = check_liquidate
);

void_execute_op!(
  /// Mints NLP liquidity provider vault shares (`mint_nlp`, wallet weight `10`).
  MintNlpOp(MintNlpExecute),
  variant = MintNlp,
  weight = |_| 10,
  boxed = false,
  check_nonzero = check_mint_nlp
);

void_execute_op!(
  /// Redeems NLP liquidity provider vault shares (`burn_nlp`, wallet weight `10`).
  BurnNlpOp(BurnNlpExecute),
  variant = BurnNlp,
  weight = |_| 10,
  boxed = false,
  check_nonzero = check_burn_nlp
);

void_execute_op!(
  /// Links or revokes a full-execute delegated signer (`link_signer`, wallet weight `30`).
  LinkSignerOp(LinkSignerExecute),
  variant = LinkSigner,
  weight = |_| 30,
  boxed = false,
  check_nonzero = check_noop
);

void_execute_op!(
  /// Registers a trade-only delegated order signer (`add_order_signer`, wallet weight `30`).
  AddOrderSignerOp(AddOrderSignerExecute),
  variant = AddOrderSigner,
  weight = |_| 30,
  boxed = false,
  check_nonzero = check_noop
);

void_execute_op!(
  /// Revokes a trade-only delegated order signer (`delete_order_signer`, wallet weight `30`).
  DeleteOrderSignerOp(DeleteOrderSignerExecute),
  variant = DeleteOrderSigner,
  weight = |_| 30,
  boxed = false,
  check_nonzero = check_noop
);
