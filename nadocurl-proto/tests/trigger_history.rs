#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  EncodedBody, HttpOperation, SerdeJson,
  http::trigger::ListTriggerOrders,
  types::{
    OrderDigest, SignatureHex, Subaccount, TimestampMs, TimestampSec,
    trigger::{ListTriggerOrdersQuery, ListTriggerOrdersTx},
  },
};

#[test]
fn trigger_history_http_preserves_units_and_structured_status() {
  let query = ListTriggerOrdersQuery::new(
    ListTriggerOrdersTx::new(Subaccount::ZERO, TimestampMs::new(1_688_768_157_050)),
    SignatureHex::from_static("0x11"),
  )
  .with_max_update_time(TimestampSec::new(1_688_768_157));
  let op = ListTriggerOrders::new(query);
  let encoded = op.encode(&SerdeJson).unwrap();
  assert!(encoded.idempotent());
  let EncodedBody::Json(body) = encoded.body() else {
    panic!("expected JSON body")
  };
  let text = core::str::from_utf8(body).unwrap();
  assert!(text.contains("\"max_update_time\":1688768157"), "{text}");
  assert!(text.contains("\"recvTime\":\"1688768157050\""), "{text}");
  let response = op.decode(200, br#"{
    "status":"success",
    "data":{"orders":[
      {"order":{"order":{"sender":"0x0000000000000000000000000000000000000000000000000000000000000000","priceX18":"1","amount":"1","expiration":"2000000000","nonce":"1"},"signature":"0x11","product_id":3,"spot_leverage":false,"trigger":{"price_above":"1"},"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"},"status":"waiting_price","placed_at":1688768157000,"updated_at":1688768157050},
      {"order":{"order":{"sender":"0x0000000000000000000000000000000000000000000000000000000000000000","priceX18":"1","amount":"1","expiration":"2000000000","nonce":"1","appendix":"1"},"signature":"0x11","product_id":3,"trigger":{"price_trigger":{"price_requirement":{"oracle_price_below":"1"}}},"digest":"0x2222222222222222222222222222222222222222222222222222222222222222"},"status":{"otc_pending_resolution":{"deal_id":"42"}},"updated_at":1688768157050}
    ]}
  }"#, &SerdeJson).unwrap();
  let records = response.orders();
  assert_eq!(records.len(), 2);
  assert_eq!(records[0].order().digest(), OrderDigest::new([0x11; 32]));
  assert_eq!(records[1].order().digest(), OrderDigest::new([0x22; 32]));
  assert_eq!(records[0].order().spot_leverage(), Some(false));
  assert_eq!(records[0].order().order().appendix(), None);
  assert_eq!(
    records[0].placed_at(),
    Some(TimestampMs::new(1_688_768_157_000))
  );
  assert_eq!(
    records[0].updated_at(),
    Some(TimestampMs::new(1_688_768_157_050))
  );
  assert_eq!(records[1].status().otc_deal_id(), Some("42"));
}
