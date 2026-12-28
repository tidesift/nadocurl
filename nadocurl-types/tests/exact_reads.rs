use nadocurl_types::Decimal;

#[test]
fn plain_and_exponent_decimals_are_exact() {
  for (input, expected, scale) in [
    ("0E-10", "0.0000000000", 10),
    ("1.3E-7", "0.00000013", 8),
    ("1.00e+1", "10.0", 1),
    (
      "0.00000000000000000000000000001e1",
      "0.0000000000000000000000000001",
      28,
    ),
    (
      "79228162514264337593543950335",
      "79228162514264337593543950335",
      0,
    ),
    (
      "792281625142643375935439503350e-1",
      "79228162514264337593543950335",
      0,
    ),
  ] {
    let value = Decimal::from_str_exact(input).unwrap();
    assert_eq!(value.to_string(), expected, "{input}");
    assert_eq!(value.scale(), scale, "{input}");
    assert_eq!(input.parse::<Decimal>().unwrap(), value, "{input}");
  }
  for input in [
    "0.00000000000000000000000000001",
    "1e-29",
    "79228162514264337593543950336",
    "1e999999999999999999999999999999999",
    "1e",
    "1e+",
    "1e2e3",
    "1.2.3",
  ] {
    assert!(Decimal::from_str_exact(input).is_err(), "{input}");
    assert!(input.parse::<Decimal>().is_err(), "{input}");
  }
}

#[cfg(feature = "serde")]
#[test]
fn direct_decimal_serde_uses_the_same_exact_parser() {
  let value: Decimal = serde_json::from_str(r#""1.3E-7""#).unwrap();
  assert_eq!(value.to_string(), "0.00000013");
  let value: Decimal = serde_json::from_str(r#""0.00000000000000000000000000001e1""#).unwrap();
  assert_eq!(value.to_string(), "0.0000000000000000000000000001");
  assert!(serde_json::from_str::<Decimal>(r#""0.00000000000000000000000000001""#).is_err());
  assert!(serde_json::from_str::<Decimal>("1.0").is_err());
  let x18: nadocurl_types::I128X18 = serde_json::from_str(r#""-1275000000000000000000""#).unwrap();
  assert_eq!(x18.raw(), -1_275_000_000_000_000_000_000);
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[test]
fn numeric_orderbook_and_optional_decimals_keep_token_precision() {
  use nadocurl_types::gateway::v2::{V2Asset, V2OrderBook, V2Trade};

  let book: V2OrderBook = serde_json::from_str(
    r#"{"ticker_id":"BTC-PERP_USDT0","bids":[[100,1.000000000000000001]],"asks":[[101,0],[102,2]],"timestamp":100}"#,
  )
  .unwrap();
  assert_eq!(book.bids()[0][0], Decimal::from(100));
  assert_eq!(book.bids()[0][1].to_string(), "1.000000000000000001");
  assert!(book.asks()[0][1].is_zero());
  assert_eq!(book.asks()[1][1], Decimal::from(2));

  let asset: V2Asset = serde_json::from_str(
    r#"{"product_id":1,"ticker_id":null,"symbol":"T","name":"Token","market_type":null,"taker_fee":0.00000000000000000000000000001e1,"maker_fee":null,"can_withdraw":true,"can_deposit":true}"#,
  )
  .unwrap();
  assert_eq!(
    asset.taker_fee().unwrap().to_string(),
    "0.0000000000000000000000000001"
  );
  assert_eq!(asset.maker_fee(), None);

  let trade: V2Trade = serde_json::from_str(
    r#"{"ticker_id":"BTC-PERP_USDT0","trade_id":1,"price":"1.3E-7","base_filled":1.000000000000000001,"quote_filled":2,"timestamp":100,"trade_type":"buy"}"#,
  )
  .unwrap();
  assert_eq!(trade.price().to_string(), "0.00000013");
  assert_eq!(trade.base_filled().to_string(), "1.000000000000000001");

  assert!(serde_json::from_str::<V2Asset>(
    r#"{"product_id":1,"ticker_id":null,"symbol":"T","name":"Token","market_type":null,"taker_fee":1e-29,"maker_fee":null,"can_withdraw":true,"can_deposit":true}"#,
  )
  .is_err());

  for quantity in ["0.00000000000000000000000000001", "1e-29"] {
    let raw = format!(
      r#"{{"ticker_id":"BTC-PERP_USDT0","bids":[[100,{quantity}]],"asks":[],"timestamp":100}}"#
    );
    assert!(serde_json::from_str::<V2OrderBook>(&raw).is_err());
  }
}
