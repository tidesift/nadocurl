#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  DefaultJsonCodec, HttpOperation,
  http::v2::GetV2OrderBook,
  types::{Decimal, Symbol},
};

#[test]
fn default_http_codec_preserves_orderbook_numbers_or_rejects_excess_precision() {
  let operation = GetV2OrderBook::new(Symbol::from_static("BTC-PERP_USDT0"), 10);
  let codec = DefaultJsonCodec::default();
  let book = operation
    .decode(
      200,
      br#"{"ticker_id":"BTC-PERP_USDT0","bids":[[100,1.000000000000000001]],"asks":[[101,0],[102,2]],"timestamp":100}"#,
      &codec,
    )
    .unwrap();
  assert_eq!(book.bids()[0][0], Decimal::from(100));
  assert_eq!(book.bids()[0][1].to_string(), "1.000000000000000001");
  assert!(book.asks()[0][1].is_zero());
  assert_eq!(book.asks()[1][1], Decimal::from(2));
  assert!(
    operation
      .decode(
        200,
        br#"{"ticker_id":"BTC-PERP_USDT0","bids":[[100,0.00000000000000000000000000001]],"asks":[],"timestamp":100}"#,
        &codec,
      )
      .is_err()
  );
}
