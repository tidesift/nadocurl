#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  EncodedBody, HttpOperation, JsonCodec, SerdeJson,
  http::execute::{CancelAndPlace, CancelOrders, PlaceOrder, PlaceOrders},
  types::{
    GatewayResponse, I128X18, OrderAppendix, OrderDigest, OrderNonce, ProductId, SignatureHex,
    Subaccount, ThinVec, TimestampSec,
    gateway::{
      CancelAndPlaceExecute, CancelOrdersExecute, Cancellation, GatewayExecute, Order,
      PlaceOrderExecute, PlaceOrderOutcome, PlaceOrdersExecute, PlaceOrdersResponse,
    },
    ws::WsGatewayRequest,
  },
};

fn signature() -> SignatureHex {
  SignatureHex::from_static("0x11")
}

fn place(sender: Subaccount, amount: I128X18) -> PlaceOrderExecute {
  PlaceOrderExecute::new(
    ProductId::new(2),
    Order::new(
      sender,
      I128X18::ONE,
      amount,
      TimestampSec::new(1),
      OrderNonce::new(1),
      OrderAppendix::DEFAULT_V1,
    ),
    signature(),
  )
}

fn cancellation(count: usize) -> Cancellation {
  let products = vec![ProductId::new(2); count];
  let digests = vec![OrderDigest::new([0x11; 32]); count];
  Cancellation::new(
    Subaccount::ZERO,
    ThinVec::from_slice(&products),
    ThinVec::from_slice(&digests),
    OrderNonce::new(1),
  )
}

fn json_body(body: &EncodedBody) -> &str {
  let EncodedBody::Json(bytes) = body else {
    panic!("expected JSON body")
  };
  core::str::from_utf8(bytes).unwrap()
}

fn websocket_text(execute: GatewayExecute) -> String {
  let frame = WsGatewayRequest::execute(execute);
  let bytes = SerdeJson.encode_vec(&frame).unwrap();
  assert_eq!(
    SerdeJson.decode_slice::<WsGatewayRequest>(&bytes).unwrap(),
    frame
  );
  String::from_utf8(bytes).unwrap()
}

#[test]
fn cancellation_guards_and_order_digest_survive_http_and_websocket() {
  let digest = OrderDigest::new([0x22; 32]);
  let order = place(Subaccount::ZERO, I128X18::ONE)
    .with_digest(digest)
    .with_id(100)
    .with_spot_leverage(false);
  for amount in [I128X18::from_raw(-1), I128X18::ZERO, I128X18::ONE] {
    let cancel =
      CancelOrdersExecute::new(cancellation(1), signature()).with_required_unfilled_amount(amount);
    let http = CancelOrders::new(cancel.clone())
      .encode(&SerdeJson)
      .unwrap();
    assert!(!http.idempotent());
    let expected = format!("\"required_unfilled_amount\":\"{}\"", amount.raw());
    assert!(json_body(http.body()).contains(&expected));
    assert!(websocket_text(GatewayExecute::CancelOrders(cancel)).contains(&expected));

    for place_requires in [false, true] {
      let replace = CancelAndPlaceExecute::new(cancellation(1), signature(), order.clone())
        .with_required_unfilled_amount(amount)
        .with_place_requires_unfilled(place_requires);
      let http = CancelAndPlace::new(replace.clone())
        .encode(&SerdeJson)
        .unwrap();
      let body = json_body(http.body());
      assert!(body.contains(&expected));
      assert!(body.contains(&format!("\"place_requires_unfilled\":{place_requires}")));
      assert!(body.contains("\"id\":100"));
      assert!(body.contains("\"spot_leverage\":false"));
      assert!(body.contains(
        "\"digest\":\"0x2222222222222222222222222222222222222222222222222222222222222222\""
      ));
      let ws = websocket_text(GatewayExecute::CancelAndPlace(Box::new(replace)));
      assert!(ws.contains(&expected));
      assert!(ws.contains(&format!("\"place_requires_unfilled\":{place_requires}")));
      assert!(ws.contains("\"id\":100"));
      assert!(ws.contains("\"spot_leverage\":false"));
      assert!(ws.contains(
        "\"digest\":\"0x2222222222222222222222222222222222222222222222222222222222222222\""
      ));
    }
  }
  let plain = CancelOrdersExecute::new(cancellation(1), signature());
  assert!(
    !websocket_text(GatewayExecute::CancelOrders(plain)).contains("required_unfilled_amount")
  );
  let plain_replace = CancelAndPlaceExecute::new(cancellation(1), signature(), order);
  let body = websocket_text(GatewayExecute::CancelAndPlace(Box::new(plain_replace)));
  assert!(!body.contains("required_unfilled_amount"));
  assert!(!body.contains("place_requires_unfilled"));
}

#[test]
fn guarded_multiple_cancels_are_refused_and_unguarded_are_allowed() {
  let guarded = CancelOrdersExecute::new(cancellation(2), signature())
    .with_required_unfilled_amount(I128X18::ZERO);
  assert!(CancelOrders::new(guarded).encode(&SerdeJson).is_err());
  assert!(
    CancelOrders::new(CancelOrdersExecute::new(cancellation(2), signature()))
      .encode(&SerdeJson)
      .is_ok()
  );
  let replacement = CancelAndPlaceExecute::new(
    cancellation(2),
    signature(),
    place(Subaccount::ZERO, I128X18::ONE),
  );
  assert!(
    CancelAndPlace::new(
      replacement
        .clone()
        .with_required_unfilled_amount(I128X18::ZERO)
    )
    .encode(&SerdeJson)
    .is_err()
  );
  assert!(
    CancelAndPlace::new(replacement.with_place_requires_unfilled(true))
      .encode(&SerdeJson)
      .is_ok()
  );
}

#[test]
fn placement_validation_checks_batch_size_sender_and_nonzero_amount() {
  let good = place(Subaccount::ZERO, I128X18::ONE);
  assert!(PlaceOrder::new(good.clone()).encode(&SerdeJson).is_ok());
  let zero = place(Subaccount::ZERO, I128X18::ZERO);
  assert!(PlaceOrder::new(zero.clone()).encode(&SerdeJson).is_err());
  assert!(
    CancelAndPlace::new(CancelAndPlaceExecute::new(
      cancellation(1),
      signature(),
      zero.clone()
    ))
    .encode(&SerdeJson)
    .is_err()
  );
  assert!(
    PlaceOrders::new(PlaceOrdersExecute::new(ThinVec::from_slice(&[
      good.clone(),
      zero
    ])))
    .encode(&SerdeJson)
    .is_err()
  );
  let other = place(Subaccount::new([1; 32]), I128X18::ONE);
  assert!(
    PlaceOrders::new(PlaceOrdersExecute::new(ThinVec::from_slice(&[
      good.clone(),
      other
    ])))
    .encode(&SerdeJson)
    .is_err()
  );
  assert!(
    PlaceOrders::new(PlaceOrdersExecute::new(ThinVec::empty()))
      .encode(&SerdeJson)
      .is_err()
  );
  let valid = vec![good.clone(); 50];
  assert!(
    PlaceOrders::new(PlaceOrdersExecute::new(ThinVec::from_slice(&valid)))
      .encode(&SerdeJson)
      .is_ok()
  );
  let invalid = vec![good; 51];
  assert!(
    PlaceOrders::new(PlaceOrdersExecute::new(ThinVec::from_slice(&invalid)))
      .encode(&SerdeJson)
      .is_err()
  );
}

#[test]
fn mixed_batch_and_missing_positions_stay_visible_on_http_and_websocket() {
  let orders = vec![place(Subaccount::ZERO, I128X18::ONE); 3];
  let op = PlaceOrders::new(
    PlaceOrdersExecute::new(ThinVec::from_slice(&orders)).with_stop_on_failure(true),
  );
  let response = br#"{"status":"success","data":{"place_orders":[{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"},{"error":"rejected"}]}}"#;
  let http = op.decode(200, response, &SerdeJson).unwrap();
  let envelope: GatewayResponse<PlaceOrdersResponse> = SerdeJson.decode_slice(response).unwrap();
  let mut websocket = envelope.into_data().unwrap();
  websocket.reconcile(3);
  for result in [&http, &websocket] {
    let items = result.place_orders();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].outcome(), PlaceOrderOutcome::Accepted);
    assert_eq!(items[0].digest(), Some(OrderDigest::new([0x11; 32])));
    assert_eq!(items[1].outcome(), PlaceOrderOutcome::Rejected);
    assert_eq!(items[1].error(), Some("rejected"));
    assert_eq!(items[2].outcome(), PlaceOrderOutcome::Unknown);
    assert!(items[2].is_missing());
  }

  let mut inconsistent: PlaceOrdersResponse = SerdeJson.decode_slice(br#"{"place_orders":[{}, {"digest":"0x1111111111111111111111111111111111111111111111111111111111111111","error":"rejected"}]}"#).unwrap();
  inconsistent.reconcile(1);
  let items = inconsistent.place_orders();
  assert_eq!(items.len(), 2);
  assert_eq!(items[0].outcome(), PlaceOrderOutcome::Unknown);
  assert!(!items[0].is_missing());
  assert_eq!(items[1].outcome(), PlaceOrderOutcome::Unknown);
  assert_eq!(items[1].digest(), Some(OrderDigest::new([0x11; 32])));
  assert_eq!(items[1].error(), Some("rejected"));
}
