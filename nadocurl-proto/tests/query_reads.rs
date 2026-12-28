#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  HttpOperation, JsonCodec, SerdeJson, WsGatewayConfig, WsGatewaySession, WsOutbound,
  http::gateway::{GetMaxWithdrawable, GetSubaccountInfo},
  types::{
    ProductId, Subaccount, ThinVec, Utf8Bytes,
    gateway::query::{GatewayQuery, MaxWithdrawableQuery, SubaccountInfoQuery},
  },
};

fn txns() -> ThinVec<Utf8Bytes> {
  ThinVec::from_slice(&[
    Utf8Bytes::from_static(r#"{"apply_delta":{"product_id":2,"amount_delta":"1"}}"#),
    Utf8Bytes::from_static(r#"{"apply_delta":{"product_id":4,"amount_delta":"-2"}}"#),
  ])
}

#[test]
fn simulation_weights_and_http_wire_round_trip() {
  let one = ThinVec::from_slice(&[Utf8Bytes::from_static(
    r#"{"apply_delta":{"product_id":2}}"#,
  )]);
  for (query, weight) in [
    (SubaccountInfoQuery::new(Subaccount::ZERO), 2),
    (
      SubaccountInfoQuery::new(Subaccount::ZERO).with_txns(one),
      10,
    ),
    (
      SubaccountInfoQuery::new(Subaccount::ZERO).with_txns(txns()),
      10,
    ),
    (
      SubaccountInfoQuery::new(Subaccount::ZERO)
        .with_txns(txns())
        .with_pre_state(true),
      15,
    ),
  ] {
    let request = GetSubaccountInfo::new(query.clone())
      .encode(&SerdeJson)
      .unwrap();
    assert_eq!(request.weight(), weight);
    let decoded: GatewayQuery = SerdeJson.decode_slice(request.body().as_bytes()).unwrap();
    assert_eq!(decoded, GatewayQuery::SubaccountInfo(query));
    if weight == 15 {
      let body = core::str::from_utf8(request.body().as_bytes()).unwrap();
      assert!(body.contains(r#""pre_state":"true""#));
      assert!(body.contains(r#""txns":"["#));
    }
  }
}

#[test]
fn invalid_queries_are_rejected_before_http_and_websocket_enqueue() {
  let mut session = WsGatewaySession::new(WsGatewayConfig::default());
  session.on_connected(0);
  for invalid in ["[", "1", "[]", "\"x\""] {
    let query = SubaccountInfoQuery::new(Subaccount::ZERO)
      .with_txns(ThinVec::from_slice(&[Utf8Bytes::copy_from_str(invalid)]));
    assert!(
      GetSubaccountInfo::new(query.clone())
        .encode(&SerdeJson)
        .is_err()
    );
    assert!(
      session
        .send_query(GatewayQuery::SubaccountInfo(query), &SerdeJson)
        .is_err()
    );
    assert!(session.poll_outbound().is_none());
  }
  let invalid =
    MaxWithdrawableQuery::new(Subaccount::ZERO, ProductId::new(2)).with_recipient(Subaccount::ZERO);
  assert!(GetMaxWithdrawable::new(invalid).encode(&SerdeJson).is_err());
  assert!(
    session
      .send_query(GatewayQuery::MaxWithdrawable(invalid), &SerdeJson)
      .is_err()
  );
  assert!(session.poll_outbound().is_none());

  let valid = MaxWithdrawableQuery::new(Subaccount::ZERO, ProductId::QUOTE)
    .with_recipient(Subaccount::ZERO)
    .with_dynamic_fee(true);
  assert!(GetMaxWithdrawable::new(valid).encode(&SerdeJson).is_ok());
  session
    .send_query(GatewayQuery::MaxWithdrawable(valid), &SerdeJson)
    .unwrap();
  assert!(matches!(
    session.poll_outbound(),
    Some(WsOutbound::SendText(_))
  ));
}

#[test]
fn http_withdrawal_response_retains_dynamic_fee() {
  let op = GetMaxWithdrawable::new(
    MaxWithdrawableQuery::new(Subaccount::ZERO, ProductId::QUOTE).with_dynamic_fee(true),
  );
  let result = op
    .decode(
      200,
      br#"{"status":"success","data":{"max_withdrawable":"42","fee_x18":"0"}}"#,
      &SerdeJson,
    )
    .unwrap();
  assert_eq!(result.max_withdrawable().raw(), 42);
  assert_eq!(result.fee_x18().unwrap().raw(), 0);
}
