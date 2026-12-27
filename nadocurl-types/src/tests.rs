// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use core::{mem::size_of, str::FromStr, time::Duration};
use std::string::ToString;

use crate::{
  BuilderFeeDeciBps, BuilderId, CandlestickGranularity, ChainId, Decimal, ErrorCode, EvmAddress,
  FixedConversionError, HealthKind, I128X18, InvalidOrderAppendixError, InvalidOrderNonceError,
  InvalidSubaccountNameError, OrderAppendix, OrderDigest, OrderNonce, OrderSide, OrderType,
  PositionDirection, ProductId, ProductType, ResponseStatus, Subaccount, ThinVec, TimestampMs,
  TimestampNs, TimestampSec, TriggerKind, TwapAppendixParams, TxHash, U128X18, Utf8Bytes, WsMethod,
  X18_SCALE_I128, X18_SCALE_U128,
};

#[test]
fn fixed_point_and_decimal_conversions() {
  let wide = Decimal::from_str_exact("17443152.5926000000000000").unwrap();
  assert_eq!(wide.to_string(), "17443152.5926000000000000");
  assert_eq!(wide.normalize().to_string(), "17443152.5926");
  assert_eq!(wide.scale(), 16);
  assert!(wide.is_positive());
  assert!(!wide.is_negative());
  assert!(!wide.is_zero());

  let from_utf8 = Decimal::try_from(Utf8Bytes::from_static("46851.2500")).unwrap();
  assert_eq!(from_utf8.to_string(), "46851.2500");

  // Live 26-digit negative NLP vault health from live_nlp.json.
  let nlp_health = I128X18::from_str("-11000283661236613539298247").unwrap();
  assert!(nlp_health.is_negative());
  let nlp_dec = nlp_health.to_decimal().unwrap();
  assert_eq!(nlp_dec.to_string(), "-11000283.661236613539298247");
  assert_eq!(I128X18::try_from_decimal(nlp_dec).unwrap(), nlp_health);

  // Large exact integer exceeding 96-bit mantissa at scale 18 normalizes losslessly.
  let big_exact = I128X18::from_whole(100_000_000_000);
  assert_eq!(big_exact.to_decimal().unwrap().to_string(), "100000000000");
  assert_eq!(
    I128X18::try_from_decimal(big_exact.to_decimal().unwrap()).unwrap(),
    big_exact
  );

  // Non-zero 19th fractional digit is rejected without silent truncation.
  let too_precise = Decimal::from_str_exact("0.0000000000000000001").unwrap();
  assert_eq!(
    I128X18::try_from_decimal(too_precise),
    Err(FixedConversionError::ExcessPrecision(19))
  );

  // Trailing zeros beyond 18 decimal places normalize cleanly.
  let trailing_zero = Decimal::from_str_exact("1.50000000000000000000").unwrap();
  assert_eq!(
    I128X18::try_from_decimal(trailing_zero).unwrap(),
    I128X18::from_raw(1_500_000_000_000_000_000)
  );
  assert_eq!(I128X18::ONE.raw(), X18_SCALE_I128);
  assert_eq!(I128X18::NEG_ONE.checked_abs(), Some(I128X18::ONE));
  assert_eq!(I128X18::from_raw(i128::MIN).checked_abs(), None);
  assert_eq!(I128X18::from_raw(i128::MIN).checked_neg(), None);

  // U128X18 conversions and negative rejection.
  assert_eq!(U128X18::ONE.raw(), X18_SCALE_U128);
  assert_eq!(
    U128X18::from_whole(250).to_decimal().unwrap().normalize(),
    Decimal::from(250_u32)
  );
  assert_eq!(
    U128X18::try_from_decimal(-Decimal::ONE),
    Err(FixedConversionError::NegativeValue)
  );
  assert_eq!(
    U128X18::from_raw(u128::MAX).to_signed(),
    Err(FixedConversionError::Overflow)
  );
  assert_eq!(Decimal::TEN.checked_div(Decimal::ZERO), None);
}

#[test]
fn ids_addresses_subaccounts_and_nonces() {
  // Per-product EIP-712 verifyingContract derivation for BTC-PERP (product_id = 2).
  let btc_verifying = ProductId::new(2).verifying_contract();
  assert_eq!(
    btc_verifying.to_string(),
    "0x0000000000000000000000000000000000000002"
  );
  assert_eq!(
    EvmAddress::MAINNET_ENDPOINT.to_string(),
    "0x05ec92d78ed421f3d3ada77ffde167106565974e"
  );
  assert_eq!(
    EvmAddress::TESTNET_ENDPOINT.to_string(),
    "0x698d87105274292b5673367dec81874ce3633ac2"
  );
  assert!(EvmAddress::ZERO.is_zero());
  assert!(EvmAddress::from_hex("0x1234").is_err());
  assert!(EvmAddress::from_hex("05ec92d78ed421f3d3ada77ffde167106565974e").is_err());

  // 32-byte subaccount = 20-byte owner || 12-byte right-zero-padded UTF-8 name.
  let owner = EvmAddress::MAINNET_ENDPOINT;
  let sub = Subaccount::from_owner_and_name(owner, "default").unwrap();
  assert_eq!(sub, Subaccount::default_for(owner));
  assert_eq!(sub.owner(), owner);
  assert_eq!(sub.name_str().unwrap(), "default");
  assert_eq!(sub.name_bytes(), *b"default\0\0\0\0\0");
  assert_eq!(Subaccount::from_hex(&sub.to_string()).unwrap(), sub);
  assert_eq!(
    Subaccount::from_owner_and_name(owner, "thirteenbytes"),
    Err(InvalidSubaccountNameError::TooLong(13))
  );
  assert_eq!(
    Subaccount::from_owner_and_name(owner, "bad\0name"),
    Err(InvalidSubaccountNameError::InteriorNul)
  );

  // NLP pool 0 subaccount (0x0000...0002).
  let nlp_sub =
    Subaccount::from_hex("0x0000000000000000000000000000000000000000000000000000000000000002")
      .unwrap();
  assert_eq!(nlp_sub.as_bytes()[31], 2);

  // OrderDigest and TxHash round-trips.
  let digest =
    OrderDigest::from_hex("0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
      .unwrap();
  assert_eq!(
    digest.to_string(),
    "0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
  );
  let tx_hash =
    TxHash::from_hex("0x0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef").unwrap();
  assert_eq!(tx_hash.as_bytes()[0], 0x01);

  // 64-bit OrderNonce bit packing: (recv_time_ms << 20) | random_20bit.
  let recv = TimestampMs::new(1_797_009_460_121);
  let nonce = OrderNonce::try_pack(recv, 0xA_BCDE).unwrap();
  assert_eq!(nonce.recv_time_ms(), recv);
  assert_eq!(nonce.random_bits(), 0xA_BCDE);
  assert_eq!(nonce.get(), (1_797_009_460_121_u64 << 20) | 0xA_BCDE);
  assert_eq!(
    OrderNonce::try_pack(recv, 0x10_0000),
    Err(InvalidOrderNonceError::RandomBitsOverflow(0x10_0000))
  );
  assert_eq!(
    OrderNonce::try_pack(TimestampMs::new(OrderNonce::MAX_RECV_TIME_MS + 1), 1),
    Err(InvalidOrderNonceError::RecvTimeOverflow(
      OrderNonce::MAX_RECV_TIME_MS + 1
    ))
  );

  // Chain IDs and unit-explicit timestamps.
  assert_eq!(ChainId::INK_MAINNET.get(), 57_073);
  assert_eq!(ChainId::INK_SEPOLIA.get(), 763_373);
  let ns = TimestampNs::new(1_797_009_460_121_593_487);
  assert_eq!(
    ns.as_millis_trunc(),
    Some(TimestampMs::new(1_797_009_460_121))
  );
  assert_eq!(ns.as_secs_trunc(), Some(TimestampSec::new(1_797_009_460)));
  assert_eq!(TimestampNs::new(-1).as_secs_trunc(), None);
  assert_eq!(
    TimestampSec::new(1_797_009_460).to_millis(),
    Some(TimestampMs::new(1_797_009_460_000))
  );
}

#[test]
fn order_appendix_bit_packing_round_trips_and_validation() {
  // Default v1 cross-margin GTC appendix = 1.
  let default_v1 = OrderAppendix::default();
  assert_eq!(default_v1.raw(), 1);
  assert_eq!(default_v1.version(), 1);
  assert!(!default_v1.is_isolated());
  assert_eq!(default_v1.order_type(), OrderType::Default);
  assert!(!default_v1.is_reduce_only());
  assert_eq!(default_v1.trigger_kind(), TriggerKind::None);
  assert_eq!(default_v1.reserved_bits(), 0);
  assert_eq!(default_v1.builder_id(), BuilderId::NONE);
  assert_eq!(default_v1.builder_fee_rate(), BuilderFeeDeciBps::ZERO);
  assert_eq!(default_v1.value(), 0);
  assert!(default_v1.validate().is_ok());

  // Live wire value 1537 = (3 << 9) | 1 -> version 1, PostOnly.
  let post_only = OrderAppendix::from_raw(1537);
  assert_eq!(post_only.version(), 1);
  assert_eq!(post_only.order_type(), OrderType::PostOnly);
  assert!(!post_only.is_isolated());
  assert!(!post_only.is_reduce_only());
  assert_eq!(
    OrderAppendix::builder()
      .order_type(OrderType::PostOnly)
      .try_build()
      .unwrap(),
    post_only
  );

  // Isolated margin + reduce_only + FOK + Builder Fee (builder_id = 42, 5 bps = 50 * 0.1 bps).
  let fee = BuilderFeeDeciBps::try_new(50).unwrap();
  assert_eq!(fee.to_x18(), I128X18::from_raw(500_000_000_000_000));
  assert_eq!(fee.to_decimal().to_string(), "0.00050");
  assert!(BuilderFeeDeciBps::try_new(1024).is_err());

  let isolated = OrderAppendix::builder()
    .order_type(OrderType::FillOrKill)
    .reduce_only(true)
    .isolated_margin_x6(25_000_000)
    .builder(BuilderId::new(42), fee)
    .try_build()
    .unwrap();

  let expected_raw: u128 = 1_u128
    | (1_u128 << 8)
    | (2_u128 << 9)
    | (1_u128 << 11)
    | (50_u128 << 38)
    | (42_u128 << 48)
    | (25_000_000_u128 << 64);
  assert_eq!(isolated.raw(), expected_raw);
  assert!(isolated.is_isolated());
  assert_eq!(isolated.order_type(), OrderType::FillOrKill);
  assert!(isolated.is_reduce_only());
  assert_eq!(isolated.trigger_kind(), TriggerKind::None);
  assert_eq!(isolated.builder_id(), BuilderId::new(42));
  assert_eq!(isolated.builder_fee_rate(), fee);
  assert_eq!(
    isolated.builder_fee_rate_x18(),
    I128X18::from_raw(500_000_000_000_000)
  );
  assert_eq!(isolated.isolated_margin_x6(), Some(25_000_000));
  assert_eq!(isolated.twap_params(), None);

  // TWAP & Randomized TWAP bit packing: [64..96] = slippage_x6, [96..128] = twap_times.
  let twap_params = TwapAppendixParams::new(12, 5_000);
  let twap = OrderAppendix::builder()
    .twap(true, twap_params)
    .builder(BuilderId::new(65_535), BuilderFeeDeciBps::MAX)
    .try_build()
    .unwrap();
  assert_eq!(twap.trigger_kind(), TriggerKind::RandomizedTwap);
  assert_eq!(twap.order_type(), OrderType::ImmediateOrCancel);
  assert!(!twap.is_isolated());
  assert_eq!(twap.isolated_margin_x6(), None);
  assert_eq!(twap.twap_params(), Some(twap_params));
  assert_eq!((twap.raw() >> 64) as u32, 5_000);
  assert_eq!((twap.raw() >> 96) as u32, 12);
  assert_eq!(twap.builder_id(), BuilderId::new(65_535));
  assert_eq!(twap.builder_fee_rate(), BuilderFeeDeciBps::MAX);

  // Protocol validation errors.
  assert_eq!(
    OrderAppendix::builder()
      .builder(BuilderId::NONE, fee)
      .try_build(),
    Err(InvalidOrderAppendixError::FeeWithoutBuilder(50))
  );
  assert_eq!(
    OrderAppendix::builder()
      .isolated_margin_x6(1_000_000)
      .twap(false, twap_params)
      .try_build(),
    Err(InvalidOrderAppendixError::IsolatedTwapConflict)
  );
  assert_eq!(
    OrderAppendix::builder()
      .trigger_kind(TriggerKind::Twap)
      .order_type(OrderType::PostOnly)
      .try_build(),
    Err(InvalidOrderAppendixError::TwapRequiresIoc(
      OrderType::PostOnly
    ))
  );
  assert_eq!(
    OrderAppendix::from_raw(1 | (1_u128 << 14)).validate(),
    Err(InvalidOrderAppendixError::NonZeroReserved(1))
  );
  assert_eq!(
    OrderAppendix::from_raw(2).validate(),
    Err(InvalidOrderAppendixError::UnsupportedVersion(2))
  );
}

#[test]
fn closed_enums_error_codes_and_packvec_layout() {
  assert_eq!(ProductType::from_str("spot").unwrap(), ProductType::Spot);
  assert_eq!(ProductType::from_str("perp").unwrap(), ProductType::Perp);
  assert!(ProductType::from_str("future").is_err());

  for (bits, variant, wire) in [
    (0, OrderType::Default, "default"),
    (1, OrderType::ImmediateOrCancel, "ioc"),
    (2, OrderType::FillOrKill, "fok"),
    (3, OrderType::PostOnly, "post_only"),
  ] {
    assert_eq!(OrderType::from_appendix_bits(bits), Some(variant));
    assert_eq!(variant.appendix_bits(), bits);
    assert_eq!(OrderType::from_str(wire).unwrap(), variant);
    assert_eq!(
      OrderType::try_from(Utf8Bytes::from_static(wire)).unwrap(),
      variant
    );
  }
  assert_eq!(OrderType::from_appendix_bits(4), None);

  for (bits, variant, wire) in [
    (0, TriggerKind::None, "none"),
    (1, TriggerKind::Price, "price"),
    (2, TriggerKind::Twap, "twap"),
    (3, TriggerKind::RandomizedTwap, "randomized_twap"),
  ] {
    assert_eq!(TriggerKind::from_appendix_bits(bits), Some(variant));
    assert_eq!(variant.appendix_bits(), bits);
    assert_eq!(TriggerKind::from_str(wire).unwrap(), variant);
  }

  assert_eq!(
    ResponseStatus::from_str("success").unwrap(),
    ResponseStatus::Success
  );
  assert_eq!(
    ResponseStatus::from_str("failure").unwrap(),
    ResponseStatus::Failure
  );
  assert_eq!(OrderSide::Buy.opposite(), OrderSide::Sell);
  assert_eq!(PositionDirection::Long.opposite(), PositionDirection::Short);
  assert_eq!(HealthKind::Initial.index(), 0);
  assert_eq!(HealthKind::Maintenance.index(), 1);
  assert_eq!(HealthKind::Unweighted.index(), 2);
  assert_eq!(
    WsMethod::from_str("authenticate").unwrap(),
    WsMethod::Authenticate
  );
  assert_eq!(
    CandlestickGranularity::from_secs(3600),
    Some(CandlestickGranularity::OneHour)
  );
  assert_eq!(
    CandlestickGranularity::OneHour.as_duration(),
    Duration::from_secs(3600)
  );
  assert_eq!(CandlestickGranularity::from_secs(123), None);

  assert!(ErrorCode::RATE_LIMITED.is_rate_limit());
  assert!(ErrorCode::RATE_LIMIT_EXCEEDED.is_rate_limit());
  assert!(ErrorCode::INVALID_SIGNATURE.is_auth_error());
  assert!(ErrorCode::INVALID_BUILDER.is_builder_error());
  assert_eq!(ErrorCode::INVALID_BUILDER.get(), 2118);

  assert_eq!(size_of::<ThinVec<u64>>(), size_of::<usize>());
  assert_eq!(size_of::<Option<ThinVec<u64>>>(), size_of::<usize>());
  assert_eq!(Utf8Bytes::from_static("BTC-PERP").as_str(), "BTC-PERP");
  assert_eq!(Utf8Bytes::copy_from_str("USDT0").as_str(), "USDT0");
}

#[cfg(feature = "serde")]
mod serde_core_tests {
  use super::*;
  use crate::Empty;

  #[test]
  fn stringified_core_wire_types_round_trip_and_reject_numbers() {
    let dec: Decimal = serde_json::from_str(r#""46851.2500""#).unwrap();
    assert_eq!(serde_json::to_string(&dec).unwrap(), r#""46851.2500""#);
    assert!(serde_json::from_str::<Decimal>("46851.25").is_err());

    let x18: I128X18 = serde_json::from_str(r#""-11000283661236613539298247""#).unwrap();
    assert_eq!(
      serde_json::to_string(&x18).unwrap(),
      r#""-11000283661236613539298247""#
    );
    assert!(serde_json::from_str::<I128X18>("1000").is_err());

    let ux18: U128X18 = serde_json::from_str(r#""46851000000000000000000""#).unwrap();
    assert_eq!(
      serde_json::to_string(&ux18).unwrap(),
      r#""46851000000000000000000""#
    );

    let chain: ChainId = serde_json::from_str(r#""57073""#).unwrap();
    assert_eq!(chain, ChainId::INK_MAINNET);
    assert_eq!(serde_json::to_string(&chain).unwrap(), r#""57073""#);
    assert!(serde_json::from_str::<ChainId>("57073").is_err());

    let ts_ns: TimestampNs = serde_json::from_str(r#""1797009460121593487""#).unwrap();
    assert_eq!(
      serde_json::to_string(&ts_ns).unwrap(),
      r#""1797009460121593487""#
    );
    assert!(serde_json::from_str::<TimestampNs>("1797009460121593487").is_err());

    let app: OrderAppendix = serde_json::from_str(r#""1537""#).unwrap();
    assert_eq!(app.order_type(), OrderType::PostOnly);
    assert_eq!(serde_json::to_string(&app).unwrap(), r#""1537""#);

    let nonce: OrderNonce = serde_json::from_str(r#""1757062078359666688""#).unwrap();
    assert_eq!(
      serde_json::to_string(&nonce).unwrap(),
      r#""1757062078359666688""#
    );

    // serde_json::from_value verification.
    let val = serde_json::json!("57073");
    assert_eq!(
      serde_json::from_value::<ChainId>(val).unwrap(),
      ChainId::INK_MAINNET
    );
  }

  #[test]
  fn empty_accepts_null_and_empty_object_and_enforces_strict_serde() {
    assert_eq!(serde_json::from_str::<Empty>("null").unwrap(), Empty);
    assert_eq!(serde_json::from_str::<Empty>("{}").unwrap(), Empty);
    assert_eq!(serde_json::to_string(&Empty).unwrap(), "{}");

    let extra = serde_json::from_str::<Empty>(r#"{"unexpected":1}"#);
    #[cfg(feature = "strict-serde")]
    assert!(extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(extra.unwrap(), Empty);
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use super::*;
  use crate::{
    OrderUpdateReason, SequencerStatus, SignatureHex, Symbol, TradingStatus, TriggerOrderStatus,
    TxType, WsStreamType,
  };

  #[test]
  fn string_ids_open_enums_and_signature_validation() {
    let sym = Symbol::from_static("BTC-PERP");
    assert_eq!(sym.as_str(), "BTC-PERP");
    assert_eq!(sym, "BTC-PERP");
    let sym2 = Symbol::from("WETH");
    assert_eq!(sym2.as_str(), "WETH");

    let sig_65 = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";
    let sig = SignatureHex::try_new(sig_65).unwrap();
    assert!(sig.is_valid());
    assert!(sig.is_standard_ecdsa());
    let owned_sig = std::string::String::from("0xabcd");
    assert!(
      SignatureHex::try_new(owned_sig.as_str())
        .unwrap()
        .is_valid()
    );
    assert!(SignatureHex::try_new(owned_sig).unwrap().is_valid());
    assert!(
      SignatureHex::try_new(Utf8Bytes::from_static("0xabcd"))
        .unwrap()
        .is_valid()
    );
    assert!(SignatureHex::try_from_str("0xabcd").unwrap().is_valid());
    assert!(
      !SignatureHex::try_from_str("0xabcd")
        .unwrap()
        .is_standard_ecdsa()
    );
    assert!(SignatureHex::try_new("0xabc").is_err());
    assert!(SignatureHex::try_new("0x").is_err());
    assert!(SignatureHex::try_new("abcd").is_err());

    assert!(TradingStatus::from("live").is_live());
    assert!(TradingStatus::from("reduce_only").is_reduce_only());
    assert_eq!(
      TradingStatus::from("auction").unwrap_other().as_str(),
      "auction"
    );
    assert!(SequencerStatus::from("active").is_active());
    assert!(TxType::from("add_order_signer").is_add_order_signer());
    assert!(OrderUpdateReason::from("filled").is_filled());
    assert!(TriggerOrderStatus::from("waiting_price").is_waiting_price());
    assert!(!WsStreamType::Fill.requires_auth());
    assert!(!WsStreamType::PositionChange.requires_auth());
    assert!(WsStreamType::OrderUpdate.requires_auth());
    assert!(!WsStreamType::BestBidOffer.requires_auth());

    #[cfg(target_has_atomic = "ptr")]
    {
      let vec = ThinVec::from_slice(&[1_u32, 2, 3]);
      let vec2 = vec.clone();
      assert!(ThinVec::ptr_eq(&vec, &vec2));
      assert_eq!(vec.as_slice(), &[1, 2, 3]);
    }
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_alloc_tests {
  use std::format;

  use super::*;
  use crate::{
    EnvelopeError, GatewayResponse, SequencerStatus, Symbol, TradingStatus,
    archive::{
      ArchiveQuery, CandlesticksResponse, FundingRateHistory, MarketSnapshot, MatchesResponse,
      NlpSnapshotsResponse,
    },
    gateway::{
      AllProducts, CancelAndPlaceExecute, Contracts, FeeRates, GatewayExecute, GatewayQuery,
      HealthGroups, IsolatedPositions, LinkedSigner, MarketPrice, NlpLockedBalances, NlpPoolInfo,
      Nonces, OrderBook, OrderSigners, SubaccountInfo, SymbolsData, V2Contract, V2OrderBook,
      V2Trade,
    },
    rewards::{RewardsResponse, RewardsSummary, XStockMetadata},
    trigger::{ListTriggerOrdersResponse, ListTwapExecutionsResponse, TriggerExecute},
    ws::{WsAck, WsEvent, WsMessage, WsStreamSpec, WsSubscriptionCommand, WsV2GatewayRequest},
  };

  #[test]
  fn gateway_queries_and_responses_round_trip() {
    let contracts_json = r#"{
      "status": "success",
      "request_type": "query_contracts",
      "data": {
        "chain_id": "57073",
        "endpoint_addr": "0x05ec92d78ed421f3d3ada77ffde167106565974e"
      }
    }"#;
    let resp: GatewayResponse<Contracts> = serde_json::from_str(contracts_json).unwrap();
    assert!(resp.is_success());
    assert_eq!(resp.request_type(), Some("query_contracts"));
    let data = resp.into_data().unwrap();
    assert_eq!(data.chain_id(), ChainId::INK_MAINNET);
    assert_eq!(data.endpoint_addr(), EvmAddress::MAINNET_ENDPOINT);

    let failure_json = r#"{
      "status": "failure",
      "request_type": "execute_place_order",
      "error": "invalid builder id",
      "error_code": 2118
    }"#;
    let fail_resp: GatewayResponse<Contracts> = serde_json::from_str(failure_json).unwrap();
    assert!(fail_resp.is_failure());
    let err = fail_resp.into_data().unwrap_err();
    assert!(err.is_api());
    let api_err = err.unwrap_api();
    assert_eq!(api_err.code(), Some(ErrorCode::INVALID_BUILDER));
    assert_eq!(api_err.message(), "invalid builder id");
    assert_eq!(api_err.request_type(), Some("execute_place_order"));

    let missing_data: GatewayResponse<Contracts> =
      serde_json::from_str(r#"{"status":"success"}"#).unwrap();
    assert_eq!(missing_data.into_data(), Err(EnvelopeError::MissingData));

    let status_resp: GatewayResponse<SequencerStatus> =
      serde_json::from_str(r#"{"status":"success","data":"active"}"#).unwrap();
    assert_eq!(status_resp.into_data().unwrap(), SequencerStatus::Active);

    let nonces: Nonces =
      serde_json::from_str(r#"{"tx_nonce":"42","order_nonce":"1757062078359666688"}"#).unwrap();
    assert_eq!(nonces.tx_nonce(), 42);
    assert_eq!(nonces.order_nonce().get(), 1_757_062_078_359_666_688);

    let symbols_json = r#"{
      "symbols": {
        "USDJPY-PERP": {
          "type": "perp",
          "product_id": 40,
          "symbol": "USDJPY-PERP",
          "price_increment_x18": "1000000000000000",
          "size_increment": "100000000000000000",
          "min_size": "1000000000000000000",
          "maker_fee_rate_x18": "0",
          "taker_fee_rate_x18": "350000000000000",
          "long_weight_initial_x18": "950000000000000000",
          "long_weight_maintenance_x18": "975000000000000000",
          "max_open_interest_x18": "1000000000000000000000000",
          "trading_status": "reduce_only",
          "isolated_only": true
        }
      }
    }"#;
    let symbols: SymbolsData = serde_json::from_str(symbols_json).unwrap();
    let fx = symbols
      .symbols()
      .get(&Symbol::from_static("USDJPY-PERP"))
      .unwrap();
    assert_eq!(fx.product_type(), ProductType::Perp);
    assert_eq!(fx.product_id(), ProductId::new(40));
    assert_eq!(fx.trading_status(), &TradingStatus::ReduceOnly);
    assert!(fx.isolated_only());

    let book_json = r#"{
      "bids": [["46851000000000000000000", "2500000000000000000"]],
      "asks": [["46852000000000000000000", "1250000000000000000"]],
      "product_id": 2,
      "timestamp": "1797009460121593487"
    }"#;
    let book: OrderBook = serde_json::from_str(book_json).unwrap();
    assert_eq!(book.bids().len(), 1);
    assert_eq!(book.asks().len(), 1);
    assert_eq!(book.timestamp().as_nanos(), 1_797_009_460_121_593_487);

    let bbo: MarketPrice = serde_json::from_str(
      r#"{"product_id":2,"bid_x18":"46851000000000000000000","ask_x18":"46852000000000000000000"}"#,
    )
    .unwrap();
    assert_eq!(bbo.product_id(), ProductId::new(2));

    // Internally tagged GatewayQuery unit variants enforce strict-serde via empty struct variants.
    let q_status: GatewayQuery = serde_json::from_str(r#"{"type":"status"}"#).unwrap();
    assert!(q_status.is_status());
    assert_eq!(
      serde_json::to_string(&q_status).unwrap(),
      r#"{"type":"status"}"#
    );

    let q_status_val: GatewayQuery =
      serde_json::from_value(serde_json::json!({"type": "all_products"})).unwrap();
    assert!(q_status_val.is_all_products());

    let q_extra = serde_json::from_str::<GatewayQuery>(r#"{"type":"status","extra":123}"#);
    #[cfg(feature = "strict-serde")]
    assert!(q_extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(q_extra.unwrap().is_status());

    // Open enum strict-serde check.
    let unknown_status = serde_json::from_str::<TradingStatus>(r#""future_status""#);
    #[cfg(feature = "strict-serde")]
    assert!(unknown_status.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(unknown_status.unwrap().as_str(), "future_status");
  }

  #[test]
  fn subaccount_info_all_products_nlp_and_isolated_positions() {
    let subaccount_json = r#"{
      "subaccount": "0x0000000000000000000000000000000000000000000000000000000000000002",
      "exists": true,
      "healths": [
        {"assets": "100000000000000000000000", "liabilities": "11000283661236613539298247", "health": "-10900283661236613539298247"},
        {"assets": "100000000000000000000000", "liabilities": "50000000000000000000000", "health": "50000000000000000000000"},
        {"assets": "100000000000000000000000", "liabilities": "0", "health": "100000000000000000000000"}
      ],
      "health_contributions": [["100000000000000000000", "100000000000000000000", "100000000000000000000"]],
      "spot_count": 1,
      "perp_count": 1,
      "spot_balances": [
        {"product_id": 0, "balance": {"amount": "100000000000000000000000"}}
      ],
      "perp_balances": [
        {"product_id": 2, "balance": {"amount": "1000000000000000000", "v_quote_balance": "-46851000000000000000000", "last_cumulative_funding_x18": "0"}}
      ],
      "spot_products": [
        {
          "product_id": 0,
          "oracle_price_x18": "1000000000000000000",
          "risk": {
            "long_weight_initial_x18": "1000000000000000000",
            "short_weight_initial_x18": "1000000000000000000",
            "long_weight_maintenance_x18": "1000000000000000000",
            "short_weight_maintenance_x18": "1000000000000000000"
          },
          "config": {
            "token": "0x05ec92d78ed421f3d3ada77ffde167106565974e",
            "interest_inflection_util_x18": "800000000000000000",
            "interest_floor_x18": "10000000000000000",
            "interest_small_cap_x18": "40000000000000000",
            "interest_large_cap_x18": "1000000000000000000"
          },
          "state": {
            "cumulative_deposits_multiplier_x18": "1000000000000000000",
            "cumulative_borrows_multiplier_x18": "1000000000000000000",
            "total_deposits_normalized": "5000000000000000000000000",
            "total_borrows_normalized": "100000000000000000000000"
          },
          "book_info": {
            "size_increment": "1000000000000000",
            "price_increment_x18": "1000000000000000",
            "min_size": "10000000000000000",
            "collected_fees": "0"
          }
        }
      ],
      "perp_products": [
        {
          "product_id": 2,
          "oracle_price_x18": "46851000000000000000000",
          "risk": {
            "long_weight_initial_x18": "950000000000000000",
            "short_weight_initial_x18": "1050000000000000000",
            "long_weight_maintenance_x18": "975000000000000000",
            "short_weight_maintenance_x18": "1025000000000000000"
          },
          "state": {
            "cumulative_funding_long_x18": "120000000000000000",
            "cumulative_funding_short_x18": "-120000000000000000",
            "available_settle": "500000000000000000000",
            "open_interest": "2500000000000000000000"
          },
          "book_info": {
            "size_increment": "1000000000000000",
            "price_increment_x18": "1000000000000000000",
            "min_size": "1000000000000000",
            "collected_fees": "10000000000000000000"
          }
        }
      ]
    }"#;
    let info: SubaccountInfo = serde_json::from_str(subaccount_json).unwrap();
    assert!(info.exists());
    assert_eq!(info.health(HealthKind::Initial), info.initial_health());
    assert_eq!(
      info.initial_health().liabilities().raw(),
      11_000_283_661_236_613_539_298_247
    );
    assert_eq!(info.spot_balances().len(), 1);
    assert_eq!(info.perp_balances().len(), 1);

    let nlp_json = format!(
      r#"{{"nlp_pools":[{{"pool_id":0,"subaccount":"0x0000000000000000000000000000000000000000000000000000000000000002","owner":"0x05ec92d78ed421f3d3ada77ffde167106565974e","balance_weight_x18":"1000000000000000000","subaccount_info":{subaccount_json}}}]}}"#
    );
    let nlp: NlpPoolInfo = serde_json::from_str(&nlp_json).unwrap();
    assert_eq!(nlp.nlp_pools().len(), 1);
    assert_eq!(nlp.nlp_pools()[0].pool_id(), 0);
    assert!(nlp.nlp_pools()[0].subaccount_info().exists());

    let all_products: AllProducts =
      serde_json::from_str(r#"{"spot_products":[],"perp_products":[]}"#).unwrap();
    assert!(all_products.spot_products().is_empty());

    let iso: IsolatedPositions = serde_json::from_str(r#"{"isolated_positions":[]}"#).unwrap();
    assert!(iso.isolated_positions().is_empty());

    let locked: NlpLockedBalances = serde_json::from_str(
      r#"{"balance_locked":{"product_id":11,"balance":{"amount":"50000000000000000000"}},"balance_unlocked":{"product_id":11,"balance":{"amount":"10000000000000000000"}},"locked_balances":[{"balance":{"product_id":11,"balance":{"amount":"50000000000000000000"}},"unlocked_at":"1797100000"}]}"#,
    )
    .unwrap();
    assert_eq!(locked.locked_balances().len(), 1);

    let fees: FeeRates = serde_json::from_str(
      r#"{"taker_fee_rates_x18":["350000000000000"],"maker_fee_rates_x18":["0"],"liquidation_sequencer_fee":"1000000000000000000","health_check_sequencer_fee":"100000000000000000","taker_sequencer_fee":"10000000000000000","withdraw_sequencer_fees":["1000000000000000000"],"fee_tier":2}"#,
    )
    .unwrap();
    assert_eq!(fees.fee_tier(), Some(2));

    let groups: HealthGroups = serde_json::from_str(r#"{"health_groups":[[1,2],[3,4]]}"#).unwrap();
    assert_eq!(groups.health_groups().len(), 2);
    assert_eq!(
      groups.health_groups()[0].spot_product_id(),
      ProductId::new(1)
    );
    assert_eq!(
      groups.health_groups()[0].perp_product_id(),
      ProductId::new(2)
    );

    let linked: LinkedSigner =
      serde_json::from_str(r#"{"linked_signer":"0x05ec92d78ed421f3d3ada77ffde167106565974e"}"#)
        .unwrap();
    assert_eq!(linked.linked_signer(), EvmAddress::MAINNET_ENDPOINT);

    let signers: OrderSigners =
      serde_json::from_str(r#"{"order_signers":["0x698d87105274292b5673367dec81874ce3633ac2"]}"#)
        .unwrap();
    assert_eq!(signers.order_signers().len(), 1);
  }

  #[test]
  fn gateway_executes_v2_archive_trigger_and_rewards() {
    let cancel_and_place_json = r#"{
      "cancel_and_place": {
        "cancel_tx": {
          "sender": "0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000",
          "productIds": [2],
          "digests": ["0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"],
          "nonce": "1"
        },
        "cancel_signature": "0x1234",
        "place_order": {
          "product_id": 2,
          "order": {
            "sender": "0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000",
            "priceX18": "46851000000000000000000",
            "amount": "1000000000000000000",
            "expiration": "4294967295",
            "appendix": "1537",
            "nonce": "1757062078359666688"
          },
          "signature": "0x5678"
        }
      }
    }"#;
    let exec: GatewayExecute = serde_json::from_str(cancel_and_place_json).unwrap();
    let cap: CancelAndPlaceExecute = *exec.unwrap_cancel_and_place();
    assert_eq!(
      cap.place_order().order().appendix().order_type(),
      OrderType::PostOnly
    );
    assert_eq!(
      cap.cancel_tx().product_ids(),
      [ProductId::new(2)].as_slice()
    );

    let v2_book: V2OrderBook = serde_json::from_str(
      r#"{"ticker_id":"BTC-PERP_USDT0","bids":[["46851.0","2.5"]],"asks":[["46852.0","1.25"]],"timestamp":1797009460121}"#,
    )
    .unwrap();
    assert_eq!(v2_book.bids().len(), 1);
    assert_eq!(v2_book.timestamp().as_millis(), 1_797_009_460_121);

    let v2_trade: V2Trade = serde_json::from_str(
      r#"{"product_id":2,"ticker_id":"BTC-PERP_USDT0","trade_id":999,"price":46851.5,"base_filled":0.5,"quote_filled":23425.75,"timestamp":1797009460,"trade_type":"buy"}"#,
    )
    .unwrap();
    assert_eq!(v2_trade.trade_type(), OrderSide::Buy);
    assert_eq!(v2_trade.timestamp(), TimestampSec::new(1_797_009_460));

    let v2_contract: V2Contract = serde_json::from_str(
      r#"{"ticker_id":"BTC-PERP_USDT0","base_currency":"BTC","quote_currency":"USDT0","product_id":2,"last_price":46851.0,"base_volume":1000.0,"quote_volume":46851000.0,"product_type":"perpetual","contract_price":46851.0,"contract_price_currency":"USDT0","open_interest":500.0,"open_interest_usd":23425500.0,"index_price":46850.5,"mark_price":46851.2,"funding_rate":0.0001,"next_funding_rate_timestamp":1797012000,"price_change_percent_24h":2.35,"funding_interval_minutes":60.0}"#,
    )
    .unwrap();
    assert_eq!(v2_contract.product_type(), ProductType::Perp);

    let candles: CandlesticksResponse = serde_json::from_str(
      r#"{"candlesticks":[{"product_id":2,"granularity":60,"submission_idx":"101","timestamp":"1797009420","open_x18":"46850000000000000000000","high_x18":"46860000000000000000000","low_x18":"46840000000000000000000","close_x18":"46851000000000000000000","volume":"12000000000000000000"}]}"#,
    )
    .unwrap();
    assert_eq!(candles.candlesticks().len(), 1);
    assert_eq!(
      candles.candlesticks()[0].granularity(),
      CandlestickGranularity::OneMinute
    );

    let funding_hist: FundingRateHistory = serde_json::from_str(
      r#"{"2":{"product_id":2,"funding_rate_x18":"100000000000000","update_time":"1797009460"}}"#,
    )
    .unwrap();
    assert!(
      funding_hist
        .funding_rates()
        .contains_key(&ProductId::new(2))
    );

    let market_snap: MarketSnapshot = serde_json::from_str(
      r#"{"timestamp":1797009460,"cumulative_users":"12000","daily_active_users":450,"tvl":"50000000000000000000000000","cumulative_volumes":{"2":"1000000000000000000000000"}}"#,
    )
    .unwrap();
    assert_eq!(market_snap.cumulative_users(), 12_000);
    assert_eq!(market_snap.daily_active_users(), 450);

    let nlp_snaps: NlpSnapshotsResponse = serde_json::from_str(
      r#"{"snapshots":[{"submission_idx":"500","timestamp":"1797009460","cumulative_volume":"1000000000000000000000","cumulative_trades":"88","cumulative_mint_quote":"500000000000000000000","cumulative_burn_quote":"100000000000000000000","cumulative_pnl":"25000000000000000000","tvl":"425000000000000000000","oracle_price_x18":"1050000000000000000","depositors":14}]}"#,
    )
    .unwrap();
    assert_eq!(nlp_snaps.snapshots()[0].depositors(), 14);

    let matches: MatchesResponse = serde_json::from_str(r#"{"matches":[],"txs":[]}"#).unwrap();
    assert!(matches.matches().is_empty());

    let archive_q: ArchiveQuery = serde_json::from_str(r#"{"quote_price":{}}"#).unwrap();
    assert!(archive_q.is_quote_price());

    let trigger_exec: TriggerExecute = serde_json::from_str(
      r#"{
        "place_order": {
          "product_id": 2,
          "order": {
            "sender": "0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000",
            "priceX18": "45000000000000000000000",
            "amount": "-1000000000000000000",
            "expiration": "4294967295",
            "appendix": "4097",
            "nonce": "1757062078359666688"
          },
          "trigger": {"price_trigger": {"price_requirement": {"last_price_below": "45500000000000000000000"}}},
          "signature": "0xabcd"
        }
      }"#,
    )
    .unwrap();
    assert!(trigger_exec.is_place_order());

    let trigger_list: ListTriggerOrdersResponse = serde_json::from_str(r#"{"orders":[]}"#).unwrap();
    assert!(trigger_list.orders().is_empty());

    let twap_list: ListTwapExecutionsResponse =
      serde_json::from_str(r#"{"executions":[]}"#).unwrap();
    assert!(twap_list.executions().is_empty());

    let rewards: RewardsResponse<RewardsSummary> = serde_json::from_str(
      r#"{"data":{"points_per_epoch":[],"all_time_points":{"points":"1000000000000000000","rank":7,"tier":2}}}"#,
    )
    .unwrap();
    assert_eq!(rewards.data().unwrap().all_time_points().rank(), 7);

    let xstock: XStockMetadata = serde_json::from_str(
      r#"{"marketId":"115","marketType":null,"network":"prod","tokens":[{"address":"0x4c1ae29c159838fc1b224636e28e086eb69101f7","symbol":"wQQQx","decimals":18,"isXstock":true}],"createdAt":"2026-06-19T15:06:46Z"}"#,
    )
    .unwrap();
    assert_eq!(xstock.market_id(), "115");
    assert_eq!(xstock.network(), "prod");
  }

  #[test]
  fn websocket_commands_events_out_of_order_keys_and_from_value() {
    // Subscribe command with out-of-order keys (stream and id BEFORE method, and type LAST inside stream).
    let sub_ooo = r#"{
      "stream": {"product_id": 2, "type": "best_bid_offer"},
      "id": 7,
      "method": "subscribe"
    }"#;
    let cmd: WsSubscriptionCommand = serde_json::from_str(sub_ooo).unwrap();
    assert_eq!(cmd.method(), WsMethod::Subscribe);
    assert_eq!(cmd.id(), 7);
    let sub_req = cmd.unwrap_subscribe();
    assert_eq!(
      sub_req.stream().unwrap_best_bid_offer().product_id(),
      ProductId::new(2)
    );

    // Authenticate command with tx & signature BEFORE method.
    let auth_ooo = r#"{
      "tx": {
        "sender": "0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000",
        "expiration": "1797009500000"
      },
      "signature": "0xabcdef",
      "id": 9,
      "method": "authenticate"
    }"#;
    let auth_cmd: WsSubscriptionCommand = serde_json::from_str(auth_ooo).unwrap();
    assert!(auth_cmd.is_authenticate());
    assert_eq!(auth_cmd.id(), 9);

    // Strict-serde rejects cross-method fields (e.g., `tx` inside `subscribe`).
    let bad_cmd = serde_json::from_str::<WsSubscriptionCommand>(
      r#"{"method":"subscribe","stream":{"type":"best_bid_offer","product_id":2},"tx":{"sender":"0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000","expiration":"1"},"id":1}"#,
    );
    #[cfg(feature = "strict-serde")]
    assert!(bad_cmd.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(bad_cmd.is_ok());

    // Live-verified null ACK {"result": null, "id": 1}.
    let ack: WsAck = serde_json::from_str(r#"{"result":null,"id":1}"#).unwrap();
    assert!(ack.is_ok());
    assert_eq!(ack.id(), Some(1));
    assert_eq!(
      serde_json::to_string(&ack).unwrap(),
      r#"{"result":null,"id":1}"#
    );

    let msg_ack: WsMessage = serde_json::from_str(r#"{"result":null,"id":1}"#).unwrap();
    assert!(msg_ack.is_ack());

    // Live-verified best_bid_offer with "type" LAST (out-of-order!) + serde_json::from_value.
    let bbo_ooo = r#"{
      "bid_price": "46851000000000000000000",
      "bid_qty": "2000000000000000000",
      "ask_price": "46852000000000000000000",
      "ask_qty": "1500000000000000000",
      "product_id": 2,
      "timestamp": "1797009460121593487",
      "type": "best_bid_offer"
    }"#;
    let ev: WsEvent = serde_json::from_str(bbo_ooo).unwrap();
    assert!(ev.is_best_bid_offer());
    let bbo_val: serde_json::Value = serde_json::from_str(bbo_ooo).unwrap();
    let msg_from_val: WsMessage = serde_json::from_value(bbo_val).unwrap();
    assert_eq!(*msg_from_val.unwrap_event(), ev);

    // Book depth delta with out-of-order "type" at end.
    let depth_ooo = r#"{
      "min_timestamp": "1797009460100000000",
      "max_timestamp": "1797009460150000000",
      "last_max_timestamp": "1797009460050000000",
      "product_id": 2,
      "bids": [["46851000000000000000000", "3000000000000000000"]],
      "asks": [],
      "type": "book_depth"
    }"#;
    let depth: WsEvent = serde_json::from_str(depth_ooo).unwrap();
    assert_eq!(depth.unwrap_book_depth().bids().len(), 1);

    // Private order_update with out-of-order "type" at end.
    let order_upd_ooo = r#"{
      "timestamp": "1797009460121593487",
      "product_id": 2,
      "digest": "0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
      "amount": "500000000000000000",
      "reason": "filled",
      "type": "order_update"
    }"#;
    let upd: WsEvent = serde_json::from_str(order_upd_ooo).unwrap();
    assert!(upd.unwrap_order_update().reason().is_filled());

    // Private position_change with out-of-order "type" at end + strict-serde unknown field check.
    let pos_ooo = r#"{
      "timestamp": "1797009460121593487",
      "product_id": 2,
      "subaccount": "0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000",
      "isolated": false,
      "reason": "fill",
      "type": "position_change"
    }"#;
    let pos: WsEvent = serde_json::from_str(pos_ooo).unwrap();
    assert_eq!(pos.unwrap_position_change().reason(), "fill");

    let pos_extra = serde_json::from_str::<WsEvent>(
      r#"{"timestamp":"1","product_id":2,"subaccount":"0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000","isolated":false,"reason":"fill","unexpected":1,"type":"position_change"}"#,
    );
    #[cfg(feature = "strict-serde")]
    assert!(pos_extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(pos_extra.is_ok());

    // WsStreamSpec via serde_json::from_value with type last.
    let spec: WsStreamSpec = serde_json::from_value(serde_json::json!({
      "granularity": 300,
      "product_id": 2,
      "type": "latest_candlestick"
    }))
    .unwrap();
    assert_eq!(
      spec.unwrap_latest_candlestick().granularity(),
      CandlestickGranularity::FiveMinutes
    );

    // Gateway WS v2 untagged query request.
    let v2_gw: WsV2GatewayRequest = serde_json::from_str(r#"{"type":"contracts"}"#).unwrap();
    assert!(v2_gw.is_query());
    assert_eq!(v2_gw.correlation_id(), None);
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_utils_internal_tests {
  use core::fmt;
  use std::{
    collections::BTreeMap,
    string::{String, ToString},
    vec,
    vec::Vec,
  };

  use serde::{
    Deserialize, Deserializer, Serialize,
    de::{Error as DeError, IgnoredAny, IntoDeserializer, Unexpected, Visitor},
  };

  use crate::{
    Decimal, ThinVec, TimestampMs, TimestampSec,
    utils::serde::{
      BufferedValue, decimal_pair_vec, decimal_str_or_num, opt_decimal_str_or_num, opt_u64_as_str,
      ts_ms_as_int, ts_sec_as_int, u64_as_str, u64_num_or_str, u64_str_or_num,
    },
  };

  #[derive(Debug, PartialEq, Eq)]
  struct RawBytes(Vec<u8>);

  impl<'de> Deserialize<'de> for RawBytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct BytesVisitor;

      impl Visitor<'_> for BytesVisitor {
        type Value = RawBytes;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
          f.write_str("byte buffer")
        }

        fn visit_bytes<E: DeError>(self, v: &[u8]) -> Result<Self::Value, E> {
          Ok(RawBytes(v.to_vec()))
        }

        fn visit_byte_buf<E: DeError>(self, v: Vec<u8>) -> Result<Self::Value, E> {
          Ok(RawBytes(v))
        }
      }

      deserializer.deserialize_byte_buf(BytesVisitor)
    }
  }

  #[derive(Debug, PartialEq, Eq, Deserialize)]
  struct NewtypeU64(u64);

  #[derive(Debug, PartialEq, Eq, Deserialize)]
  enum SampleEnum {
    Unit,
    Newtype(u64),
  }

  enum FeedKind {
    Bool,
    I64,
    U64,
    I128,
    U128,
    F64,
    Char,
    Str,
    String,
    Bytes,
    ByteBuf,
    None,
    Some,
    Unit,
    Newtype,
    InvalidType,
  }

  struct FeedDeserializer(FeedKind);

  impl<'de> Deserializer<'de> for FeedDeserializer {
    type Error = serde::de::value::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
      match self.0 {
        FeedKind::Bool => visitor.visit_bool(true),
        FeedKind::I64 => visitor.visit_i64(-7),
        FeedKind::U64 => visitor.visit_u64(9),
        FeedKind::I128 => visitor.visit_i128(-99),
        FeedKind::U128 => visitor.visit_u128(199),
        FeedKind::F64 => visitor.visit_f64(2.5),
        FeedKind::Char => visitor.visit_char('z'),
        FeedKind::Str => visitor.visit_str("borrowed"),
        FeedKind::String => visitor.visit_string(String::from("owned")),
        FeedKind::Bytes => visitor.visit_bytes(&[1, 2]),
        FeedKind::ByteBuf => visitor.visit_byte_buf(vec![3, 4]),
        FeedKind::None => visitor.visit_none(),
        FeedKind::Some => visitor.visit_some(FeedDeserializer(FeedKind::U64)),
        FeedKind::Unit => visitor.visit_unit(),
        FeedKind::Newtype => visitor.visit_newtype_struct(FeedDeserializer(FeedKind::U64)),
        FeedKind::InvalidType => Err(DeError::invalid_type(
          Unexpected::Other("invalid"),
          &visitor,
        )),
      }
    }

    serde::forward_to_deserialize_any! {
      bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
      bytes byte_buf option unit unit_struct newtype_struct seq tuple
      tuple_struct map struct enum identifier ignored_any
    }
  }

  #[test]
  fn buffered_value_and_deserializer_cover_all_variants() {
    type ValErr = serde::de::value::Error;

    assert!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::Bool))
        .unwrap()
        .deserialize_into::<bool, ValErr>()
        .unwrap()
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::I64))
        .unwrap()
        .deserialize_into::<i64, ValErr>()
        .unwrap(),
      -7
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::U64))
        .unwrap()
        .deserialize_into::<u64, ValErr>()
        .unwrap(),
      9
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::I128))
        .unwrap()
        .deserialize_into::<i128, ValErr>()
        .unwrap(),
      -99
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::U128))
        .unwrap()
        .deserialize_into::<u128, ValErr>()
        .unwrap(),
      199
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::F64))
        .unwrap()
        .deserialize_into::<f64, ValErr>()
        .unwrap()
        .to_bits(),
      2.5_f64.to_bits()
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::Char))
        .unwrap()
        .deserialize_into::<char, ValErr>()
        .unwrap(),
      'z'
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::Str))
        .unwrap()
        .deserialize_into::<String, ValErr>()
        .unwrap(),
      "borrowed"
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::String))
        .unwrap()
        .deserialize_into::<Option<String>, ValErr>()
        .unwrap(),
      Some(String::from("owned"))
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::Bytes))
        .unwrap()
        .deserialize_into::<RawBytes, ValErr>()
        .unwrap(),
      RawBytes(vec![1, 2])
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::ByteBuf))
        .unwrap()
        .deserialize_into::<RawBytes, ValErr>()
        .unwrap(),
      RawBytes(vec![3, 4])
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::None))
        .unwrap()
        .deserialize_into::<Option<u64>, ValErr>()
        .unwrap(),
      None
    );
    let () = BufferedValue::deserialize(FeedDeserializer(FeedKind::Unit))
      .unwrap()
      .deserialize_into::<(), ValErr>()
      .unwrap();
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::Some))
        .unwrap()
        .deserialize_into::<u64, ValErr>()
        .unwrap(),
      9
    );
    assert_eq!(
      BufferedValue::deserialize(FeedDeserializer(FeedKind::Newtype))
        .unwrap()
        .deserialize_into::<NewtypeU64, ValErr>()
        .unwrap(),
      NewtypeU64(9)
    );
    assert!(BufferedValue::deserialize(FeedDeserializer(FeedKind::InvalidType)).is_err());

    // Seq, Map, IntoDeserializer, enum (Str, Map, fallback error), and IgnoredAny.
    let seq_buf: BufferedValue = serde_json::from_str("[1,2,3]").unwrap();
    assert_eq!(
      Vec::<u64>::deserialize(IntoDeserializer::<ValErr>::into_deserializer(seq_buf)).unwrap(),
      vec![1, 2, 3]
    );
    let map_buf: BufferedValue = serde_json::from_str(r#"{"a":1,"b":2}"#).unwrap();
    let map: BTreeMap<String, u64> = map_buf.deserialize_into::<_, ValErr>().unwrap();
    assert_eq!(map.get("b"), Some(&2));

    assert_eq!(
      BufferedValue::Str(String::from("Unit"))
        .deserialize_into::<SampleEnum, ValErr>()
        .unwrap(),
      SampleEnum::Unit
    );
    assert_eq!(
      BufferedValue::Map(vec![(
        BufferedValue::Str(String::from("Newtype")),
        BufferedValue::U64(11),
      )])
      .deserialize_into::<SampleEnum, ValErr>()
      .unwrap(),
      SampleEnum::Newtype(11)
    );
    assert!(
      BufferedValue::U64(11)
        .deserialize_into::<SampleEnum, ValErr>()
        .is_err()
    );
    let _ignored: IgnoredAny = BufferedValue::Null.deserialize_into::<_, ValErr>().unwrap();
  }

  #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
  struct HelperWire {
    #[serde(with = "u64_as_str")]
    exact: u64,
    #[serde(default, with = "opt_u64_as_str")]
    opt: Option<u64>,
    #[serde(with = "u64_str_or_num")]
    str_or_num: u64,
    #[serde(with = "u64_num_or_str")]
    num_or_str: u64,
    #[serde(with = "ts_ms_as_int")]
    ts_ms: TimestampMs,
    #[serde(with = "ts_sec_as_int")]
    ts_sec: TimestampSec,
  }

  #[test]
  fn serde_numeric_and_timestamp_helpers_cover_all_branches() {
    type ValErr = serde::de::value::Error;

    let w = HelperWire {
      exact: 42,
      opt: Some(7),
      str_or_num: 9,
      num_or_str: 13,
      ts_ms: TimestampMs::new(1_700_000_000_123),
      ts_sec: TimestampSec::new(1_700_000_000),
    };
    let json = serde_json::to_string(&w).unwrap();
    assert_eq!(
      json,
      r#"{"exact":"42","opt":"7","str_or_num":"9","num_or_str":13,"ts_ms":1700000000123,"ts_sec":1700000000}"#
    );
    assert_eq!(serde_json::from_str::<HelperWire>(&json).unwrap(), w);

    // Serialize None for opt_u64_as_str and deserialize alternate representations.
    let w_none = HelperWire { opt: None, ..w };
    let json_none = serde_json::to_string(&w_none).unwrap();
    assert!(json_none.contains(r#""opt":null"#));
    assert_eq!(
      serde_json::from_str::<HelperWire>(&json_none).unwrap(),
      w_none
    );

    // String/integer cross-acceptance for u64_str_or_num, u64_num_or_str, ts_ms_as_int, ts_sec_as_int.
    let mixed = r#"{"exact":"0","opt":null,"str_or_num":9,"num_or_str":"13","ts_ms":"1700000000123","ts_sec":"1700000000"}"#;
    let parsed: HelperWire = serde_json::from_str(mixed).unwrap();
    assert_eq!(parsed.exact, 0);
    assert_eq!(parsed.opt, None);
    assert_eq!(parsed.str_or_num, 9);
    assert_eq!(parsed.num_or_str, 13);

    // opt_u64_as_str visitor branches: visit_none, visit_unit, visit_str (ok & err), expecting.
    assert_eq!(
      opt_u64_as_str::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::Null
      ))
      .unwrap(),
      None
    );
    assert_eq!(
      opt_u64_as_str::deserialize(FeedDeserializer(FeedKind::Unit)).unwrap(),
      None
    );
    assert_eq!(
      opt_u64_as_str::deserialize(FeedDeserializer(FeedKind::None)).unwrap(),
      None
    );
    assert_eq!(
      opt_u64_as_str::deserialize(serde::de::value::StrDeserializer::<ValErr>::new("55")).unwrap(),
      Some(55)
    );
    assert!(
      opt_u64_as_str::deserialize(serde::de::value::StrDeserializer::<ValErr>::new("bad")).is_err()
    );
    assert!(opt_u64_as_str::deserialize(FeedDeserializer(FeedKind::InvalidType)).is_err());

    // u64_str_or_num visitor branches: visit_u64, visit_i64 (pos & neg), visit_str (ok & err), expecting.
    assert_eq!(
      u64_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::I64(77)
      ))
      .unwrap(),
      77
    );
    assert!(
      u64_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::I64(-1)
      ))
      .is_err()
    );
    assert!(
      u64_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::Str(String::from("bad"))
      ))
      .is_err()
    );
    assert!(
      u64_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::Bool(true)
      ))
      .is_err()
    );
  }

  #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
  struct DecimalHelperWire {
    #[serde(with = "decimal_str_or_num")]
    val: Decimal,
    #[serde(default, with = "opt_decimal_str_or_num")]
    opt: Option<Decimal>,
    #[serde(with = "decimal_pair_vec")]
    pairs: ThinVec<[Decimal; 2]>,
  }

  #[test]
  fn serde_decimal_helpers_cover_str_num_scientific_and_errors() {
    type ValErr = serde::de::value::Error;

    let wire = DecimalHelperWire {
      val: Decimal::from_str_exact("12.5").unwrap(),
      opt: Some(Decimal::from_str_exact("0.0001").unwrap()),
      pairs: ThinVec::from_slice(&[[Decimal::from(100), Decimal::from_str_exact("0.5").unwrap()]]),
    };
    let json = serde_json::to_string(&wire).unwrap();
    assert_eq!(
      serde_json::from_str::<DecimalHelperWire>(&json).unwrap(),
      wire
    );

    let from_nums: DecimalHelperWire =
      serde_json::from_str(r#"{"val":12.5,"opt":1e-4,"pairs":[[100.0,"0.5"]]}"#).unwrap();
    assert_eq!(from_nums.val, wire.val);
    assert_eq!(from_nums.opt, wire.opt);
    assert_eq!(from_nums.pairs, wire.pairs);

    let with_null: DecimalHelperWire =
      serde_json::from_str(r#"{"val":"-5","opt":null,"pairs":[]}"#).unwrap();
    assert_eq!(with_null.val, Decimal::from(-5));
    assert_eq!(with_null.opt, None);
    assert!(
      serde_json::to_string(&with_null)
        .unwrap()
        .contains(r#""opt":null"#)
    );

    assert_eq!(
      decimal_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::I64(-9)
      ))
      .unwrap(),
      Decimal::from(-9)
    );
    assert_eq!(
      decimal_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::U64(9)
      ))
      .unwrap(),
      Decimal::from(9)
    );
    assert!(
      decimal_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::F64(f64::NAN)
      ))
      .is_err()
    );
    let loss = decimal_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
      BufferedValue::F64(1.25),
    ))
    .unwrap_err();
    assert!(
      loss
        .to_string()
        .contains("original precision is unavailable")
    );
    assert!(
      decimal_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::Str(String::from("nope"))
      ))
      .is_err()
    );
    assert_eq!(
      opt_decimal_str_or_num::deserialize(FeedDeserializer(FeedKind::Unit)).unwrap(),
      None
    );
    assert_eq!(
      opt_decimal_str_or_num::deserialize(FeedDeserializer(FeedKind::None)).unwrap(),
      None
    );
    assert!(
      opt_decimal_str_or_num::deserialize(IntoDeserializer::<ValErr>::into_deserializer(
        BufferedValue::F64(f64::INFINITY)
      ))
      .is_err()
    );
  }
}
