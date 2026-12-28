#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  DecodeError, DefaultJsonCodec, GatewayWsVersion, WsGatewayConfig, WsGatewayDisposition,
  WsGatewayProjectionError, WsGatewaySession, WsProtocolError,
  types::{
    Empty, EnvelopeError, EvmAddress, I128X18, OrderAppendix, OrderDigest, OrderNonce, ProductId,
    SignatureHex, Subaccount, ThinVec, TimestampMs, TimestampSec,
    gateway::{
      execute::{
        CancelAndPlaceExecute, CancelProductOrdersExecute, Cancellation, CancellationProducts,
        GatewayExecute, Order, PlaceOrderExecute, PlaceOrderOutcome, PlaceOrderResponse,
        PlaceOrdersExecute, PlaceOrdersResponse,
      },
      query::GatewayQuery,
    },
  },
};

const SIGNATURE: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

fn place_without_id(amount: I128X18) -> PlaceOrderExecute {
  let order = Order::new(
    Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
    I128X18::from_whole(100),
    amount,
    TimestampSec::new(4_294_967_295),
    OrderNonce::try_pack(TimestampMs::new(1_797_009_460_121), 1).unwrap(),
    OrderAppendix::DEFAULT_V1,
  );
  PlaceOrderExecute::new(
    ProductId::new(2),
    order,
    SignatureHex::from_static(SIGNATURE),
  )
}

fn place(id: u64, amount: I128X18) -> PlaceOrderExecute {
  place_without_id(amount).with_id(id)
}

fn single(id: u64) -> GatewayExecute {
  GatewayExecute::PlaceOrder(Box::new(place(id, I128X18::ONE)))
}

fn cancel(id: u64) -> GatewayExecute {
  GatewayExecute::CancelProductOrders(
    CancelProductOrdersExecute::new(
      CancellationProducts::new(
        Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
        ThinVec::empty(),
        OrderNonce::new(1),
      ),
      SignatureHex::from_static(SIGNATURE),
    )
    .with_id(id),
  )
}

#[test]
fn disconnect_settles_handoff_and_queue_once_and_discards_frames() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  assert!(
    session
      .send_execute(single(7), &codec)
      .unwrap_err()
      .is_not_connected()
  );
  session.on_connected(0);
  assert!(
    session
      .send_execute(
        GatewayExecute::PlaceOrder(Box::new(place(7, I128X18::ZERO))),
        &codec
      )
      .is_err()
  );
  assert!(session.poll_outbound().is_none());
  session.send_execute(single(7), &codec).unwrap();
  session.send_execute(cancel(8), &codec).unwrap();
  assert!(
    session
      .send_execute(single(7), &codec)
      .unwrap_err()
      .is_duplicate_request_id()
  );
  assert!(session.poll_outbound().unwrap().is_send_text());
  session.on_disconnected();
  let first = session.poll_outcome().unwrap();
  assert_eq!(first.request().caller_ids(), &[Some(7)]);
  assert_eq!(first.disposition(), WsGatewayDisposition::Unknown);
  let second = session.poll_outcome().unwrap();
  assert_eq!(second.request().caller_ids(), &[Some(8)]);
  assert_eq!(second.disposition(), WsGatewayDisposition::NotSent);
  assert!(session.poll_outcome().is_none());
  assert_eq!(session.in_flight_count(), 0);
  assert!(session.poll_outbound().is_none());
  session.on_connected(1);
  assert!(session.poll_outbound().is_none());
  assert!(session.poll_outcome().is_none());
}

#[test]
fn responses_match_only_handed_off_requests_before_typed_projection() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  session.send_execute(single(7), &codec).unwrap();
  session.send_execute(cancel(8), &codec).unwrap();
  assert!(session.poll_outbound().unwrap().is_send_text());
  let early = session.receive_response(1, br#"{"status":"success","id":8,"data":{}}"#, &codec);
  assert!(early.request().is_none());
  assert!(early.decode::<Empty, _>(&codec).unwrap_err().is_unmatched());
  assert_eq!(early.raw(), br#"{"status":"success","id":8,"data":{}}"#);
  assert_eq!(session.in_flight_count(), 2);
  assert!(session.poll_outbound().unwrap().is_send_text());
  let stray = session.receive_response(2, br#"{"status":"success","id":99}"#, &codec);
  assert_eq!(stray.id(), Some(99));
  assert!(stray.request().is_none());
  let malformed = session.receive_response(3, b"\xff{bad", &codec);
  assert!(malformed.request().is_none());
  assert_eq!(malformed.raw(), b"\xff{bad");
  let mismatch = session.receive_response(
    4,
    br#"{"status":"success","id":8,"request_type":"execute_place_order"}"#,
    &codec,
  );
  assert!(mismatch.request().is_none());
  assert_eq!(session.in_flight_count(), 2);

  let cancel = session.receive_response(
    5,
    br#"{"status":"success","id":8,"request_type":"execute_cancel_product_orders","data":{}}"#,
    &codec,
  );
  assert_eq!(cancel.request().unwrap().caller_ids(), &[Some(8)]);
  assert!(cancel.decode::<PlaceOrderResponse, _>(&codec).is_err());
  assert!(cancel.decode::<Empty, _>(&codec).unwrap().is_success());
  let place = session.receive_response(6, br#"{"status":"failure","id":7,"error":"insufficient health","error_code":2006,"request_type":"execute_place_order"}"#, &codec);
  assert_eq!(place.request().unwrap().caller_ids(), &[Some(7)]);
  assert!(place.decode::<Empty, _>(&codec).unwrap().is_failure());
  assert_eq!(session.in_flight_count(), 0);
  session.on_disconnected();
  assert!(session.poll_outcome().is_none());
}

#[test]
fn v1_retains_id_and_untagged_queries_are_unambiguous() {
  let codec = DefaultJsonCodec::default();
  let mut v1 = WsGatewaySession::new(WsGatewayConfig::new().with_version(GatewayWsVersion::V1));
  v1.on_connected(0);
  assert_eq!(v1.send_execute(single(7), &codec).unwrap(), None);
  assert!(
    v1.send_query(GatewayQuery::Status, &codec)
      .unwrap_err()
      .is_sequential_request_in_flight()
  );
  let early = v1
    .decode_response::<Empty, _>(1, r#"{"status":"success"}"#, &codec)
    .unwrap_err();
  let nadocurl_proto::WsProtocolError::GatewayResponse(early) = early else {
    panic!("expected unmatched response with raw bytes");
  };
  assert!(early.error().is_unmatched());
  assert_eq!(early.reply().raw(), br#"{"status":"success"}"#);
  assert_eq!(v1.in_flight_count(), 1);
  v1.poll_outbound().unwrap();
  let reply = v1.receive_response(1, br#"{"status":"failure","error":"rejected"}"#, &codec);
  assert_eq!(reply.request().unwrap().caller_ids(), &[Some(7)]);

  let mut v2 = WsGatewaySession::new(WsGatewayConfig::new());
  v2.on_connected(0);
  v2.send_query(GatewayQuery::Status, &codec).unwrap();
  assert!(
    v2.send_query(GatewayQuery::Status, &codec)
      .unwrap_err()
      .is_ambiguous_request()
  );
  v2.send_query(GatewayQuery::Contracts, &codec).unwrap();
  v2.poll_outbound().unwrap();
  v2.poll_outbound().unwrap();
  let ambiguous = v2.receive_response(1, br#"{"status":"success"}"#, &codec);
  assert!(ambiguous.request().is_none());
  assert_eq!(v2.in_flight_count(), 2);
  let contracts = v2.receive_response(
    2,
    br#"{"status":"success","request_type":"query_contracts"}"#,
    &codec,
  );
  assert_eq!(
    contracts.request().unwrap().request_type(),
    Some("query_contracts")
  );
  let status = v2.receive_response(
    3,
    br#"{"status":"success","request_type":"query_status"}"#,
    &codec,
  );
  assert_eq!(
    status.request().unwrap().request_type(),
    Some("query_status")
  );
  assert_eq!(v2.in_flight_count(), 0);
}

#[test]
fn batch_keeps_caller_ids_and_missing_result_positions() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  let batch = PlaceOrdersExecute::new(ThinVec::from(vec![
    place(11, I128X18::ONE),
    place(12, I128X18::ONE),
    place(13, I128X18::ONE),
  ]))
  .with_stop_on_failure(true);
  session
    .send_execute(GatewayExecute::PlaceOrders(batch), &codec)
    .unwrap();
  session.poll_outbound().unwrap();
  let reply = session.receive_response(1, br#"{"status":"success","request_type":"execute_place_orders","data":{"place_orders":[{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"},{"error":"rejected"}]}}"#, &codec);
  assert_eq!(
    reply.request().unwrap().caller_ids(),
    &[Some(11), Some(12), Some(13)]
  );
  let decoded = reply.decode_batch(&codec).unwrap().unwrap();
  let items = decoded.place_orders();
  assert_eq!(items.len(), 3);
  assert_eq!(items[0].outcome(), PlaceOrderOutcome::Accepted);
  assert_eq!(items[1].outcome(), PlaceOrderOutcome::Rejected);
  assert_eq!(items[1].error(), Some("rejected"));
  assert_eq!(items[2].outcome(), PlaceOrderOutcome::Unknown);
  assert!(items[2].is_missing());
}

#[test]
fn batch_generic_projection_cannot_hide_unreported_positions() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  let batch = PlaceOrdersExecute::new(ThinVec::from(vec![
    place(11, I128X18::ONE),
    place(12, I128X18::ONE),
    place(13, I128X18::ONE),
  ]));
  session
    .send_execute(GatewayExecute::PlaceOrders(batch), &codec)
    .unwrap();
  session.poll_outbound().unwrap();
  let raw = br#"{"status":"success","request_type":"execute_place_orders","data":{"place_orders":[{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}]}}"#;
  let reply = session.receive_response(1, raw, &codec);
  assert!(
    reply
      .decode::<PlaceOrdersResponse, _>(&codec)
      .unwrap_err()
      .is_use_decode_batch()
  );
  assert!(
    reply
      .decode::<Empty, _>(&codec)
      .unwrap_err()
      .is_use_decode_batch()
  );
  let failure = reply.into_response::<Empty, _>(&codec).unwrap_err();
  assert!(failure.error().is_use_decode_batch());
  assert_eq!(failure.disposition(), None);
  assert_eq!(failure.reply().raw(), raw);
  assert_eq!(
    failure.reply().request().unwrap().caller_ids(),
    &[Some(11), Some(12), Some(13)]
  );
  let (recovered, reason) = failure.into_parts();
  assert!(reason.is_use_decode_batch());
  let decoded = recovered.decode_batch(&codec).unwrap().unwrap();
  let items = decoded.place_orders();
  assert_eq!(items.len(), 3);
  assert_eq!(items[0].outcome(), PlaceOrderOutcome::Accepted);
  assert_eq!(items[1].outcome(), PlaceOrderOutcome::Unknown);
  assert_eq!(items[2].outcome(), PlaceOrderOutcome::Unknown);
  assert!(items[1].is_missing());
  assert!(items[2].is_missing());
}

#[test]
fn missing_placement_data_is_not_a_successful_generic_projection() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  session.send_execute(single(7), &codec).unwrap();
  session.poll_outbound().unwrap();
  let reply = session.receive_response(1, br#"{"status":"success","id":7}"#, &codec);
  assert!(matches!(
    reply.decode::<Empty, _>(&codec),
    Err(WsGatewayProjectionError::Decode(DecodeError::Envelope(
      EnvelopeError::MissingData
    )))
  ));
  assert_eq!(reply.raw(), br#"{"status":"success","id":7}"#);
  let failure = reply.into_response::<Empty, _>(&codec).unwrap_err();
  assert_eq!(failure.disposition(), Some(WsGatewayDisposition::Unknown));
  assert_eq!(failure.reply().raw(), br#"{"status":"success","id":7}"#);

  session.send_execute(cancel(8), &codec).unwrap();
  session.poll_outbound().unwrap();
  let cancel_reply = session.receive_response(2, br#"{"status":"success","id":8}"#, &codec);
  assert!(
    cancel_reply
      .decode::<Empty, _>(&codec)
      .unwrap()
      .is_success()
  );

  session.send_execute(single(9), &codec).unwrap();
  session.poll_outbound().unwrap();
  let refusal = session.receive_response(
    3,
    br#"{"status":"failure","id":9,"error":"rejected"}"#,
    &codec,
  );
  assert!(refusal.decode::<Empty, _>(&codec).unwrap().is_failure());

  session.send_execute(single(10), &codec).unwrap();
  session.poll_outbound().unwrap();
  let missing_raw = r#"{"status":"success","id":10}"#;
  let WsProtocolError::GatewayResponse(failure) = session
    .decode_response::<Empty, _>(4, missing_raw, &codec)
    .unwrap_err()
  else {
    panic!("expected a retained missing-data response");
  };
  assert_eq!(failure.reply().raw(), missing_raw.as_bytes());
  assert_eq!(failure.disposition(), Some(WsGatewayDisposition::Unknown));

  session.send_execute(single(11), &codec).unwrap();
  session.poll_outbound().unwrap();
  let accepted = session
    .decode_response::<PlaceOrderResponse, _>(
      5,
      r#"{"status":"success","id":11,"data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#,
      &codec,
    )
    .unwrap()
    .into_data()
    .unwrap();
  assert_eq!(accepted.digest(), OrderDigest::new([0x11; 32]));
}

#[test]
fn batch_projection_failure_recovers_exact_reply_and_excess_positions() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  let batch = PlaceOrdersExecute::new(ThinVec::from(vec![
    place(11, I128X18::ONE),
    place(12, I128X18::ONE),
    place(13, I128X18::ONE),
  ]));
  session
    .send_execute(GatewayExecute::PlaceOrders(batch), &codec)
    .unwrap();
  session.poll_outbound().unwrap();
  let raw = r#"{"status":"success","request_type":"execute_place_orders","data":{"place_orders":[{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"},{"error":"rejected"},{},{"digest":"0x2222222222222222222222222222222222222222222222222222222222222222"}]}}"#;
  let WsProtocolError::GatewayResponse(failure) = session
    .decode_response::<PlaceOrdersResponse, _>(1, raw, &codec)
    .unwrap_err()
  else {
    panic!("expected recoverable batch projection failure");
  };
  assert!(failure.error().is_use_decode_batch());
  assert_eq!(failure.disposition(), None);
  assert_eq!(failure.reply().raw(), raw.as_bytes());
  assert_eq!(
    failure.reply().request().unwrap().caller_ids(),
    &[Some(11), Some(12), Some(13)]
  );
  let (reply, _) = failure.into_parts();
  let response = reply.decode_batch(&codec).unwrap().unwrap();
  let items = response.place_orders();
  assert_eq!(items.len(), 4);
  assert_eq!(items[0].outcome(), PlaceOrderOutcome::Accepted);
  assert_eq!(items[1].outcome(), PlaceOrderOutcome::Rejected);
  assert_eq!(items[2].outcome(), PlaceOrderOutcome::Unknown);
  assert!(!items[2].is_missing());
  assert_eq!(items[3].digest(), Some(OrderDigest::new([0x22; 32])));
  assert!(session.poll_outcome().is_none());
}

#[test]
fn batch_failure_and_missing_data_remain_visible() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  for (raw, is_refusal) in [
    (br#"{"status":"failure","request_type":"execute_place_orders","error":"rejected","error_code":2006}"#.as_slice(), true),
    (br#"{"status":"success","request_type":"execute_place_orders"}"#.as_slice(), false),
  ] {
    let batch = PlaceOrdersExecute::new(ThinVec::from(vec![place(11, I128X18::ONE)]));
    session.send_execute(GatewayExecute::PlaceOrders(batch), &codec).unwrap();
    session.poll_outbound().unwrap();
    let reply = session.receive_response(1, raw, &codec);
    assert!(reply.decode::<Empty, _>(&codec).unwrap_err().is_use_decode_batch());
    let error = reply.decode_batch(&codec).unwrap().unwrap_err();
    if is_refusal {
      let WsGatewayProjectionError::Decode(DecodeError::Envelope(EnvelopeError::Api(api))) = error else {
        panic!("expected the venue rejection");
      };
      assert_eq!(api.code().unwrap().get(), 2006);
      assert_eq!(api.message(), "rejected");
    } else {
      assert!(matches!(error, WsGatewayProjectionError::Decode(DecodeError::Envelope(EnvelopeError::MissingData))));
    }
    assert_eq!(reply.raw(), raw);
  }
}

#[test]
fn replacement_requires_success_data_but_accepts_a_real_rejection() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  let make = || {
    let cancel = Cancellation::new(
      Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
      ThinVec::from_slice(&[ProductId::new(2)]),
      ThinVec::from_slice(&[OrderDigest::new([0x11; 32])]),
      OrderNonce::new(1),
    );
    GatewayExecute::CancelAndPlace(Box::new(CancelAndPlaceExecute::new(
      cancel,
      SignatureHex::from_static(SIGNATURE),
      place(100, I128X18::ONE),
    )))
  };
  session.send_execute(make(), &codec).unwrap();
  session.poll_outbound().unwrap();
  let raw = br#"{"status":"success","id":100,"data":null}"#;
  let missing = session.receive_response(1, raw, &codec);
  assert!(matches!(
    missing.decode::<Empty, _>(&codec),
    Err(WsGatewayProjectionError::Decode(DecodeError::Envelope(
      EnvelopeError::MissingData
    )))
  ));
  assert_eq!(missing.raw(), raw);
  session.send_execute(make(), &codec).unwrap();
  session.poll_outbound().unwrap();
  let refusal = session.receive_response(
    2,
    br#"{"status":"failure","id":100,"error":"rejected"}"#,
    &codec,
  );
  assert!(refusal.decode::<Empty, _>(&codec).unwrap().is_failure());
}

#[test]
fn replacement_uses_nested_id_and_duplicate_batch_ids_are_refused() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  let cancel = Cancellation::new(
    Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
    ThinVec::from_slice(&[ProductId::new(2)]),
    ThinVec::from_slice(&[OrderDigest::new([0x11; 32])]),
    OrderNonce::new(1),
  );
  let replacement = CancelAndPlaceExecute::new(
    cancel,
    SignatureHex::from_static(SIGNATURE),
    place(100, I128X18::ONE),
  );
  assert_eq!(
    session
      .send_execute(
        GatewayExecute::CancelAndPlace(Box::new(replacement)),
        &codec
      )
      .unwrap(),
    Some(100)
  );
  session.poll_outbound().unwrap();
  let reply = session.receive_response(
    1,
    br#"{"status":"success","id":100,"request_type":"execute_cancel_and_place"}"#,
    &codec,
  );
  assert_eq!(reply.request().unwrap().caller_ids(), &[Some(100)]);

  let duplicate = PlaceOrdersExecute::new(ThinVec::from(vec![
    place(11, I128X18::ONE),
    place(11, I128X18::ONE),
  ]));
  assert!(
    session
      .send_execute(GatewayExecute::PlaceOrders(duplicate), &codec)
      .unwrap_err()
      .is_duplicate_request_id()
  );
  assert!(session.poll_outbound().is_none());
}

#[test]
fn heartbeat_expiry_discards_unsent_frames_before_reconnect() {
  let codec = DefaultJsonCodec::default();
  let heartbeat = WsGatewayConfig::new()
    .heartbeat()
    .with_ping_interval_ms(10_000)
    .with_pong_timeout_ms(5_000);
  let mut session = WsGatewaySession::new(WsGatewayConfig::new().with_heartbeat(heartbeat));
  session.on_connected(0);
  session.send_execute(single(7), &codec).unwrap();
  assert!(session.poll_outbound().unwrap().is_send_text());
  session.on_tick(10_000);
  assert!(session.poll_outbound().unwrap().is_send_ping());
  session.send_execute(cancel(8), &codec).unwrap();
  session.on_tick(15_000);
  assert!(!session.is_connected());
  assert!(
    session
      .send_execute(single(9), &codec)
      .unwrap_err()
      .is_not_connected()
  );
  assert!(session.poll_outbound().unwrap().is_reconnect());
  assert!(session.poll_outbound().is_none());
  let first = session.poll_outcome().unwrap();
  let second = session.poll_outcome().unwrap();
  assert_eq!(
    (first.request().caller_ids(), first.disposition()),
    (&[Some(7)][..], WsGatewayDisposition::Unknown)
  );
  assert_eq!(
    (second.request().caller_ids(), second.disposition()),
    (&[Some(8)][..], WsGatewayDisposition::NotSent)
  );
  session.on_tick(20_000);
  assert!(session.poll_outbound().is_none());
  assert!(session.poll_outcome().is_none());
}

#[test]
fn tagged_and_untagged_orders_do_not_cross_match() {
  let codec = DefaultJsonCodec::default();
  let untagged = || GatewayExecute::PlaceOrder(Box::new(place_without_id(I128X18::ONE)));
  let mut session = WsGatewaySession::new(WsGatewayConfig::new());
  session.on_connected(0);
  session.send_execute(single(7), &codec).unwrap();
  assert!(
    session
      .send_execute(untagged(), &codec)
      .unwrap_err()
      .is_ambiguous_request()
  );
  assert!(
    session
      .send_execute(single(7), &codec)
      .unwrap_err()
      .is_duplicate_request_id()
  );
  session.poll_outbound().unwrap();
  let missing_id_success = session.receive_response(1, br#"{"status":"success","request_type":"execute_place_order","data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#, &codec);
  assert!(missing_id_success.request().is_none());
  assert_eq!(session.in_flight_count(), 1);
  let matched = session.receive_response(2, br#"{"status":"success","id":7,"request_type":"execute_place_order","data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#, &codec);
  assert_eq!(matched.request().unwrap().caller_ids(), &[Some(7)]);
  assert!(
    matched
      .decode::<PlaceOrderResponse, _>(&codec)
      .unwrap()
      .is_success()
  );

  session.send_execute(untagged(), &codec).unwrap();
  assert!(
    session
      .send_execute(single(8), &codec)
      .unwrap_err()
      .is_ambiguous_request()
  );
  session.poll_outbound().unwrap();
  let untagged_answer = session.receive_response(
    3,
    br#"{"status":"success","request_type":"execute_place_order"}"#,
    &codec,
  );
  assert_eq!(untagged_answer.request().unwrap().caller_ids(), &[None]);

  session.send_execute(single(9), &codec).unwrap();
  session.poll_outbound().unwrap();
  let rejection = session.receive_response(
    4,
    br#"{"status":"failure","request_type":"execute_place_order","error":"rejected"}"#,
    &codec,
  );
  assert_eq!(rejection.request().unwrap().caller_ids(), &[Some(9)]);
  assert!(rejection.decode::<Empty, _>(&codec).unwrap().is_failure());
  assert_eq!(session.in_flight_count(), 0);

  session.send_execute(single(10), &codec).unwrap();
  session.send_execute(single(11), &codec).unwrap();
  session.poll_outbound().unwrap();
  session.poll_outbound().unwrap();
  let ambiguous = session.receive_response(
    5,
    br#"{"status":"failure","request_type":"execute_place_order","error":"rejected"}"#,
    &codec,
  );
  assert!(ambiguous.request().is_none());
  assert_eq!(session.in_flight_count(), 2);
  let eleven = session.receive_response(
    6,
    br#"{"status":"failure","id":11,"error":"rejected"}"#,
    &codec,
  );
  let ten = session.receive_response(
    7,
    br#"{"status":"failure","id":10,"error":"rejected"}"#,
    &codec,
  );
  assert_eq!(eleven.request().unwrap().caller_ids(), &[Some(11)]);
  assert_eq!(ten.request().unwrap().caller_ids(), &[Some(10)]);
}
