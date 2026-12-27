#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_types::{
  OrderAppendix, OrderDigest, SignatureHex, Subaccount, TimestampMs, TimestampSec,
  archive::MatchEvent,
  trigger::{
    HistoricalPriceRequirement, ListTriggerOrdersQuery, ListTriggerOrdersResponse,
    ListTriggerOrdersTx, TriggerHistoryCriteria,
  },
};
use serde_json::{Value, json};

const SUB: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";
const DIGEST_A: &str = "0x1111111111111111111111111111111111111111111111111111111111111111";
const DIGEST_B: &str = "0x2222222222222222222222222222222222222222222222222222222222222222";

fn history_order(digest: &str, trigger: Value, appendix: Option<&str>) -> Value {
  let mut order = json!({
    "sender": SUB,
    "priceX18": "100000000000000000000",
    "amount": "1",
    "expiration": "2000000000",
    "nonce": "1"
  });
  if let Some(appendix) = appendix {
    order["appendix"] = json!(appendix);
  }
  json!({
    "order": order,
    "product_id": 3,
    "signature": "0x11",
    "trigger": trigger,
    "digest": digest
  })
}

#[test]
fn history_roundtrip_retains_explicit_spot_leverage() {
  let mut order = history_order(
    DIGEST_A,
    json!({"price_trigger": {"price_requirement": {"oracle_price_below": "1"}}}),
    Some("1"),
  );
  order["spot_leverage"] = json!(false);
  let wire = json!({"orders": [{"order": order, "status": "waiting_price", "updated_at": 1688768157050u64}]});
  let response: ListTriggerOrdersResponse = serde_json::from_value(wire.clone()).unwrap();
  assert_eq!(serde_json::to_value(response).unwrap(), wire);
}

#[test]
fn history_keeps_both_criteria_shapes_statuses_and_millisecond_timestamps() {
  let mut flat = history_order(
    DIGEST_A,
    json!({"price_above": "100000000000000000000"}),
    None,
  );
  flat["spot_leverage"] = json!(false);
  let nested = history_order(
    DIGEST_B,
    json!({"price_trigger": {
      "price_requirement": {"last_price_below": "99000000000000000000"},
      "dependency": {"digest": DIGEST_A, "on_partial_fill": false}
    }}),
    Some("1"),
  );
  let unknown = history_order(DIGEST_A, json!({"price_below": "1"}), None);
  let wire = json!({"orders": [
    {"order": flat, "status": "waiting_price", "placed_at": 1688768157000u64, "updated_at": 1688768157050u64},
    {"order": nested, "status": {"otc_pending_resolution": {"deal_id": "42"}}, "updated_at": 1688768157050u64},
    {"order": unknown, "status": "future_status"}
  ]});
  let response: ListTriggerOrdersResponse = serde_json::from_value(wire.clone()).unwrap();
  let orders = response.orders();
  assert_eq!(orders.len(), 3);
  assert_eq!(orders[0].order().digest(), OrderDigest::new([0x11; 32]));
  assert_eq!(orders[1].order().digest(), OrderDigest::new([0x22; 32]));
  assert_eq!(orders[0].order().spot_leverage(), Some(false));
  assert_eq!(orders[1].order().spot_leverage(), None);
  assert_eq!(orders[0].order().order().appendix(), None);
  assert_eq!(
    orders[1].order().order().appendix(),
    Some(OrderAppendix::from_raw(1))
  );
  assert!(
    matches!(orders[0].order().trigger(), TriggerHistoryCriteria::Flat(HistoricalPriceRequirement::PriceAbove(value)) if value.raw() == 100_000_000_000_000_000_000)
  );
  assert!(matches!(
    orders[1].order().trigger(),
    TriggerHistoryCriteria::Nested(_)
  ));
  assert_eq!(orders[0].status().name(), Some("waiting_price"));
  assert_eq!(orders[1].status().otc_deal_id(), Some("42"));
  assert_eq!(orders[2].status().name(), Some("future_status"));
  assert_eq!(
    orders[0].placed_at(),
    Some(TimestampMs::new(1_688_768_157_000))
  );
  assert_eq!(
    orders[0].updated_at(),
    Some(TimestampMs::new(1_688_768_157_050))
  );
  assert_eq!(orders[1].placed_at(), None);
  assert_eq!(orders[2].updated_at(), None);

  let serialized = serde_json::to_value(&response).unwrap();
  assert_eq!(serialized, wire);
  let again: ListTriggerOrdersResponse = serde_json::from_value(serialized).unwrap();
  assert_eq!(again, response);
}

#[test]
fn history_rejects_unknown_structured_status_without_dropping_it() {
  let order = history_order(DIGEST_A, json!({"price_above": "1"}), None);
  for status in [
    json!({"future_state": {"detail": "x"}}),
    json!({"otc_pending_resolution": {"deal_id": "42", "extra": "x"}}),
  ] {
    assert!(
      serde_json::from_value::<ListTriggerOrdersResponse>(
        json!({"orders": [{"order": order.clone(), "status": status}]})
      )
      .is_err()
    );
  }
}

#[test]
fn trigger_cursor_is_numeric_seconds_and_auth_time_stays_quoted_milliseconds() {
  let query = ListTriggerOrdersQuery::new(
    ListTriggerOrdersTx::new(Subaccount::ZERO, TimestampMs::new(1_688_768_157_050)),
    SignatureHex::from_static("0x11"),
  )
  .with_max_update_time(TimestampSec::new(1_688_768_157));
  let wire = serde_json::to_value(&query).unwrap();
  assert_eq!(wire["max_update_time"], json!(1688768157u64));
  assert_eq!(wire["tx"]["recvTime"], json!("1688768157050"));
  let decoded: ListTriggerOrdersQuery = serde_json::from_value(wire.clone()).unwrap();
  assert_eq!(
    decoded.max_update_time(),
    Some(TimestampSec::new(1_688_768_157))
  );
  let mut invalid = wire;
  invalid["max_update_time"] = json!(-1);
  assert!(serde_json::from_value::<ListTriggerOrdersQuery>(invalid).is_err());
}

#[test]
fn archive_match_accepts_and_preserves_an_omitted_appendix() {
  let mut wire = json!({
    "digest": DIGEST_A,
    "order": {"sender": SUB, "priceX18": "100", "amount": "1", "expiration": "2000000000", "nonce": "1"},
    "base_filled": "1", "quote_filled": "100", "fee": "0", "sequencer_fee": "0",
    "cumulative_fee": "0", "cumulative_base_filled": "1", "cumulative_quote_filled": "100",
    "submission_idx": "7"
  });
  let event: MatchEvent = serde_json::from_value(wire.clone()).unwrap();
  assert_eq!(event.order().appendix(), None);
  assert_eq!(event.order().price_x18().raw(), 100);
  assert_eq!(serde_json::to_value(&event).unwrap(), wire);
  wire["order"]["appendix"] = json!("1");
  let event: MatchEvent = serde_json::from_value(wire.clone()).unwrap();
  assert_eq!(event.order().appendix(), Some(OrderAppendix::from_raw(1)));
  assert_eq!(serde_json::to_value(&event).unwrap(), wire);
}
