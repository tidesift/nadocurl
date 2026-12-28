#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_types::{
  I128X18, PositionDirection, ProductId, Subaccount, ThinVec, Utf8Bytes,
  gateway::query::{
    GatewayQuery, MaxNlpQuery, MaxOrderSizeQuery, MaxWithdrawable, MaxWithdrawableQuery,
    SubaccountInfo, SubaccountInfoQuery,
  },
};

#[test]
fn sizing_options_are_strings_and_preserve_explicit_values() {
  let order = GatewayQuery::MaxOrderSize(
    MaxOrderSizeQuery::new(
      Subaccount::ZERO,
      ProductId::new(2),
      I128X18::from_whole(100),
      PositionDirection::Short,
    )
    .with_spot_leverage(false)
    .with_reduce_only(true)
    .with_isolated(false)
    .with_avg_price_x18(I128X18::from_whole(99)),
  );
  let wire = serde_json::to_value(&order).unwrap();
  assert_eq!(wire["spot_leverage"], "false");
  assert_eq!(wire["reduce_only"], "true");
  assert_eq!(wire["isolated"], "false");
  assert_eq!(wire["avg_price_x18"], "99000000000000000000");
  assert_eq!(serde_json::from_value::<GatewayQuery>(wire).unwrap(), order);

  let withdraw = GatewayQuery::MaxWithdrawable(
    MaxWithdrawableQuery::new(Subaccount::ZERO, ProductId::QUOTE)
      .with_spot_leverage(false)
      .with_dynamic_fee(true)
      .with_recipient(Subaccount::ZERO),
  );
  let wire = serde_json::to_value(&withdraw).unwrap();
  assert_eq!(wire["spot_leverage"], "false");
  assert_eq!(wire["dynamic_fee"], "true");
  assert!(wire["recipient"].is_string());
  assert_eq!(
    serde_json::from_value::<GatewayQuery>(wire).unwrap(),
    withdraw
  );
  let no_dynamic_fee = GatewayQuery::MaxWithdrawable(
    MaxWithdrawableQuery::new(Subaccount::ZERO, ProductId::QUOTE).with_dynamic_fee(false),
  );
  assert_eq!(
    serde_json::to_value(no_dynamic_fee).unwrap()["dynamic_fee"],
    "false"
  );

  let mint =
    GatewayQuery::MaxNlpMintable(MaxNlpQuery::new(Subaccount::ZERO).with_spot_leverage(true));
  assert_eq!(serde_json::to_value(mint).unwrap()["spot_leverage"], "true");
  let omitted = GatewayQuery::MaxWithdrawable(MaxWithdrawableQuery::new(
    Subaccount::ZERO,
    ProductId::QUOTE,
  ));
  let wire = serde_json::to_value(omitted).unwrap();
  assert!(wire.get("spot_leverage").is_none());
  assert!(wire.get("dynamic_fee").is_none());
  assert!(wire.get("recipient").is_none());

  let response: MaxWithdrawable =
    serde_json::from_str(r#"{"max_withdrawable":"42","fee_x18":"0"}"#).unwrap();
  assert_eq!(response.max_withdrawable().raw(), 42);
  assert_eq!(response.fee_x18(), Some(I128X18::ZERO));
}

#[test]
fn simulation_serializes_one_string_containing_ordered_objects() {
  let txns = ThinVec::from_slice(&[
    Utf8Bytes::from_static(r#"{"apply_delta":{"product_id":2,"amount_delta":"1"}}"#),
    Utf8Bytes::from_static(r#"{"apply_delta":{"product_id":4,"amount_delta":"-2"}}"#),
  ]);
  let query = GatewayQuery::SubaccountInfo(
    SubaccountInfoQuery::new(Subaccount::ZERO)
      .with_txns(txns)
      .with_pre_state(true),
  );
  let wire = serde_json::to_value(&query).unwrap();
  assert_eq!(wire["pre_state"], "true");
  let inner = wire["txns"].as_str().unwrap();
  let objects: Vec<serde_json::Value> = serde_json::from_str(inner).unwrap();
  assert_eq!(objects.len(), 2);
  assert_eq!(objects[0]["apply_delta"]["product_id"], 2);
  assert_eq!(objects[0]["apply_delta"]["amount_delta"], "1");
  assert_eq!(objects[1]["apply_delta"]["product_id"], 4);
  assert_eq!(objects[1]["apply_delta"]["amount_delta"], "-2");
  assert_eq!(serde_json::from_value::<GatewayQuery>(wire).unwrap(), query);
  let no_pre_state =
    GatewayQuery::SubaccountInfo(SubaccountInfoQuery::new(Subaccount::ZERO).with_pre_state(false));
  assert_eq!(
    serde_json::to_value(no_pre_state).unwrap()["pre_state"],
    "false"
  );

  for invalid in ["[", "1", "[]", "\"x\""] {
    let query = SubaccountInfoQuery::new(Subaccount::ZERO)
      .with_txns(ThinVec::from_slice(&[Utf8Bytes::copy_from_str(invalid)]));
    assert!(!query.txns_are_valid(), "{invalid}");
    assert!(
      serde_json::to_string(&GatewayQuery::SubaccountInfo(query)).is_err(),
      "{invalid}"
    );
  }
  assert!(serde_json::from_str::<GatewayQuery>(r#"{"type":"subaccount_info","subaccount":"0x0000000000000000000000000000000000000000000000000000000000000000","txns":"[1]"}"#).is_err());
}

#[test]
fn simulated_response_retains_pre_state() {
  let info: SubaccountInfo = serde_json::from_str(r#"{
    "subaccount":"0x0000000000000000000000000000000000000000000000000000000000000000",
    "exists":true,
    "healths":[{"assets":"1","liabilities":"0","health":"1"},{"assets":"1","liabilities":"0","health":"1"},{"assets":"1","liabilities":"0","health":"1"}],
    "health_contributions":[],"spot_count":0,"perp_count":0,"spot_balances":[],"perp_balances":[],"spot_products":[],"perp_products":[],
    "pre_state":{"healths":[{"assets":"2","liabilities":"0","health":"2"}],"health_contributions":[["2","2","2"]],"spot_balances":[],"perp_balances":[]}
  }"#).unwrap();
  let before = info.pre_state();
  let pre_state = before.as_ref().unwrap();
  assert_eq!(pre_state.healths()[0].health().raw(), 2);
  assert_eq!(pre_state.health_contributions()[0][0].raw(), 2);
}
