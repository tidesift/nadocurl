#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  DefaultJsonCodec, GatewayWsVersion, WsGatewayConfig, WsGatewayDisposition, WsGatewaySession,
  types::{
    Empty, EvmAddress, I128X18, OrderAppendix, OrderDigest, OrderNonce, ProductId, SignatureHex,
    Subaccount, ThinVec, TimestampMs, TimestampSec,
    gateway::{
      execute::{
        CancelAndPlaceExecute, CancelProductOrdersExecute, Cancellation, CancellationProducts,
        GatewayExecute, Order, PlaceOrderExecute, PlaceOrderOutcome, PlaceOrderResponse,
        PlaceOrdersExecute,
      },
      query::GatewayQuery,
    },
  },
};

const SIGNATURE: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

fn place(id: u64, amount: I128X18) -> PlaceOrderExecute {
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
  .with_id(id)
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
