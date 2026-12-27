#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use std::cell::RefCell;

use nadocurl_proto::{
  DecodeError, EncodedBody, HttpOperation, JsonCodec, NadoSignPayload, NadoSignRequest, NadoSigner,
  SerdeJson, SigningError,
  http::trigger::{
    CancelProductTriggerOrders, CancelTriggerOrders, PlaceTriggerOrder, UpdateTriggerDependency,
  },
  sign_update_dependency,
  types::{
    ChainId, EvmAddress, I128X18, OrderAppendix, OrderDigest, OrderNonce, OrderType, ProductId,
    SignatureHex, Subaccount, ThinVec, TimestampSec, TriggerKind, TwapAppendixParams,
    gateway::{
      CancelOrdersExecute, CancelProductOrdersExecute, Cancellation, CancellationProducts, Order,
    },
    trigger::{
      DependencyUpdate, PlaceTriggerOrderExecute, PriceRequirement, PriceTriggerCriteria,
      TimeTriggerCriteria, TriggerCriteria, TriggerDependency, TriggerExecute, TriggerRoutingMode,
    },
  },
};

fn signature() -> SignatureHex {
  SignatureHex::from_static("0x11")
}

fn body(body: &EncodedBody) -> &str {
  let EncodedBody::Json(bytes) = body else {
    panic!("expected JSON body")
  };
  core::str::from_utf8(bytes).unwrap()
}

fn order(amount: i128, appendix: OrderAppendix) -> Order {
  Order::new(
    Subaccount::ZERO,
    I128X18::ONE,
    I128X18::from_raw(amount),
    TimestampSec::new(100),
    OrderNonce::new(7),
    appendix,
  )
}

fn price_appendix() -> OrderAppendix {
  OrderAppendix::builder()
    .trigger_kind(TriggerKind::Price)
    .try_build()
    .unwrap()
}

fn price_execute(requirement: PriceRequirement) -> PlaceTriggerOrderExecute {
  let criteria = PriceTriggerCriteria::new(requirement)
    .with_dependency(TriggerDependency::new(OrderDigest::new([0x11; 32]), false));
  PlaceTriggerOrderExecute::new(
    ProductId::new(3),
    order(1, price_appendix()),
    TriggerCriteria::PriceTrigger(criteria),
    signature(),
  )
}

fn twap(
  count: u32,
  interval: u64,
  amount: i128,
  slices: Option<&[I128X18]>,
) -> PlaceTriggerOrderExecute {
  twap_with_kind(slices.is_some(), count, interval, amount, slices)
}

fn twap_with_kind(
  custom: bool,
  count: u32,
  interval: u64,
  amount: i128,
  slices: Option<&[I128X18]>,
) -> PlaceTriggerOrderExecute {
  let appendix = OrderAppendix::builder()
    .twap(custom, TwapAppendixParams::new(count, 0))
    .try_build()
    .unwrap();
  let mut time = TimeTriggerCriteria::new(interval);
  if let Some(slices) = slices {
    time = time.with_amounts(ThinVec::from_slice(slices));
  }
  PlaceTriggerOrderExecute::new(
    ProductId::new(3),
    order(amount, appendix),
    TriggerCriteria::TimeTrigger(time),
    signature(),
  )
}

#[test]
fn price_sources_dependency_routing_and_response_are_preserved() {
  let threshold = I128X18::from_whole(100);
  for (requirement, name) in [
    (
      PriceRequirement::OraclePriceAbove(threshold),
      "oracle_price_above",
    ),
    (
      PriceRequirement::OraclePriceBelow(threshold),
      "oracle_price_below",
    ),
    (
      PriceRequirement::LastPriceAbove(threshold),
      "last_price_above",
    ),
    (
      PriceRequirement::LastPriceBelow(threshold),
      "last_price_below",
    ),
    (
      PriceRequirement::MidPriceAbove(threshold),
      "mid_price_above",
    ),
    (
      PriceRequirement::MidPriceBelow(threshold),
      "mid_price_below",
    ),
  ] {
    let execute = price_execute(requirement)
      .with_spot_leverage(false)
      .with_id(100);
    let encoded = PlaceTriggerOrder::new(execute.clone())
      .encode(&SerdeJson)
      .unwrap();
    let text = body(encoded.body());
    assert!(
      text.contains(&format!(
        "\"price_trigger\":{{\"price_requirement\":{{\"{name}\":\"100000000000000000000\"}}"
      )),
      "{text}"
    );
    assert!(text.contains("\"on_partial_fill\":false"));
    assert!(text.contains("\"spot_leverage\":false"));
    assert!(text.contains("\"id\":100"));
    assert!(!text.contains("routing_mode"));
    let parsed: TriggerExecute = SerdeJson.decode_slice(text.as_bytes()).unwrap();
    assert_eq!(parsed, TriggerExecute::PlaceOrder(Box::new(execute)));
    let misplaced = text.replacen("\"trigger\":", "\"dependency\":{\"digest\":\"0x1111111111111111111111111111111111111111111111111111111111111111\",\"on_partial_fill\":false},\"trigger\":", 1);
    assert!(
      SerdeJson
        .decode_slice::<TriggerExecute>(misplaced.as_bytes())
        .is_err()
    );
  }
  for mode in [
    TriggerRoutingMode::ClobOnly,
    TriggerRoutingMode::OtcOnly,
    TriggerRoutingMode::SmartRouter,
  ] {
    let op = PlaceTriggerOrder::new(
      price_execute(PriceRequirement::OraclePriceBelow(threshold)).with_routing_mode(mode),
    );
    let request = op.encode(&SerdeJson).unwrap();
    assert!(!request.idempotent());
    assert!(body(request.body()).contains("\"routing_mode\""));
    let response = op.decode(200, br#"{"status":"success","id":100,"data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#, &SerdeJson).unwrap();
    assert_eq!(
      (response.digest(), response.id()),
      (OrderDigest::new([0x11; 32]), Some(100))
    );
  }
  let invalid = price_execute(PriceRequirement::OraclePriceBelow(threshold))
    .with_routing_mode(TriggerRoutingMode::OtcOnly)
    .with_borrow_margin(false);
  assert!(PlaceTriggerOrder::new(invalid).encode(&SerdeJson).is_err());
  let invalid = price_execute(PriceRequirement::OraclePriceBelow(threshold))
    .with_routing_mode(TriggerRoutingMode::SmartRouter)
    .with_spot_leverage(false);
  assert!(PlaceTriggerOrder::new(invalid).encode(&SerdeJson).is_err());
  let post_only = OrderAppendix::builder()
    .trigger_kind(TriggerKind::Price)
    .order_type(OrderType::PostOnly)
    .try_build()
    .unwrap();
  let criteria = TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
    PriceRequirement::OraclePriceBelow(threshold),
  ));
  let invalid = PlaceTriggerOrderExecute::new(
    ProductId::new(3),
    order(1, post_only),
    criteria,
    signature(),
  )
  .with_routing_mode(TriggerRoutingMode::OtcOnly);
  assert!(PlaceTriggerOrder::new(invalid).encode(&SerdeJson).is_err());
  let invalid = twap(1, 1, 1, None).with_routing_mode(TriggerRoutingMode::OtcOnly);
  assert!(PlaceTriggerOrder::new(invalid).encode(&SerdeJson).is_err());
}

#[test]
fn otc_leverage_rejects_isolated_or_reduce_only_without_guessing_product_type() {
  let plain = price_appendix();
  let isolated = OrderAppendix::builder()
    .trigger_kind(TriggerKind::Price)
    .isolated_margin_x6(1)
    .try_build()
    .unwrap();
  let reduce_only = OrderAppendix::builder()
    .trigger_kind(TriggerKind::Price)
    .reduce_only(true)
    .try_build()
    .unwrap();
  for mode in [TriggerRoutingMode::OtcOnly, TriggerRoutingMode::SmartRouter] {
    for product in [0, 2, 3] {
      let make = |appendix| {
        PlaceTriggerOrderExecute::new(
          ProductId::new(product),
          order(1, appendix),
          TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
            PriceRequirement::OraclePriceBelow(I128X18::ONE),
          )),
          signature(),
        )
        .with_routing_mode(mode)
      };
      assert!(
        PlaceTriggerOrder::new(make(plain).with_spot_leverage(true))
          .encode(&SerdeJson)
          .is_ok()
      );
      for appendix in [isolated, reduce_only] {
        assert!(
          PlaceTriggerOrder::new(make(appendix).with_spot_leverage(true))
            .encode(&SerdeJson)
            .is_err()
        );
        assert!(
          PlaceTriggerOrder::new(make(appendix))
            .encode(&SerdeJson)
            .is_ok()
        );
      }
    }
  }
}

#[test]
fn twap_counts_intervals_and_amounts_are_checked() {
  assert!(
    PlaceTriggerOrder::new(twap(1, 1, 1, None))
      .encode(&SerdeJson)
      .is_ok()
  );
  assert!(
    PlaceTriggerOrder::new(twap(500, 1, 500, None))
      .encode(&SerdeJson)
      .is_ok()
  );
  assert!(
    PlaceTriggerOrder::new(twap(25, 3600, 25, None))
      .encode(&SerdeJson)
      .is_ok()
  );
  for (count, interval, amount) in [
    (0, 1, 1),
    (501, 1, 501),
    (1, 0, 1),
    (1, 3601, 1),
    (26, 3600, 26),
    (3, 1, 10),
  ] {
    assert!(
      PlaceTriggerOrder::new(twap(count, interval, amount, None))
        .encode(&SerdeJson)
        .is_err()
    );
  }
  let raw = |x| I128X18::from_raw(x);
  assert!(
    PlaceTriggerOrder::new(twap_with_kind(false, 2, 1, 5, Some(&[raw(2), raw(3)])))
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    PlaceTriggerOrder::new(twap_with_kind(true, 2, 1, 4, None))
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    PlaceTriggerOrder::new(twap(2, 1, -5, Some(&[raw(-2), raw(-3)])))
      .encode(&SerdeJson)
      .is_ok()
  );
  for (total, values) in [
    (5, vec![raw(2)]),
    (5, vec![raw(0), raw(5)]),
    (5, vec![raw(-1), raw(6)]),
    (5, vec![raw(1), raw(3)]),
    (i128::MAX, vec![raw(i128::MAX), raw(1)]),
  ] {
    assert!(
      PlaceTriggerOrder::new(twap(2, 1, total, Some(&values)))
        .encode(&SerdeJson)
        .is_err()
    );
  }
}

#[derive(Default)]
struct RecordingSigner(RefCell<Vec<NadoSignRequest>>);
impl NadoSigner for RecordingSigner {
  fn signer_address(&self) -> EvmAddress {
    EvmAddress::ZERO
  }
  fn sign(&self, request: &NadoSignRequest) -> Result<SignatureHex, SigningError> {
    self.0.borrow_mut().push(request.clone());
    Ok(signature())
  }
}

#[test]
fn dependency_update_keeps_old_and_new_digest_in_signer_and_wire() {
  let signer = RecordingSigner::default();
  let old = OrderDigest::new([0x11; 32]);
  let new = OrderDigest::new([0x22; 32]);
  let tx = DependencyUpdate::new(Subaccount::ZERO, old, new, OrderNonce::new(7));
  let execute =
    sign_update_dependency(&signer, ChainId::INK_MAINNET, EvmAddress::ZERO, tx).unwrap();
  let recorded = signer.0.borrow();
  let NadoSignPayload::DependencyUpdate(payload) = recorded[0].payload() else {
    panic!("expected dependency update")
  };
  assert_eq!(
    (payload.old_digest(), payload.new_digest(), payload.nonce()),
    (old, new, OrderNonce::new(7))
  );
  let request = UpdateTriggerDependency::new(execute)
    .encode(&SerdeJson)
    .unwrap();
  assert!(!request.idempotent());
  let text = body(request.body());
  assert!(text.contains(
    "\"oldDigest\":\"0x1111111111111111111111111111111111111111111111111111111111111111\""
  ));
  assert!(text.contains(
    "\"newDigest\":\"0x2222222222222222222222222222222222222222222222222222222222222222\""
  ));
  assert!(text.contains("\"nonce\":\"7\""));
}

#[test]
fn trigger_cancellations_preserve_optional_details_and_failure() {
  let tx = Cancellation::new(
    Subaccount::ZERO,
    ThinVec::from_slice(&[ProductId::new(3)]),
    ThinVec::from_slice(&[OrderDigest::new([0x11; 32])]),
    OrderNonce::new(7),
  );
  let op = CancelTriggerOrders::new(
    CancelOrdersExecute::new(tx, signature()).with_required_unfilled_amount(I128X18::ZERO),
  );
  let multi = Cancellation::new(
    Subaccount::ZERO,
    ThinVec::from_slice(&[ProductId::new(3), ProductId::new(3)]),
    ThinVec::from_slice(&[OrderDigest::new([0x11; 32]), OrderDigest::new([0x22; 32])]),
    OrderNonce::new(7),
  );
  assert!(
    CancelTriggerOrders::new(
      CancelOrdersExecute::new(multi.clone(), signature())
        .with_required_unfilled_amount(I128X18::ZERO)
    )
    .encode(&SerdeJson)
    .is_err()
  );
  assert!(
    CancelTriggerOrders::new(CancelOrdersExecute::new(multi, signature()))
      .encode(&SerdeJson)
      .is_ok()
  );
  assert!(!op.encode(&SerdeJson).unwrap().idempotent());
  assert!(
    op.decode(200, br#"{"status":"success"}"#, &SerdeJson)
      .unwrap()
      .is_none()
  );
  assert!(
    op.decode(200, br#"{"status":"success","data":null}"#, &SerdeJson)
      .unwrap()
      .is_none()
  );
  assert!(
    op.decode(
      200,
      br#"{"status":"success","data":{"cancelled_orders":[]}}"#,
      &SerdeJson
    )
    .unwrap()
    .unwrap()
    .cancelled_orders()
    .unwrap()
    .is_empty()
  );
  let failure = op
    .decode(
      200,
      br#"{"status":"failure","error":"not found","error_code":2058}"#,
      &SerdeJson,
    )
    .unwrap_err();
  let DecodeError::Api(api) = failure else {
    panic!("expected venue rejection")
  };
  assert_eq!(api.code().unwrap().get(), 2058);
  let bulk = CancelProductTriggerOrders::new(CancelProductOrdersExecute::new(
    CancellationProducts::new(Subaccount::ZERO, ThinVec::empty(), OrderNonce::new(7)),
    signature(),
  ));
  assert!(!bulk.encode(&SerdeJson).unwrap().idempotent());
  assert!(
    bulk
      .decode(200, br#"{"status":"success"}"#, &SerdeJson)
      .unwrap()
      .is_none()
  );
}
