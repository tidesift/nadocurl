// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use core::{
  fmt::{Debug, Display},
  hash::{Hash, Hasher},
  str::FromStr,
  time::Duration,
};
use std::collections::hash_map::DefaultHasher;

use nadocurl_types::{
  BuilderFeeDeciBps, BuilderId, CandlestickGranularity, ChainId, Decimal, Empty, ErrorCode,
  EvmAddress, FixedConversionError, HealthKind, I128X18, InvalidBuilderFeeError,
  InvalidHexBytesError, InvalidOrderAppendixError, InvalidOrderNonceError,
  InvalidSignatureHexError, InvalidSubaccountNameError, OrderAppendix, OrderAppendixBuilder,
  OrderDigest, OrderNonce, OrderSide, OrderType, ParseEnumError, PositionDirection, ProductId,
  ProductType, ResponseStatus, Subaccount, TimestampMs, TimestampNs, TimestampSec, TriggerKind,
  TwapAppendixParams, TxHash, U128X18, Utf8Bytes, VERSION, WsMethod, X18_DECIMALS, X18_SCALE_I128,
  X18_SCALE_U128,
};

fn hash_of<T: Hash>(value: &T) -> u64 {
  let mut hasher = DefaultHasher::new();
  value.hash(&mut hasher);
  hasher.finish()
}

fn default_of<T: Default>() -> T {
  T::default()
}

fn check_closed_str_enum<T>(variants: &[(T, &'static str)])
where
  T: Copy
    + Debug
    + Display
    + Eq
    + Ord
    + Hash
    + AsRef<str>
    + FromStr
    + TryFrom<&'static str>
    + TryFrom<Utf8Bytes>
    + PartialEq<str>
    + PartialEq<&'static str>,
  str: PartialEq<T>,
  &'static str: PartialEq<T>,
{
  for &(variant, wire) in variants {
    assert_eq!(variant.to_string(), wire);
    let as_str: &str = variant.as_ref();
    assert_eq!(as_str.as_bytes(), wire.as_bytes());
    assert!(variant == wire);
    assert!(variant == *wire);
    assert!(wire == variant);
    assert!(*wire == variant);
    assert_eq!(T::from_str(wire).ok(), Some(variant));
    assert_eq!(T::try_from(wire).ok(), Some(variant));
    assert_eq!(
      T::try_from(Utf8Bytes::from_static(wire)).ok(),
      Some(variant)
    );
    assert!(!format!("{variant:?}").is_empty());
    let _ = hash_of(&variant);
  }
  assert!(T::from_str("__invalid_variant__").is_err());
  assert!(T::try_from("__invalid_variant__").is_err());
  assert!(T::try_from(Utf8Bytes::from_static("__invalid_variant__")).is_err());
}

#[test]
fn fixed_point_and_decimal_full_coverage() {
  assert!(!VERSION.is_empty());
  assert_eq!(X18_DECIMALS, 18);
  assert_eq!(I128X18::SCALE, 18);
  assert_eq!(U128X18::SCALE, 18);

  // Decimal constructors, predicates, arithmetic, traits, and error paths.
  let parts = Decimal::from_parts(12_345, 0, 0, true, 2);
  assert_eq!(parts.to_string(), "-123.45");
  assert!(parts.is_negative());
  assert!(!parts.is_positive());
  assert!(!parts.is_zero());
  assert_eq!(parts.scale(), 2);
  assert_eq!(parts.abs().to_string(), "123.45");
  assert_eq!((-parts).to_string(), "123.45");
  assert_eq!(Decimal::ZERO, Decimal::default());
  assert!(Decimal::ZERO.is_zero());
  assert!(!Decimal::ZERO.is_positive());
  assert!(!Decimal::ZERO.is_negative());
  assert!(Decimal::ONE.is_positive());
  assert_eq!(Decimal::ONE + Decimal::TEN, Decimal::from(11_u8));
  assert_eq!(Decimal::TEN - Decimal::ONE, Decimal::from(9_u16));
  assert_eq!(Decimal::from(7_u32).to_string(), "7");
  assert_eq!(Decimal::from(8_u64).to_string(), "8");
  assert_eq!(Decimal::from(-1_i8).to_string(), "-1");
  assert_eq!(Decimal::from(-2_i16).to_string(), "-2");
  assert_eq!(Decimal::from(-3_i32).to_string(), "-3");
  assert_eq!(Decimal::from(-4_i64).to_string(), "-4");
  assert_eq!(
    Decimal::from_scaled_i64(-1234, 2).unwrap().to_string(),
    "-12.34"
  );
  assert!(Decimal::from_scaled_i64(1, 29).is_none());
  assert_eq!(
    Decimal::from_scaled_u64(5678, 3).unwrap().to_string(),
    "5.678"
  );
  assert!(Decimal::from_scaled_u64(1, 29).is_none());
  assert_eq!(
    Decimal::from_str("42.50").unwrap().normalize().to_string(),
    "42.5"
  );
  assert_eq!(Decimal::try_from("9.25").unwrap().to_string(), "9.25");
  assert_eq!(
    Decimal::try_from(Utf8Bytes::from_static("3.75"))
      .unwrap()
      .to_string(),
    "3.75"
  );
  let dec_err = Decimal::from_str_exact("not_a_decimal").unwrap_err();
  assert!(!dec_err.to_string().is_empty());
  assert!(!format!("{dec_err:?}").is_empty());
  let dec_err_clone = dec_err.clone();
  assert_eq!(dec_err_clone, dec_err);

  let max_dec = Decimal::from_parts(u32::MAX, u32::MAX, u32::MAX, false, 0);
  let min_dec = Decimal::from_parts(u32::MAX, u32::MAX, u32::MAX, true, 0);
  assert_eq!(
    Decimal::ONE.checked_add(Decimal::TEN),
    Some(Decimal::from(11_u8))
  );
  assert_eq!(max_dec.checked_add(Decimal::ONE), None);
  assert_eq!(
    Decimal::TEN.checked_sub(Decimal::ONE),
    Some(Decimal::from(9_u8))
  );
  assert_eq!(min_dec.checked_sub(Decimal::ONE), None);
  assert_eq!(
    Decimal::TEN.checked_mul(Decimal::TEN),
    Some(Decimal::from(100_u8))
  );
  assert_eq!(max_dec.checked_mul(Decimal::TEN), None);
  assert_eq!(
    Decimal::TEN.checked_div(Decimal::from(2_u8)),
    Some(Decimal::from(5_u8))
  );
  assert_eq!(Decimal::TEN.checked_div(Decimal::ZERO), None);
  assert_eq!(Decimal::ONE.to_i128_x18(), Ok(I128X18::ONE));
  assert_eq!(Decimal::ONE.to_u128_x18(), Ok(U128X18::ONE));
  assert_eq!(
    (-Decimal::ONE).to_u128_x18(),
    Err(FixedConversionError::NegativeValue)
  );
  assert_eq!(hash_of(&Decimal::ONE), hash_of(&Decimal::from(1_u8)));

  // I128X18 methods, checked ops, conversions, overflow paths, and traits.
  assert_eq!(I128X18::new(X18_SCALE_I128), I128X18::ONE);
  assert_eq!(I128X18::ONE.get(), X18_SCALE_I128);
  assert_eq!(I128X18::from(5_i128).raw(), 5);
  assert_eq!(i128::from(I128X18::from_raw(-7)), -7);
  assert!(I128X18::ZERO.is_zero());
  assert!(!I128X18::ZERO.is_positive());
  assert!(!I128X18::ZERO.is_negative());
  assert!(I128X18::ONE.is_positive());
  assert!(I128X18::NEG_ONE.is_negative());
  assert_eq!(I128X18::ONE.checked_neg(), Some(I128X18::NEG_ONE));
  assert_eq!(I128X18::from_raw(i128::MIN).checked_neg(), None);
  assert_eq!(I128X18::NEG_ONE.checked_abs(), Some(I128X18::ONE));
  assert_eq!(I128X18::from_raw(i128::MIN).checked_abs(), None);
  assert_eq!(
    I128X18::ONE.checked_add(I128X18::NEG_ONE),
    Some(I128X18::ZERO)
  );
  assert_eq!(I128X18::from_raw(i128::MAX).checked_add(I128X18::ONE), None);
  assert_eq!(
    I128X18::ZERO.checked_sub(I128X18::ONE),
    Some(I128X18::NEG_ONE)
  );
  assert_eq!(I128X18::from_raw(i128::MIN).checked_sub(I128X18::ONE), None);
  assert_eq!(I128X18::from_raw(-42).to_string(), "-42");
  assert_eq!(I128X18::from_str("-42").unwrap().raw(), -42);
  assert!(I128X18::from_str("bad").is_err());
  assert_eq!(Decimal::try_from(I128X18::ONE).unwrap(), Decimal::ONE);
  assert_eq!(I128X18::try_from(Decimal::ONE).unwrap(), I128X18::ONE);
  assert_eq!(
    I128X18::from_raw(i128::MAX).to_decimal(),
    Err(FixedConversionError::Overflow)
  );
  assert_eq!(
    I128X18::try_from_decimal(max_dec),
    Err(FixedConversionError::Overflow)
  );
  assert_eq!(
    I128X18::from_whole(-100_000_000_000)
      .to_decimal()
      .unwrap()
      .to_string(),
    "-100000000000"
  );
  assert_eq!(hash_of(&I128X18::ONE), hash_of(&I128X18::from_whole(1)));

  // U128X18 methods, checked ops, conversions, overflow paths, and traits.
  assert_eq!(U128X18::new(X18_SCALE_U128), U128X18::ONE);
  assert_eq!(U128X18::ONE.get(), X18_SCALE_U128);
  assert_eq!(U128X18::from(9_u128).raw(), 9);
  assert_eq!(u128::from(U128X18::from_raw(11)), 11);
  assert!(U128X18::ZERO.is_zero());
  assert!(!U128X18::ONE.is_zero());
  assert_eq!(
    U128X18::ONE.checked_add(U128X18::ONE),
    Some(U128X18::from_whole(2))
  );
  assert_eq!(U128X18::from_raw(u128::MAX).checked_add(U128X18::ONE), None);
  assert_eq!(U128X18::ONE.checked_sub(U128X18::ONE), Some(U128X18::ZERO));
  assert_eq!(U128X18::ZERO.checked_sub(U128X18::ONE), None);
  assert_eq!(U128X18::ONE.to_signed(), Ok(I128X18::ONE));
  assert_eq!(
    U128X18::from_raw(u128::MAX).to_signed(),
    Err(FixedConversionError::Overflow)
  );
  assert_eq!(U128X18::from_raw(77).to_string(), "77");
  assert_eq!(U128X18::from_str("77").unwrap().raw(), 77);
  assert!(U128X18::from_str("-1").is_err());
  assert_eq!(Decimal::try_from(U128X18::ONE).unwrap(), Decimal::ONE);
  assert_eq!(U128X18::try_from(Decimal::ONE).unwrap(), U128X18::ONE);
  // Reduced trailing zeros path (large exact integer > 96-bit at x18 scale).
  assert_eq!(
    U128X18::from_whole(100_000_000_000)
      .to_decimal()
      .unwrap()
      .to_string(),
    "100000000000"
  );
  // Overflow when > i128::MAX and not divisible by 10.
  assert_eq!(
    U128X18::from_raw(u128::MAX).to_decimal(),
    Err(FixedConversionError::Overflow)
  );
  // Overflow when <= i128::MAX but > 96-bit and not divisible by 10.
  assert_eq!(
    U128X18::from_raw(i128::MAX as u128).to_decimal(),
    Err(FixedConversionError::Overflow)
  );
  assert_eq!(
    U128X18::try_from_decimal(Decimal::from_str_exact("0.0000000000000000001").unwrap()),
    Err(FixedConversionError::ExcessPrecision(19))
  );
  assert_eq!(
    U128X18::try_from_decimal(max_dec),
    Err(FixedConversionError::Overflow)
  );
  assert_eq!(hash_of(&U128X18::ONE), hash_of(&U128X18::from_whole(1)));
}

#[test]
fn core_errors_full_coverage() {
  // ErrorCode constants, predicates, conversions, Display.
  let code = ErrorCode::new(2118);
  assert_eq!(code, ErrorCode::INVALID_BUILDER);
  assert_eq!(code.get(), 2118);
  assert_eq!(ErrorCode::from(429), ErrorCode::RATE_LIMITED);
  assert_eq!(i32::from(ErrorCode::RATE_LIMIT_EXCEEDED), 1000);
  assert_eq!(code.to_string(), "2118");
  assert!(ErrorCode::RATE_LIMITED.is_rate_limit());
  assert!(ErrorCode::RATE_LIMIT_EXCEEDED.is_rate_limit());
  assert!(!ErrorCode::BAD_REQUEST.is_rate_limit());
  for auth in [
    ErrorCode::UNAUTHORIZED,
    ErrorCode::FORBIDDEN,
    ErrorCode::INVALID_SIGNATURE,
    ErrorCode::INVALID_LINKED_SIGNER,
    ErrorCode::INVALID_ORDER_SIGNER,
  ] {
    assert!(auth.is_auth_error());
  }
  assert!(!ErrorCode::NOT_FOUND.is_auth_error());
  assert!(ErrorCode::INVALID_BUILDER.is_builder_error());
  assert!(!ErrorCode::INTERNAL_SERVER_ERROR.is_builder_error());
  let _ = hash_of(&code);

  // Empty.
  assert_eq!(default_of::<Empty>(), Empty);
  assert_eq!(hash_of(&Empty), hash_of(&default_of::<Empty>()));

  // FixedConversionError.
  let mut prec = FixedConversionError::ExcessPrecision(19);
  assert!(prec.is_excess_precision());
  assert!(!prec.is_overflow());
  assert!(!prec.is_negative_value());
  assert_eq!(*prec.unwrap_excess_precision_ref(), 19);
  *prec.unwrap_excess_precision_mut() = 20;
  assert_eq!(prec.unwrap_excess_precision(), 20);
  assert_eq!(prec.try_unwrap_excess_precision(), Ok(20));
  assert_eq!(prec.try_unwrap_excess_precision_ref(), Ok(&20));
  assert_eq!(prec.try_unwrap_excess_precision_mut(), Ok(&mut 20));
  assert_eq!(
    FixedConversionError::Overflow.try_unwrap_excess_precision(),
    Err(FixedConversionError::Overflow)
  );
  assert!(FixedConversionError::Overflow.is_overflow());
  assert!(FixedConversionError::NegativeValue.is_negative_value());
  for err in [
    FixedConversionError::Overflow,
    FixedConversionError::ExcessPrecision(19),
    FixedConversionError::NegativeValue,
  ] {
    assert!(!err.to_string().is_empty());
  }

  // ParseEnumError, InvalidHexBytesError, InvalidBuilderFeeError, InvalidSignatureHexError.
  let pe = ParseEnumError::new("OrderSide");
  assert_eq!(pe.expected(), "OrderSide");
  assert!(pe.to_string().contains("OrderSide"));

  let he = InvalidHexBytesError::new(20);
  assert_eq!(he.expected_bytes(), 20);
  assert!(he.to_string().contains("20"));

  let bf = InvalidBuilderFeeError::new(2048);
  assert_eq!(bf.value(), 2048);
  assert!(bf.to_string().contains("2048"));

  let se = InvalidSignatureHexError::new();
  assert_eq!(se, default_of::<InvalidSignatureHexError>());
  assert!(!se.to_string().is_empty());

  // InvalidSubaccountNameError.
  let mut tl = InvalidSubaccountNameError::TooLong(14);
  assert!(tl.is_too_long());
  assert!(!tl.is_interior_nul());
  assert_eq!(*tl.unwrap_too_long_ref(), 14);
  *tl.unwrap_too_long_mut() = 15;
  assert_eq!(tl.unwrap_too_long(), 15);
  assert_eq!(tl.try_unwrap_too_long(), Ok(15));
  assert!(InvalidSubaccountNameError::InteriorNul.is_interior_nul());
  assert!(
    InvalidSubaccountNameError::InteriorNul
      .try_unwrap_too_long()
      .is_err()
  );
  assert!(!tl.to_string().is_empty());
  assert!(
    !InvalidSubaccountNameError::InteriorNul
      .to_string()
      .is_empty()
  );

  // InvalidOrderNonceError.
  let mut recv_err = InvalidOrderNonceError::RecvTimeOverflow(99);
  assert!(recv_err.is_recv_time_overflow());
  assert_eq!(*recv_err.unwrap_recv_time_overflow_ref(), 99);
  *recv_err.unwrap_recv_time_overflow_mut() = 100;
  assert_eq!(recv_err.unwrap_recv_time_overflow(), 100);
  assert_eq!(recv_err.try_unwrap_recv_time_overflow(), Ok(100));
  assert!(recv_err.try_unwrap_random_bits_overflow().is_err());
  let mut rand_err = InvalidOrderNonceError::RandomBitsOverflow(0x10_0000);
  assert!(rand_err.is_random_bits_overflow());
  assert_eq!(*rand_err.unwrap_random_bits_overflow_ref(), 0x10_0000);
  *rand_err.unwrap_random_bits_overflow_mut() = 0x10_0001;
  assert_eq!(rand_err.unwrap_random_bits_overflow(), 0x10_0001);
  assert_eq!(rand_err.try_unwrap_random_bits_overflow(), Ok(0x10_0001));
  assert!(rand_err.try_unwrap_recv_time_overflow().is_err());
  assert!(!recv_err.to_string().is_empty());
  assert!(!rand_err.to_string().is_empty());

  // InvalidOrderAppendixError.
  let v_err = InvalidOrderAppendixError::UnsupportedVersion(2);
  let r_err = InvalidOrderAppendixError::NonZeroReserved(3);
  let f_err = InvalidOrderAppendixError::FeeWithoutBuilder(50);
  let i_err = InvalidOrderAppendixError::IsolatedTwapConflict;
  let t_err = InvalidOrderAppendixError::TwapRequiresIoc(OrderType::PostOnly);
  assert!(v_err.is_unsupported_version());
  assert_eq!(v_err.unwrap_unsupported_version(), 2);
  assert_eq!(v_err.try_unwrap_unsupported_version(), Ok(2));
  assert!(r_err.is_non_zero_reserved());
  assert_eq!(r_err.unwrap_non_zero_reserved(), 3);
  assert_eq!(r_err.try_unwrap_non_zero_reserved(), Ok(3));
  assert!(f_err.is_fee_without_builder());
  assert_eq!(f_err.unwrap_fee_without_builder(), 50);
  assert_eq!(f_err.try_unwrap_fee_without_builder(), Ok(50));
  assert!(i_err.is_isolated_twap_conflict());
  assert!(i_err.try_unwrap_unsupported_version().is_err());
  assert!(t_err.is_twap_requires_ioc());
  assert_eq!(t_err.unwrap_twap_requires_ioc(), OrderType::PostOnly);
  assert_eq!(
    t_err.try_unwrap_twap_requires_ioc(),
    Ok(OrderType::PostOnly)
  );
  for err in [v_err, r_err, f_err, i_err, t_err] {
    assert!(!err.to_string().is_empty());
  }
}

#[test]
fn core_closed_enums_full_coverage() {
  check_closed_str_enum(&[(ProductType::Spot, "spot"), (ProductType::Perp, "perp")]);
  assert!(ProductType::Spot.is_spot());
  assert!(ProductType::Perp.is_perp());

  check_closed_str_enum(&[
    (OrderType::Default, "default"),
    (OrderType::ImmediateOrCancel, "ioc"),
    (OrderType::FillOrKill, "fok"),
    (OrderType::PostOnly, "post_only"),
  ]);
  assert_eq!(OrderType::default(), OrderType::Default);
  assert!(OrderType::Default.is_default());
  assert!(OrderType::ImmediateOrCancel.is_immediate_or_cancel());
  assert!(OrderType::FillOrKill.is_fill_or_kill());
  assert!(OrderType::PostOnly.is_post_only());
  for (bits, ot) in [
    (0, OrderType::Default),
    (1, OrderType::ImmediateOrCancel),
    (2, OrderType::FillOrKill),
    (3, OrderType::PostOnly),
  ] {
    assert_eq!(ot.appendix_bits(), bits);
    assert_eq!(OrderType::from_appendix_bits(bits), Some(ot));
  }
  assert_eq!(OrderType::from_appendix_bits(4), None);

  check_closed_str_enum(&[
    (TriggerKind::None, "none"),
    (TriggerKind::Price, "price"),
    (TriggerKind::Twap, "twap"),
    (TriggerKind::RandomizedTwap, "randomized_twap"),
  ]);
  assert_eq!(TriggerKind::default(), TriggerKind::None);
  assert!(TriggerKind::None.is_none());
  assert!(TriggerKind::Price.is_price());
  assert!(TriggerKind::Twap.is_twap());
  assert!(TriggerKind::RandomizedTwap.is_randomized_twap());
  for (bits, tk) in [
    (0, TriggerKind::None),
    (1, TriggerKind::Price),
    (2, TriggerKind::Twap),
    (3, TriggerKind::RandomizedTwap),
  ] {
    assert_eq!(tk.appendix_bits(), bits);
    assert_eq!(TriggerKind::from_appendix_bits(bits), Some(tk));
  }
  assert_eq!(TriggerKind::from_appendix_bits(4), None);

  check_closed_str_enum(&[
    (ResponseStatus::Success, "success"),
    (ResponseStatus::Failure, "failure"),
  ]);
  assert!(ResponseStatus::Success.is_success());
  assert!(ResponseStatus::Failure.is_failure());

  check_closed_str_enum(&[(OrderSide::Buy, "buy"), (OrderSide::Sell, "sell")]);
  assert!(OrderSide::Buy.is_buy());
  assert!(OrderSide::Sell.is_sell());
  assert_eq!(OrderSide::Buy.opposite(), OrderSide::Sell);
  assert_eq!(OrderSide::Sell.opposite(), OrderSide::Buy);

  check_closed_str_enum(&[
    (PositionDirection::Long, "long"),
    (PositionDirection::Short, "short"),
  ]);
  assert!(PositionDirection::Long.is_long());
  assert!(PositionDirection::Short.is_short());
  assert_eq!(PositionDirection::Long.opposite(), PositionDirection::Short);
  assert_eq!(PositionDirection::Short.opposite(), PositionDirection::Long);

  check_closed_str_enum(&[
    (HealthKind::Initial, "initial"),
    (HealthKind::Maintenance, "maintenance"),
    (HealthKind::Unweighted, "unweighted"),
  ]);
  assert!(HealthKind::Initial.is_initial());
  assert!(HealthKind::Maintenance.is_maintenance());
  assert!(HealthKind::Unweighted.is_unweighted());
  assert_eq!(HealthKind::Initial.index(), 0);
  assert_eq!(HealthKind::Maintenance.index(), 1);
  assert_eq!(HealthKind::Unweighted.index(), 2);

  check_closed_str_enum(&[
    (WsMethod::Subscribe, "subscribe"),
    (WsMethod::Unsubscribe, "unsubscribe"),
    (WsMethod::List, "list"),
    (WsMethod::Authenticate, "authenticate"),
  ]);
  assert!(WsMethod::Subscribe.is_subscribe());
  assert!(WsMethod::Unsubscribe.is_unsubscribe());
  assert!(WsMethod::List.is_list());
  assert!(WsMethod::Authenticate.is_authenticate());

  let grans = [
    (CandlestickGranularity::OneMinute, 60_u32),
    (CandlestickGranularity::FiveMinutes, 300),
    (CandlestickGranularity::FifteenMinutes, 900),
    (CandlestickGranularity::OneHour, 3_600),
    (CandlestickGranularity::TwoHours, 7_200),
    (CandlestickGranularity::FourHours, 14_400),
    (CandlestickGranularity::OneDay, 86_400),
    (CandlestickGranularity::OneWeek, 604_800),
    (CandlestickGranularity::FourWeeks, 2_592_000),
  ];
  for (g, secs) in grans {
    assert_eq!(g.as_secs(), secs);
    assert_eq!(g.as_duration(), Duration::from_secs(u64::from(secs)));
    assert_eq!(CandlestickGranularity::from_secs(secs), Some(g));
    assert_eq!(CandlestickGranularity::try_from(secs), Ok(g));
    assert_eq!(u32::from(g), secs);
  }
  assert!(CandlestickGranularity::OneMinute.is_one_minute());
  assert!(CandlestickGranularity::FiveMinutes.is_five_minutes());
  assert!(CandlestickGranularity::FifteenMinutes.is_fifteen_minutes());
  assert!(CandlestickGranularity::OneHour.is_one_hour());
  assert!(CandlestickGranularity::TwoHours.is_two_hours());
  assert!(CandlestickGranularity::FourHours.is_four_hours());
  assert!(CandlestickGranularity::OneDay.is_one_day());
  assert!(CandlestickGranularity::OneWeek.is_one_week());
  assert!(CandlestickGranularity::FourWeeks.is_four_weeks());
  assert_eq!(CandlestickGranularity::from_secs(99), None);
  assert_eq!(
    CandlestickGranularity::try_from(99),
    Err(ParseEnumError::new("CandlestickGranularity"))
  );
}

#[test]
fn core_ids_and_order_appendix_full_coverage() {
  // ProductId.
  let pid = ProductId::new(2);
  assert_eq!(ProductId::QUOTE, ProductId::default());
  assert_eq!(pid.get(), 2);
  assert_eq!(ProductId::from(2_u32), pid);
  assert_eq!(u32::from(pid), 2);
  assert_eq!(pid.to_string(), "2");
  assert_eq!(ProductId::from_str("2").unwrap(), pid);
  assert!(ProductId::from_str("abc").is_err());

  // EvmAddress (lowercase, uppercase 0X, bad prefix, bad len, bad hi & lo nibbles).
  let upper = EvmAddress::from_hex("0X05EC92D78ED421F3D3ADA77FFDE167106565974E").unwrap();
  assert_eq!(upper, EvmAddress::MAINNET_ENDPOINT);
  assert!(!upper.is_zero());
  assert!(EvmAddress::ZERO.is_zero());
  assert_eq!(EvmAddress::from(upper.to_bytes()), upper);
  let raw_addr: [u8; 20] = upper.into();
  assert_eq!(upper.as_bytes(), &raw_addr);
  assert_eq!(upper.as_ref(), raw_addr.as_slice());
  assert_eq!(
    EvmAddress::from_str(&upper.to_string()).unwrap(),
    EvmAddress::MAINNET_ENDPOINT
  );
  assert_eq!(
    EvmAddress::try_from(upper.to_string().as_str()).unwrap(),
    EvmAddress::MAINNET_ENDPOINT
  );
  assert_eq!(format!("{upper:?}"), upper.to_string());
  assert_eq!(upper.to_hex_bytes().len(), 42);
  // Invalid hi nibble ('g') and lo nibble ('z').
  assert!(EvmAddress::from_hex("0xg000000000000000000000000000000000000000").is_err());
  assert!(EvmAddress::from_hex("0x0z00000000000000000000000000000000000000").is_err());
  assert!(EvmAddress::from_hex("0x1234").is_err());
  assert!(EvmAddress::from_hex("05ec92d78ed421f3d3ada77ffde167106565974e").is_err());

  // Subaccount.
  let sub = Subaccount::from_owner_and_name(EvmAddress::MAINNET_ENDPOINT, "twelve_bytes").unwrap();
  assert_eq!(sub.owner(), EvmAddress::MAINNET_ENDPOINT);
  assert_eq!(sub.name_str().unwrap(), "twelve_bytes");
  assert_eq!(sub.name_bytes(), *b"twelve_bytes");
  assert_eq!(Subaccount::ZERO.name_str().unwrap(), "");
  let non_utf8_sub = Subaccount::from_owner_and_name_bytes(EvmAddress::ZERO, [0xFF; 12]);
  assert!(non_utf8_sub.name_str().is_err());
  let sub_bytes: [u8; 32] = sub.into();
  assert_eq!(Subaccount::new(sub_bytes), sub);
  assert_eq!(Subaccount::from(sub_bytes), sub);
  assert_eq!(sub.to_bytes(), sub_bytes);
  assert_eq!(sub.as_bytes(), &sub_bytes);
  assert_eq!(sub.as_ref(), sub_bytes.as_slice());
  assert_eq!(sub.to_hex_bytes().len(), 66);
  assert_eq!(format!("{sub:?}"), sub.to_string());
  assert_eq!(Subaccount::from_str(&sub.to_string()).unwrap(), sub);
  assert_eq!(Subaccount::try_from(sub.to_string().as_str()).unwrap(), sub);
  assert!(Subaccount::from_hex("0x1234").is_err());

  // OrderDigest & TxHash.
  let d = OrderDigest::new([0xAB; 32]);
  let d_bytes: [u8; 32] = d.into();
  assert_eq!(OrderDigest::from(d_bytes), d);
  assert_eq!(d.to_bytes(), d_bytes);
  assert_eq!(d.as_bytes(), &d_bytes);
  assert_eq!(d.as_ref(), d_bytes.as_slice());
  assert_eq!(d.to_hex_bytes().len(), 66);
  assert_eq!(format!("{d:?}"), d.to_string());
  assert_eq!(OrderDigest::from_str(&d.to_string()).unwrap(), d);
  assert_eq!(OrderDigest::try_from(d.to_string().as_str()).unwrap(), d);
  assert_eq!(OrderDigest::ZERO, OrderDigest::default());
  assert!(OrderDigest::from_hex("bad").is_err());

  let tx = TxHash::new([0xCD; 32]);
  let tx_bytes: [u8; 32] = tx.into();
  assert_eq!(TxHash::from(tx_bytes), tx);
  assert_eq!(tx.to_bytes(), tx_bytes);
  assert_eq!(tx.as_bytes(), &tx_bytes);
  assert_eq!(tx.as_ref(), tx_bytes.as_slice());
  assert_eq!(tx.to_hex_bytes().len(), 66);
  assert_eq!(format!("{tx:?}"), tx.to_string());
  assert_eq!(TxHash::from_str(&tx.to_string()).unwrap(), tx);
  assert_eq!(TxHash::try_from(tx.to_string().as_str()).unwrap(), tx);
  assert_eq!(TxHash::ZERO, TxHash::default());
  assert!(TxHash::from_hex("bad").is_err());

  // BuilderId & BuilderFeeDeciBps.
  assert!(BuilderId::NONE.is_none());
  assert!(!BuilderId::new(42).is_none());
  assert_eq!(BuilderId::from(42_u16).get(), 42);
  assert_eq!(u16::from(BuilderId::new(42)), 42);
  assert_eq!(BuilderId::new(42).to_string(), "42");
  assert_eq!(BuilderId::from_str("42").unwrap(), BuilderId::new(42));
  assert!(BuilderId::from_str("bad").is_err());

  assert!(BuilderFeeDeciBps::ZERO.is_zero());
  assert!(!BuilderFeeDeciBps::MAX.is_zero());
  assert_eq!(u16::from(BuilderFeeDeciBps::MAX), 1023);
  assert_eq!(
    BuilderFeeDeciBps::try_from(50_u16).unwrap().to_string(),
    "50"
  );
  assert_eq!(
    BuilderFeeDeciBps::try_from(1024_u16),
    Err(InvalidBuilderFeeError::new(1024))
  );

  // OrderNonce.
  let raw_nonce = OrderNonce::new(12345);
  assert_eq!(OrderNonce::from_raw(12345), raw_nonce);
  assert_eq!(OrderNonce::from(12345_u64), raw_nonce);
  assert_eq!(u64::from(raw_nonce), 12345);
  assert_eq!(raw_nonce.to_string(), "12345");
  assert_eq!(OrderNonce::from_str("12345").unwrap(), raw_nonce);
  assert!(OrderNonce::from_str("bad").is_err());

  // TwapAppendixParams, OrderAppendix, OrderAppendixBuilder.
  let tp = TwapAppendixParams::new(8, 2_500);
  assert_eq!(tp.twap_times(), 8);
  assert_eq!(tp.slippage_x6(), 2_500);
  assert_eq!(TwapAppendixParams::from_value_u64(tp.to_value_u64()), tp);

  assert_eq!(OrderAppendix::new(1), OrderAppendix::DEFAULT_V1);
  assert_eq!(OrderAppendix::DEFAULT_V1.get(), 1);
  assert_eq!(OrderAppendix::from(1_u128), OrderAppendix::DEFAULT_V1);
  assert_eq!(u128::from(OrderAppendix::DEFAULT_V1), 1);
  assert_eq!(OrderAppendix::DEFAULT_V1.to_string(), "1");
  assert_eq!(
    OrderAppendix::from_str("1").unwrap(),
    OrderAppendix::DEFAULT_V1
  );
  assert!(OrderAppendix::from_str("bad").is_err());

  // Cover all 4 OrderType arms and all 4 TriggerKind arms on OrderAppendix.
  for ot in [
    OrderType::Default,
    OrderType::ImmediateOrCancel,
    OrderType::FillOrKill,
    OrderType::PostOnly,
  ] {
    let app = OrderAppendixBuilder::default()
      .order_type(ot)
      .try_build()
      .unwrap();
    assert_eq!(app.order_type(), ot);
  }
  let price_app = OrderAppendix::builder()
    .trigger_kind(TriggerKind::Price)
    .try_build()
    .unwrap();
  assert_eq!(price_app.trigger_kind(), TriggerKind::Price);
  assert_eq!(price_app.twap_params(), None);

  let det_twap = OrderAppendix::builder()
    .twap(false, tp)
    .try_build()
    .unwrap();
  assert_eq!(det_twap.trigger_kind(), TriggerKind::Twap);
  assert_eq!(det_twap.twap_params(), Some(tp));

  let bad_ver = OrderAppendix::builder().version(2).try_build();
  assert_eq!(
    bad_ver,
    Err(InvalidOrderAppendixError::UnsupportedVersion(2))
  );

  // ChainId.
  let cid = ChainId::new(57_073);
  assert_eq!(cid, ChainId::INK_MAINNET);
  assert_eq!(ChainId::from(763_373_u64), ChainId::INK_SEPOLIA);
  assert_eq!(u64::from(cid), 57_073);
  assert_eq!(cid.to_string(), "57073");
  assert_eq!(ChainId::from_str("57073").unwrap(), cid);
  assert!(ChainId::from_str("bad").is_err());

  // TimestampNs, TimestampMs, TimestampSec.
  assert!(TimestampNs::ZERO.is_zero());
  assert!(!TimestampNs::new(1).is_zero());
  assert_eq!(TimestampNs::from(42_i64).as_nanos(), 42);
  assert_eq!(i64::from(TimestampNs::new(-5)), -5);
  assert_eq!(TimestampNs::new(-5).as_millis_trunc(), None);
  assert_eq!(TimestampNs::new(-5).as_secs_trunc(), None);
  assert_eq!(TimestampNs::new(42).to_string(), "42");
  assert_eq!(TimestampNs::from_str("42").unwrap(), TimestampNs::new(42));
  assert!(TimestampNs::from_str("bad").is_err());

  assert!(TimestampMs::ZERO.is_zero());
  assert!(!TimestampMs::new(1_500).is_zero());
  assert_eq!(
    TimestampMs::new(1_500).as_secs_trunc(),
    TimestampSec::new(1)
  );
  assert_eq!(
    TimestampMs::new(1_500).to_nanos(),
    Some(TimestampNs::new(1_500_000_000))
  );
  assert_eq!(TimestampMs::new(u64::MAX).to_nanos(), None);
  assert_eq!(
    TimestampMs::new((i64::MAX as u64 / 1_000_000) + 1).to_nanos(),
    None
  );
  assert_eq!(TimestampMs::from(7_u64).as_millis(), 7);
  assert_eq!(u64::from(TimestampMs::new(7)), 7);
  assert_eq!(TimestampMs::new(7).to_string(), "7");
  assert_eq!(TimestampMs::from_str("7").unwrap(), TimestampMs::new(7));
  assert!(TimestampMs::from_str("bad").is_err());

  assert!(TimestampSec::ZERO.is_zero());
  assert!(!TimestampSec::new(10).is_zero());
  assert_eq!(
    TimestampSec::new(10).to_millis(),
    Some(TimestampMs::new(10_000))
  );
  assert_eq!(TimestampSec::new(u64::MAX).to_millis(), None);
  assert_eq!(
    TimestampSec::new(10).to_nanos(),
    Some(TimestampNs::new(10_000_000_000))
  );
  assert_eq!(TimestampSec::new(u64::MAX).to_nanos(), None);
  assert_eq!(
    TimestampSec::new((i64::MAX as u64 / 1_000_000_000) + 1).to_nanos(),
    None
  );
  assert_eq!(TimestampSec::from(9_u64).as_secs(), 9);
  assert_eq!(u64::from(TimestampSec::new(9)), 9);
  assert_eq!(TimestampSec::new(9).to_string(), "9");
  assert_eq!(TimestampSec::from_str("9").unwrap(), TimestampSec::new(9));
  assert!(TimestampSec::from_str("bad").is_err());
}

#[cfg(feature = "serde")]
mod core_serde_tests {
  use nadocurl_types::{
    BuilderFeeDeciBps, BuilderId, CandlestickGranularity, ChainId, Decimal, Empty, ErrorCode,
    EvmAddress, HealthKind, I128X18, OrderAppendix, OrderDigest, OrderNonce, OrderSide, OrderType,
    PositionDirection, ProductId, ProductType, ResponseStatus, Subaccount, TimestampMs,
    TimestampNs, TimestampSec, TriggerKind, TxHash, U128X18, WsMethod,
  };

  #[test]
  fn core_serde_roundtrips_zeroes_extremes_and_errors() {
    // Zero and extreme integer string codecs + expecting errors.
    assert_eq!(serde_json::to_string(&I128X18::ZERO).unwrap(), r#""0""#);
    assert_eq!(
      serde_json::to_string(&I128X18::from_raw(i128::MIN)).unwrap(),
      format!(r#""{}""#, i128::MIN)
    );
    assert_eq!(
      serde_json::from_str::<I128X18>(&format!(r#""{}""#, i128::MIN)).unwrap(),
      I128X18::from_raw(i128::MIN)
    );
    assert!(serde_json::from_str::<I128X18>(r#""bad""#).is_err());
    assert!(serde_json::from_str::<I128X18>("123").is_err());

    assert_eq!(serde_json::to_string(&U128X18::ZERO).unwrap(), r#""0""#);
    assert_eq!(
      serde_json::to_string(&U128X18::from_raw(u128::MAX)).unwrap(),
      format!(r#""{}""#, u128::MAX)
    );
    assert_eq!(
      serde_json::from_str::<U128X18>(&format!(r#""{}""#, u128::MAX)).unwrap(),
      U128X18::from_raw(u128::MAX)
    );
    assert!(serde_json::from_str::<U128X18>(r#""-1""#).is_err());
    assert!(serde_json::from_str::<U128X18>("123").is_err());

    assert_eq!(serde_json::to_string(&Decimal::ZERO).unwrap(), r#""0""#);
    assert!(serde_json::from_str::<Decimal>(r#""bad""#).is_err());

    // Hex fixed-width types: round-trip, invalid string, wrong JSON type (expecting).
    let addr_json = serde_json::to_string(&EvmAddress::MAINNET_ENDPOINT).unwrap();
    assert_eq!(
      serde_json::from_str::<EvmAddress>(&addr_json).unwrap(),
      EvmAddress::MAINNET_ENDPOINT
    );
    assert!(serde_json::from_str::<EvmAddress>(r#""0x1234""#).is_err());
    assert!(serde_json::from_str::<EvmAddress>("123").is_err());

    let sub = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);
    let sub_json = serde_json::to_string(&sub).unwrap();
    assert_eq!(serde_json::from_str::<Subaccount>(&sub_json).unwrap(), sub);
    assert!(serde_json::from_str::<Subaccount>(r#""0x1234""#).is_err());
    assert!(serde_json::from_str::<Subaccount>("123").is_err());

    let digest = OrderDigest::new([0x11; 32]);
    let digest_json = serde_json::to_string(&digest).unwrap();
    assert_eq!(
      serde_json::from_str::<OrderDigest>(&digest_json).unwrap(),
      digest
    );
    assert!(serde_json::from_str::<OrderDigest>(r#""bad""#).is_err());
    assert!(serde_json::from_str::<OrderDigest>("123").is_err());

    let tx_hash = TxHash::new([0x22; 32]);
    let tx_json = serde_json::to_string(&tx_hash).unwrap();
    assert_eq!(serde_json::from_str::<TxHash>(&tx_json).unwrap(), tx_hash);
    assert!(serde_json::from_str::<TxHash>(r#""bad""#).is_err());
    assert!(serde_json::from_str::<TxHash>("123").is_err());

    // Stringified u64/i64/u128 IDs + errors.
    assert_eq!(
      serde_json::to_string(&OrderNonce::new(0)).unwrap(),
      r#""0""#
    );
    assert!(serde_json::from_str::<OrderNonce>(r#""bad""#).is_err());
    assert!(serde_json::from_str::<OrderNonce>("42").is_err());

    assert_eq!(
      serde_json::to_string(&OrderAppendix::from_raw(0)).unwrap(),
      r#""0""#
    );
    assert!(serde_json::from_str::<OrderAppendix>(r#""bad""#).is_err());
    assert!(serde_json::from_str::<OrderAppendix>("1").is_err());

    assert_eq!(serde_json::to_string(&ChainId::new(0)).unwrap(), r#""0""#);
    assert!(serde_json::from_str::<ChainId>(r#""bad""#).is_err());

    assert_eq!(serde_json::to_string(&TimestampNs::ZERO).unwrap(), r#""0""#);
    assert_eq!(
      serde_json::from_str::<TimestampNs>(r#""-10""#).unwrap(),
      TimestampNs::new(-10)
    );
    assert!(serde_json::from_str::<TimestampNs>(r#""bad""#).is_err());
    assert!(serde_json::from_str::<TimestampNs>("10").is_err());

    assert_eq!(serde_json::to_string(&TimestampMs::ZERO).unwrap(), r#""0""#);
    assert_eq!(
      serde_json::from_str::<TimestampMs>(r#""123""#).unwrap(),
      TimestampMs::new(123)
    );
    assert!(serde_json::from_str::<TimestampMs>(r#""bad""#).is_err());
    assert!(serde_json::from_str::<TimestampMs>("123").is_err());

    assert_eq!(
      serde_json::to_string(&TimestampSec::ZERO).unwrap(),
      r#""0""#
    );
    assert_eq!(
      serde_json::from_str::<TimestampSec>(r#""456""#).unwrap(),
      TimestampSec::new(456)
    );
    assert!(serde_json::from_str::<TimestampSec>(r#""bad""#).is_err());
    assert!(serde_json::from_str::<TimestampSec>("456").is_err());

    // Transparent numeric IDs and BuilderFeeDeciBps.
    assert_eq!(serde_json::to_string(&ProductId::new(2)).unwrap(), "2");
    assert_eq!(
      serde_json::from_str::<ProductId>("2").unwrap(),
      ProductId::new(2)
    );
    assert_eq!(serde_json::to_string(&BuilderId::new(9)).unwrap(), "9");
    assert_eq!(
      serde_json::from_str::<BuilderId>("9").unwrap(),
      BuilderId::new(9)
    );
    assert_eq!(
      serde_json::to_string(&ErrorCode::INVALID_BUILDER).unwrap(),
      "2118"
    );
    assert_eq!(
      serde_json::from_str::<ErrorCode>("2118").unwrap(),
      ErrorCode::INVALID_BUILDER
    );
    assert_eq!(
      serde_json::to_string(&BuilderFeeDeciBps::MAX).unwrap(),
      "1023"
    );
    assert_eq!(
      serde_json::from_str::<BuilderFeeDeciBps>("1023").unwrap(),
      BuilderFeeDeciBps::MAX
    );
    assert!(serde_json::from_str::<BuilderFeeDeciBps>("1024").is_err());

    // CandlestickGranularity & closed enums.
    for g in [
      CandlestickGranularity::OneMinute,
      CandlestickGranularity::FiveMinutes,
      CandlestickGranularity::FifteenMinutes,
      CandlestickGranularity::OneHour,
      CandlestickGranularity::TwoHours,
      CandlestickGranularity::FourHours,
      CandlestickGranularity::OneDay,
      CandlestickGranularity::OneWeek,
      CandlestickGranularity::FourWeeks,
    ] {
      let s = serde_json::to_string(&g).unwrap();
      assert_eq!(
        serde_json::from_str::<CandlestickGranularity>(&s).unwrap(),
        g
      );
    }
    assert!(serde_json::from_str::<CandlestickGranularity>("123").is_err());

    for v in [ProductType::Spot, ProductType::Perp] {
      let s = serde_json::to_string(&v).unwrap();
      assert_eq!(serde_json::from_str::<ProductType>(&s).unwrap(), v);
    }
    for v in [
      OrderType::Default,
      OrderType::ImmediateOrCancel,
      OrderType::FillOrKill,
      OrderType::PostOnly,
    ] {
      let s = serde_json::to_string(&v).unwrap();
      assert_eq!(serde_json::from_str::<OrderType>(&s).unwrap(), v);
    }
    for v in [
      TriggerKind::None,
      TriggerKind::Price,
      TriggerKind::Twap,
      TriggerKind::RandomizedTwap,
    ] {
      let s = serde_json::to_string(&v).unwrap();
      assert_eq!(serde_json::from_str::<TriggerKind>(&s).unwrap(), v);
    }
    for v in [ResponseStatus::Success, ResponseStatus::Failure] {
      let s = serde_json::to_string(&v).unwrap();
      assert_eq!(serde_json::from_str::<ResponseStatus>(&s).unwrap(), v);
    }
    for v in [OrderSide::Buy, OrderSide::Sell] {
      let s = serde_json::to_string(&v).unwrap();
      assert_eq!(serde_json::from_str::<OrderSide>(&s).unwrap(), v);
    }
    for v in [PositionDirection::Long, PositionDirection::Short] {
      let s = serde_json::to_string(&v).unwrap();
      assert_eq!(serde_json::from_str::<PositionDirection>(&s).unwrap(), v);
    }
    for v in [
      HealthKind::Initial,
      HealthKind::Maintenance,
      HealthKind::Unweighted,
    ] {
      let s = serde_json::to_string(&v).unwrap();
      assert_eq!(serde_json::from_str::<HealthKind>(&s).unwrap(), v);
    }
    for v in [
      WsMethod::Subscribe,
      WsMethod::Unsubscribe,
      WsMethod::List,
      WsMethod::Authenticate,
    ] {
      let s = serde_json::to_string(&v).unwrap();
      assert_eq!(serde_json::from_str::<WsMethod>(&s).unwrap(), v);
    }

    // Empty expecting error on non-null non-object.
    assert!(serde_json::from_str::<Empty>("123").is_err());
    assert_eq!(serde_json::from_str::<Option<Empty>>("null").unwrap(), None);
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::{
    borrow::Borrow,
    fmt::{Debug, Display},
    hash::Hash,
    ops::Deref,
    str::FromStr,
  };

  use nadocurl_types::{
    ApiError, CandlestickGranularity, ChainId, Decimal, Empty, EnvelopeError, ErrorCode,
    EvmAddress, GatewayResponse, HealthKind, I128X18, OrderAppendix, OrderDigest, OrderNonce,
    OrderSide, OrderType, OrderUpdateReason, PositionDirection, ProductId, ProductType,
    ResponseStatus, SequencerStatus, SignatureHex, Subaccount, Symbol, ThinVec, TimestampMs,
    TimestampSec, TradingStatus, TriggerKind, TriggerOrderStatus, TxType, U128X18, Utf8Bytes,
    WsMethod, WsStreamType,
    archive::{
      ArchiveProductQuery, ArchiveProductsQuery, ArchiveQuery, ArchiveSnapshotsQuery,
      ArchiveSubaccountQuery, CandlesticksQuery, DirectDepositAddress, EventsLimit, EventsQuery,
      FundingRate, HistoricalOrdersQuery, MarketNetFees, MarketSnapshotsQuery, MatchesQuery,
      OraclePrice, PerpPrice, PortfolioCountPoint, PortfolioPeriod, PortfolioPoint, QuotePrice,
    },
    gateway::{
      Contracts, DynamicFeeQuote, DynamicFeeQuoteKind, DynamicFeeQuoteQuery, FeeRatesQuery,
      GatewayQuery, HealthGroup, HealthSnapshot, Insurance, IsolatedPositionsQuery, LinkedSigner,
      LinkedSignerQuery, MarketLiquidityQuery, MarketPrice, MarketPriceQuery, MarketPricesQuery,
      MaxNlpQuery, MaxOrderSize, MaxOrderSizeQuery, MaxWithdrawable, MaxWithdrawableQuery,
      NlpLockedBalance, NlpLockedBalancesQuery, Nonces, NoncesQuery, OrderQuery, OrderSignersQuery,
      OrdersQuery, PerpBalance, PerpBalanceAmount, SpotBalance, SpotBalanceAmount,
      SubaccountInfoQuery, SymbolsQuery,
      execute::{
        AddOrderSigner, AddOrderSignerExecute, BurnNlp, BurnNlpExecute, CancelAndPlaceExecute,
        CancelOrdersExecute, CancelProductOrdersExecute, Cancellation, CancellationProducts,
        DeleteOrderSigner, DeleteOrderSignerExecute, GatewayExecute, LinkSigner, LinkSignerExecute,
        LiquidateSubaccount, LiquidateSubaccountExecute, MintNlp, MintNlpExecute, Order,
        OrderSignerExecute, PlaceOrderExecute, PlaceOrderResponse, PlaceOrdersExecute, TokenAmount,
        TransferQuote, TransferQuoteExecute, TransferQuoteV2, TransferQuoteV2Execute,
        WithdrawCollateral, WithdrawCollateralExecute, WithdrawCollateralV2,
        WithdrawCollateralV2Execute,
      },
    },
    trigger::{
      DependencyUpdate, ListTriggerOrdersQuery, ListTriggerOrdersTx, ListTwapExecutionsQuery,
      PlaceTriggerOrderExecute, PriceRequirement, PriceTriggerCriteria, TimeTriggerCriteria,
      TriggerCriteria, TriggerDependency, TriggerExecute, UpdateDependencyExecute,
    },
    ws::{
      StreamAuthenticationTx, WsAck, WsAuthRequest, WsCandlestickStream, WsGatewayRequest,
      WsListSubscriptionsRequest, WsMessage, WsProductStream, WsStreamSpec, WsSubaccountStream,
      WsSubscribeRequest, WsSubscriptionCommand, WsUnsubscribeRequest, WsV2GatewayRequest,
    },
  };

  use super::hash_of;

  const VALID_SIG_65: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";
  const VALID_SIG_65_UPPER: &str = "0X112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441B";

  fn check_open_str_enum<T>(known: &[(T, &'static str)])
  where
    T: Clone
      + Debug
      + Display
      + Eq
      + Hash
      + AsRef<str>
      + From<&'static str>
      + From<Utf8Bytes>
      + From<String>
      + FromStr
      + PartialEq<str>
      + PartialEq<&'static str>,
    str: PartialEq<T>,
    &'static str: PartialEq<T>,
  {
    for (variant, wire) in known {
      assert_eq!(variant.to_string(), *wire);
      let as_str: &str = variant.as_ref();
      assert_eq!(as_str.as_bytes(), wire.as_bytes());
      assert!(*variant == *wire);
      assert!(*variant == **wire);
      assert!(*wire == *variant);
      assert!(**wire == *variant);
      assert_eq!(T::from(*wire), *variant);
      assert_eq!(T::from(Utf8Bytes::copy_from_str(wire)), *variant);
      assert_eq!(T::from(String::from(*wire)), *variant);
      assert_eq!(T::from_str(wire).ok(), Some(variant.clone()));
      let _ = hash_of(variant);
    }
    let custom = "__custom_future_variant__";
    let from_str_ref = T::from(custom);
    let from_utf8 = T::from(Utf8Bytes::from_static(custom));
    let from_string = T::from(String::from(custom));
    assert_eq!(from_str_ref, from_utf8);
    assert_eq!(from_str_ref, from_string);
    assert_eq!(from_str_ref.to_string(), custom);
    let from_str_as_str: &str = from_str_ref.as_ref();
    assert_eq!(from_str_as_str.as_bytes(), custom.as_bytes());
    assert!(from_str_ref == custom);
    assert!(custom == from_str_ref);
  }

  #[test]
  fn alloc_string_ids_closed_try_from_string_and_open_enums() {
    // Decimal & closed enums TryFrom<String>.
    assert_eq!(
      Decimal::try_from(String::from("12.34"))
        .unwrap()
        .to_string(),
      "12.34"
    );
    assert!(Decimal::try_from(String::from("bad")).is_err());
    assert_eq!(
      ProductType::try_from(String::from("spot")).unwrap(),
      ProductType::Spot
    );
    assert_eq!(
      OrderType::try_from(String::from("ioc")).unwrap(),
      OrderType::ImmediateOrCancel
    );
    assert_eq!(
      TriggerKind::try_from(String::from("twap")).unwrap(),
      TriggerKind::Twap
    );
    assert_eq!(
      ResponseStatus::try_from(String::from("success")).unwrap(),
      ResponseStatus::Success
    );
    assert_eq!(
      OrderSide::try_from(String::from("sell")).unwrap(),
      OrderSide::Sell
    );
    assert_eq!(
      PositionDirection::try_from(String::from("short")).unwrap(),
      PositionDirection::Short
    );
    assert_eq!(
      HealthKind::try_from(String::from("maintenance")).unwrap(),
      HealthKind::Maintenance
    );
    assert_eq!(
      WsMethod::try_from(String::from("list")).unwrap(),
      WsMethod::List
    );

    // Symbol string_id_newtype! traits.
    let s1 = Symbol::new(Utf8Bytes::from_static("BTC-PERP"));
    let s2 = Symbol::from_static("BTC-PERP");
    let s3 = Symbol::from(Utf8Bytes::from_static("BTC-PERP"));
    let s4 = Symbol::from(String::from("BTC-PERP"));
    let s5 = Symbol::from_str("BTC-PERP").unwrap();
    assert_eq!(s1, s2);
    assert_eq!(s1, s3);
    assert_eq!(s1, s4);
    assert_eq!(s1, s5);
    assert_eq!(s1.as_str(), "BTC-PERP");
    assert_eq!(Deref::deref(&s1), "BTC-PERP");
    assert_eq!(AsRef::<str>::as_ref(&s1), "BTC-PERP");
    assert_eq!(Borrow::<str>::borrow(&s1), "BTC-PERP");
    assert_eq!(s1.to_string(), "BTC-PERP");
    assert!(s1 == "BTC-PERP");
    assert!(s1 == *"BTC-PERP");
    assert!("BTC-PERP" == s1);
    assert!(*"BTC-PERP" == s1);
    assert_eq!(Utf8Bytes::from(s2).as_str(), "BTC-PERP");
    assert_eq!(s1.into_inner().as_str(), "BTC-PERP");
    assert_eq!(Symbol::default().as_str(), "");

    // SignatureHex string_id_newtype! + validation branches.
    let sig = SignatureHex::try_new(VALID_SIG_65).unwrap();
    assert!(sig.is_valid());
    assert!(sig.is_standard_ecdsa());
    let sig_upper = SignatureHex::try_from_str(VALID_SIG_65_UPPER).unwrap();
    assert!(sig_upper.is_valid());
    assert!(sig_upper.is_standard_ecdsa());
    assert!(SignatureHex::try_from_str("0x123").is_err());
    assert!(SignatureHex::try_from_str("0xzzzz").is_err());
    assert!(SignatureHex::try_from_str("nope").is_err());
    let raw_bad = SignatureHex::from_static("not_prefixed");
    assert!(!raw_bad.is_valid());
    assert!(!raw_bad.is_standard_ecdsa());
    let sig_from_string = SignatureHex::from(String::from("0xabcd"));
    assert_eq!(sig_from_string.to_string(), "0xabcd");
    assert_eq!(Deref::deref(&sig_from_string), "0xabcd");
    assert_eq!(AsRef::<str>::as_ref(&sig_from_string), "0xabcd");
    assert_eq!(Borrow::<str>::borrow(&sig_from_string), "0xabcd");
    assert!(sig_from_string == "0xabcd");
    assert!(sig_from_string == *"0xabcd");
    assert!("0xabcd" == sig_from_string);
    assert!(*"0xabcd" == sig_from_string);
    assert_eq!(SignatureHex::from_str("0xabcd").unwrap(), sig_from_string);
    assert_eq!(
      Utf8Bytes::from(SignatureHex::new(Utf8Bytes::from_static("0xabcd"))).as_str(),
      "0xabcd"
    );
    assert_eq!(sig_from_string.into_inner().as_str(), "0xabcd");

    // Open string enums: EVERY known variant + Other.
    check_open_str_enum(&[
      (TradingStatus::Live, "live"),
      (TradingStatus::ReduceOnly, "reduce_only"),
      (TradingStatus::PostOnly, "post_only"),
      (TradingStatus::Paused, "paused"),
      (TradingStatus::Delisted, "delisted"),
    ]);
    assert!(TradingStatus::Live.is_live());
    assert!(TradingStatus::ReduceOnly.is_reduce_only());
    assert!(TradingStatus::PostOnly.is_post_only());
    assert!(TradingStatus::Paused.is_paused());
    assert!(TradingStatus::Delisted.is_delisted());
    let mut ts_other = TradingStatus::from("auction");
    assert!(ts_other.is_other());
    assert_eq!(ts_other.unwrap_other_ref().as_str(), "auction");
    *ts_other.unwrap_other_mut() = Utf8Bytes::from_static("halted");
    assert_eq!(ts_other.try_unwrap_other().unwrap().as_str(), "halted");
    assert!(TradingStatus::Live.try_unwrap_other().is_err());

    check_open_str_enum(&[
      (SequencerStatus::Active, "active"),
      (SequencerStatus::Starting, "starting"),
      (SequencerStatus::Stopping, "stopping"),
      (SequencerStatus::Failed, "failed"),
    ]);
    assert!(SequencerStatus::Active.is_active());
    assert!(SequencerStatus::Starting.is_starting());
    assert!(SequencerStatus::Stopping.is_stopping());
    assert!(SequencerStatus::Failed.is_failed());
    assert_eq!(
      SequencerStatus::from("draining").unwrap_other().as_str(),
      "draining"
    );
    assert!(SequencerStatus::Active.try_unwrap_other().is_err());

    check_open_str_enum(&[
      (TxType::PlaceOrder, "place_order"),
      (TxType::PlaceOrders, "place_orders"),
      (TxType::CancelOrders, "cancel_orders"),
      (TxType::CancelProductOrders, "cancel_product_orders"),
      (TxType::CancelAndPlace, "cancel_and_place"),
      (TxType::WithdrawCollateral, "withdraw_collateral"),
      (TxType::WithdrawCollateralV2, "withdraw_collateral_v2"),
      (TxType::TransferQuote, "transfer_quote"),
      (TxType::TransferQuoteV2, "transfer_quote_v2"),
      (TxType::LiquidateSubaccount, "liquidate_subaccount"),
      (TxType::MintNlp, "mint_nlp"),
      (TxType::BurnNlp, "burn_nlp"),
      (TxType::LinkSigner, "link_signer"),
      (TxType::AddOrderSigner, "add_order_signer"),
      (TxType::DeleteOrderSigner, "delete_order_signer"),
      (TxType::PlaceTriggerOrder, "place_trigger_order"),
      (TxType::CancelTriggerOrders, "cancel_trigger_orders"),
      (
        TxType::CancelProductTriggerOrders,
        "cancel_product_trigger_orders",
      ),
      (TxType::UpdateDependency, "update_dependency"),
    ]);
    assert!(TxType::PlaceOrder.is_place_order());
    assert!(TxType::PlaceOrders.is_place_orders());
    assert!(TxType::CancelOrders.is_cancel_orders());
    assert!(TxType::CancelProductOrders.is_cancel_product_orders());
    assert!(TxType::CancelAndPlace.is_cancel_and_place());
    assert!(TxType::WithdrawCollateral.is_withdraw_collateral());
    assert!(TxType::WithdrawCollateralV2.is_withdraw_collateral_v2());
    assert!(TxType::TransferQuote.is_transfer_quote());
    assert!(TxType::TransferQuoteV2.is_transfer_quote_v2());
    assert!(TxType::LiquidateSubaccount.is_liquidate_subaccount());
    assert!(TxType::MintNlp.is_mint_nlp());
    assert!(TxType::BurnNlp.is_burn_nlp());
    assert!(TxType::LinkSigner.is_link_signer());
    assert!(TxType::AddOrderSigner.is_add_order_signer());
    assert!(TxType::DeleteOrderSigner.is_delete_order_signer());
    assert!(TxType::PlaceTriggerOrder.is_place_trigger_order());
    assert!(TxType::CancelTriggerOrders.is_cancel_trigger_orders());
    assert!(TxType::CancelProductTriggerOrders.is_cancel_product_trigger_orders());
    assert!(TxType::UpdateDependency.is_update_dependency());
    assert_eq!(
      TxType::from("future_tx").unwrap_other().as_str(),
      "future_tx"
    );

    check_open_str_enum(&[
      (OrderUpdateReason::Placed, "placed"),
      (OrderUpdateReason::Filled, "filled"),
      (OrderUpdateReason::Cancelled, "cancelled"),
      (OrderUpdateReason::Expired, "expired"),
    ]);
    assert!(OrderUpdateReason::Placed.is_placed());
    assert!(OrderUpdateReason::Filled.is_filled());
    assert!(OrderUpdateReason::Cancelled.is_cancelled());
    assert!(OrderUpdateReason::Expired.is_expired());
    assert_eq!(
      OrderUpdateReason::from("rejected").unwrap_other().as_str(),
      "rejected"
    );

    check_open_str_enum(&[
      (TriggerOrderStatus::WaitingPrice, "waiting_price"),
      (TriggerOrderStatus::WaitingDependency, "waiting_dependency"),
      (TriggerOrderStatus::Triggered, "triggered"),
      (TriggerOrderStatus::Cancelled, "cancelled"),
      (TriggerOrderStatus::InternalError, "internal_error"),
    ]);
    assert!(TriggerOrderStatus::WaitingPrice.is_waiting_price());
    assert!(TriggerOrderStatus::WaitingDependency.is_waiting_dependency());
    assert!(TriggerOrderStatus::Triggered.is_triggered());
    assert!(TriggerOrderStatus::Cancelled.is_cancelled());
    assert!(TriggerOrderStatus::InternalError.is_internal_error());
    assert_eq!(
      TriggerOrderStatus::from("paused").unwrap_other().as_str(),
      "paused"
    );

    check_open_str_enum(&[
      (WsStreamType::BestBidOffer, "best_bid_offer"),
      (WsStreamType::BookDepth, "book_depth"),
      (WsStreamType::Trade, "trade"),
      (WsStreamType::LatestCandlestick, "latest_candlestick"),
      (WsStreamType::FundingRate, "funding_rate"),
      (WsStreamType::Liquidation, "liquidation"),
      (WsStreamType::Fill, "fill"),
      (WsStreamType::OrderUpdate, "order_update"),
      (WsStreamType::PositionChange, "position_change"),
    ]);
    assert!(!WsStreamType::BestBidOffer.requires_auth());
    assert!(!WsStreamType::BookDepth.requires_auth());
    assert!(!WsStreamType::Trade.requires_auth());
    assert!(!WsStreamType::LatestCandlestick.requires_auth());
    assert!(!WsStreamType::FundingRate.requires_auth());
    assert!(!WsStreamType::Liquidation.requires_auth());
    assert!(!WsStreamType::Fill.requires_auth());
    assert!(WsStreamType::OrderUpdate.requires_auth());
    assert!(!WsStreamType::PositionChange.requires_auth());
    assert!(!WsStreamType::from("other_stream").requires_auth());
  }

  #[test]
  fn alloc_envelopes_and_all_constructors_builders_and_helpers() {
    // ApiError, GatewayResponse, EnvelopeError.
    let api_err = ApiError::new(Some(ErrorCode::INVALID_NONCE), "stale nonce");
    assert_eq!(api_err.code(), Some(ErrorCode::INVALID_NONCE));
    assert_eq!(api_err.message(), "stale nonce");
    assert_eq!(api_err.request_type(), None);
    assert!(api_err.to_string().contains("stale nonce"));

    let ok_env = GatewayResponse::success(42_u32);
    assert!(ok_env.is_success());
    assert!(!ok_env.is_failure());
    assert_eq!(ok_env.status(), ResponseStatus::Success);
    assert_eq!(ok_env.data(), Some(&42));
    assert_eq!(ok_env.request_type(), None);
    assert_eq!(ok_env.error(), None);
    assert_eq!(ok_env.error_code(), None);
    assert_eq!(ok_env.signature(), None);
    assert_eq!(ok_env.id(), None);
    assert_eq!(ok_env.clone().into_data(), Ok(42));
    assert_eq!(ok_env.into_optional_data(), Ok(Some(42)));

    let fail_env = GatewayResponse::<u32>::failure(Some(ErrorCode::RATE_LIMITED), "slow down");
    assert!(fail_env.is_failure());
    assert_eq!(fail_env.error(), Some("slow down"));
    assert_eq!(fail_env.error_code(), Some(ErrorCode::RATE_LIMITED));
    let env_err = fail_env.clone().into_data().unwrap_err();
    assert!(env_err.is_api());
    assert!(!env_err.is_missing_data());
    assert!(!env_err.is_unexpected_failure_status());
    let mut env_err_mut = fail_env.into_optional_data().unwrap_err();
    assert_eq!(env_err_mut.unwrap_api_ref().message(), "slow down");
    assert_eq!(env_err_mut.unwrap_api_mut().message(), "slow down");
    assert_eq!(env_err.try_unwrap_api().unwrap().message(), "slow down");
    assert!(EnvelopeError::MissingData.is_missing_data());
    assert!(EnvelopeError::MissingData.try_unwrap_api().is_err());
    assert!(EnvelopeError::UnexpectedFailureStatus.is_unexpected_failure_status());
    assert!(!EnvelopeError::from(api_err).to_string().is_empty());
    assert!(!EnvelopeError::MissingData.to_string().is_empty());
    assert!(
      !EnvelopeError::UnexpectedFailureStatus
        .to_string()
        .is_empty()
    );

    let addr = EvmAddress::MAINNET_ENDPOINT;
    let sub = Subaccount::default_for(addr);
    let pid = ProductId::new(2);
    let digest = OrderDigest::new([0xAA; 32]);
    let nonce = OrderNonce::new(100);
    let sig = SignatureHex::from_static(VALID_SIG_65);

    // Gateway query structs with `new` / `with_*`.
    let contracts = Contracts::new(ChainId::INK_MAINNET, addr);
    assert_eq!(contracts.chain_id(), ChainId::INK_MAINNET);
    assert_eq!(contracts.endpoint_addr(), addr);

    let nonces = Nonces::new(7, nonce);
    assert_eq!(nonces.tx_nonce(), 7);
    assert_eq!(nonces.order_nonce(), nonce);

    let mp = MarketPrice::new(pid, I128X18::ONE, I128X18::from_whole(2));
    assert_eq!(mp.product_id(), pid);
    assert_eq!(mp.bid_x18(), I128X18::ONE);
    assert_eq!(mp.ask_x18(), I128X18::from_whole(2));

    let hs = HealthSnapshot::new(
      I128X18::from_whole(10),
      I128X18::from_whole(4),
      I128X18::from_whole(6),
    );
    assert_eq!(hs.assets(), I128X18::from_whole(10));
    assert_eq!(hs.liabilities(), I128X18::from_whole(4));
    assert_eq!(hs.health(), I128X18::from_whole(6));

    let sb = SpotBalance::new(ProductId::QUOTE, SpotBalanceAmount::new(I128X18::ONE));
    assert_eq!(sb.product_id(), ProductId::QUOTE);
    assert_eq!(sb.balance().amount(), I128X18::ONE);

    let pb = PerpBalance::new(
      pid,
      PerpBalanceAmount::new(I128X18::ONE, I128X18::NEG_ONE, I128X18::ZERO),
    );
    assert_eq!(pb.product_id(), pid);
    assert_eq!(pb.balance().amount(), I128X18::ONE);
    assert_eq!(pb.balance().v_quote_balance(), I128X18::NEG_ONE);
    assert_eq!(pb.balance().last_cumulative_funding_x18(), I128X18::ZERO);

    assert_eq!(
      MaxOrderSize::new(I128X18::ONE).max_order_size(),
      I128X18::ONE
    );
    assert_eq!(
      MaxWithdrawable::new(I128X18::ONE).max_withdrawable(),
      I128X18::ONE
    );
    let locked = NlpLockedBalance::new(
      SpotBalance::new(ProductId::new(11), SpotBalanceAmount::new(I128X18::ONE)),
      TimestampSec::new(999),
    );
    assert_eq!(locked.balance().balance().amount(), I128X18::ONE);
    assert_eq!(locked.unlocked_at(), TimestampSec::new(999));
    let dfq = DynamicFeeQuote::new(I128X18::ZERO, I128X18::ONE, I128X18::ZERO);
    assert_eq!(dfq.required_fee_x18(), I128X18::ZERO);
    assert_eq!(dfq.fee_cap_x18(), I128X18::ONE);
    assert_eq!(dfq.pressure_x18(), I128X18::ZERO);
    let hg = HealthGroup::new(ProductId::new(1), pid);
    assert_eq!(hg.spot_product_id(), ProductId::new(1));
    assert_eq!(hg.perp_product_id(), pid);
    assert_eq!(LinkedSigner::new(addr).linked_signer(), addr);
    assert_eq!(Insurance::new(I128X18::ONE).insurance(), I128X18::ONE);

    // Gateway query request builders.
    assert_eq!(NoncesQuery::new(addr).address(), addr);
    let sq = SymbolsQuery::default()
      .with_product_type(ProductType::Perp)
      .with_product_ids(ThinVec::from_slice(&[pid]));
    assert_eq!(sq.product_type(), Some(ProductType::Perp));
    assert_eq!(sq.product_ids(), Some([pid].as_slice()));
    let mlq = MarketLiquidityQuery::new(pid, 20);
    assert_eq!((mlq.product_id(), mlq.depth()), (pid, 20));
    assert_eq!(MarketPriceQuery::new(pid).product_id(), pid);
    assert_eq!(
      MarketPricesQuery::new(ThinVec::from_slice(&[pid])).product_ids(),
      &[pid]
    );
    let oq = OrderQuery::new(pid, digest);
    assert_eq!((oq.product_id(), oq.digest()), (pid, digest));
    let osq = OrdersQuery::new(sub).with_product_ids(ThinVec::from_slice(&[pid]));
    assert_eq!(osq.sender(), sub);
    assert_eq!(osq.product_ids(), &[pid]);
    let siq =
      SubaccountInfoQuery::new(sub).with_txns(ThinVec::from_slice(&[Utf8Bytes::from_static("{}")]));
    assert_eq!(siq.subaccount(), sub);
    assert_eq!(siq.txns().unwrap().len(), 1);
    assert_eq!(IsolatedPositionsQuery::new(sub).subaccount(), sub);
    let mosq = MaxOrderSizeQuery::new(sub, pid, I128X18::ONE, PositionDirection::Long)
      .with_spot_leverage(true)
      .with_reduce_only(false)
      .with_isolated(true);
    assert_eq!(mosq.sender(), sub);
    assert_eq!(mosq.product_id(), pid);
    assert_eq!(mosq.price_x18(), I128X18::ONE);
    assert_eq!(mosq.direction(), PositionDirection::Long);
    assert_eq!(mosq.spot_leverage(), Some(true));
    assert_eq!(mosq.reduce_only(), Some(false));
    assert_eq!(mosq.isolated(), Some(true));
    let mwq = MaxWithdrawableQuery::new(sub, ProductId::QUOTE).with_spot_leverage(false);
    assert_eq!(
      (mwq.sender(), mwq.product_id(), mwq.spot_leverage()),
      (sub, ProductId::QUOTE, Some(false))
    );
    let mnq = MaxNlpQuery::new(sub).with_spot_leverage(true);
    assert_eq!((mnq.sender(), mnq.spot_leverage()), (sub, Some(true)));
    assert_eq!(NlpLockedBalancesQuery::new(sub).subaccount(), sub);
    assert_eq!(FeeRatesQuery::new(sub).sender(), sub);
    let dfq_w = DynamicFeeQuoteQuery::withdrawal(sub, ProductId::QUOTE);
    assert_eq!(dfq_w.kind(), DynamicFeeQuoteKind::Withdrawal);
    assert_eq!(dfq_w.sender(), sub);
    assert_eq!(dfq_w.product_id(), Some(ProductId::QUOTE));
    let dfq_t = DynamicFeeQuoteQuery::transfer_quote(sub, sub);
    assert_eq!(dfq_t.kind(), DynamicFeeQuoteKind::TransferQuote);
    assert_eq!(dfq_t.recipient(), Some(sub));
    assert_eq!(LinkedSignerQuery::new(sub).subaccount(), sub);
    assert_eq!(OrderSignersQuery::new(sub).subaccount(), sub);

    // GatewayQuery predicates & try_unwrap.
    assert!(GatewayQuery::Status.is_status());
    assert!(GatewayQuery::Contracts.is_contracts());
    assert!(GatewayQuery::AllProducts.is_all_products());
    assert!(GatewayQuery::EdgeAllProducts.is_edge_all_products());
    assert!(GatewayQuery::NlpPoolInfo.is_nlp_pool_info());
    assert!(GatewayQuery::HealthGroups.is_health_groups());
    assert!(GatewayQuery::Insurance.is_insurance());
    assert_eq!(
      GatewayQuery::Nonces(NoncesQuery::new(addr))
        .unwrap_nonces()
        .address(),
      addr
    );
    assert!(GatewayQuery::Status.try_unwrap_nonces().is_err());

    // Gateway execute structs & builders.
    let order = Order::new(
      sub,
      I128X18::from_whole(100),
      I128X18::ONE,
      TimestampSec::new(999),
      nonce,
      OrderAppendix::DEFAULT_V1,
    );
    assert_eq!(order.sender(), sub);
    assert_eq!(order.price_x18(), I128X18::from_whole(100));
    assert_eq!(order.amount(), I128X18::ONE);
    assert_eq!(order.expiration(), TimestampSec::new(999));
    assert_eq!(order.nonce(), nonce);
    assert_eq!(order.appendix(), OrderAppendix::DEFAULT_V1);

    let place = PlaceOrderExecute::new(pid, order, sig.clone())
      .with_id(5)
      .with_spot_leverage(true)
      .with_borrow_margin(false);
    assert_eq!(place.product_id(), pid);
    assert_eq!(*place.order(), order);
    assert_eq!(place.signature(), &sig);
    assert_eq!(place.id(), Some(5));
    assert_eq!(place.spot_leverage(), Some(true));
    assert_eq!(place.borrow_margin(), Some(false));

    let places = PlaceOrdersExecute::new(ThinVec::from_slice(core::slice::from_ref(&place)))
      .with_stop_on_failure(true);
    assert_eq!(places.orders().len(), 1);
    assert_eq!(places.stop_on_failure(), Some(true));
    assert_eq!(PlaceOrderResponse::new(digest).digest(), digest);

    let cancel_tx = Cancellation::new(
      sub,
      ThinVec::from_slice(&[pid]),
      ThinVec::from_slice(&[digest]),
      nonce,
    );
    assert_eq!(cancel_tx.sender(), sub);
    assert_eq!(cancel_tx.product_ids(), &[pid]);
    assert_eq!(cancel_tx.digests(), &[digest]);
    assert_eq!(cancel_tx.nonce(), nonce);
    let cancel_exec = CancelOrdersExecute::new(cancel_tx.clone(), sig.clone());
    assert_eq!(cancel_exec.tx(), &cancel_tx);
    assert_eq!(cancel_exec.signature(), &sig);

    let cancel_prod_tx = CancellationProducts::new(sub, ThinVec::from_slice(&[pid]), nonce);
    assert_eq!(cancel_prod_tx.sender(), sub);
    assert_eq!(cancel_prod_tx.product_ids(), &[pid]);
    assert_eq!(cancel_prod_tx.nonce(), nonce);
    let cancel_prod_exec =
      CancelProductOrdersExecute::new(cancel_prod_tx.clone(), sig.clone()).with_digest(digest);
    assert_eq!(cancel_prod_exec.tx(), &cancel_prod_tx);
    assert_eq!(cancel_prod_exec.signature(), &sig);
    assert_eq!(cancel_prod_exec.digest(), Some(digest));

    let cap = CancelAndPlaceExecute::new(cancel_tx.clone(), sig.clone(), place.clone());
    assert_eq!(cap.cancel_tx(), &cancel_tx);
    assert_eq!(cap.cancel_signature(), &sig);
    assert_eq!(cap.place_order(), &place);

    let wc = WithdrawCollateral::new(
      sub,
      ProductId::QUOTE,
      TokenAmount::from_raw(1_000_000_000_000_000_000),
      1,
    );
    assert_eq!(
      (wc.sender(), wc.product_id(), wc.amount(), wc.nonce()),
      (
        sub,
        ProductId::QUOTE,
        TokenAmount::from_raw(1_000_000_000_000_000_000),
        1
      )
    );
    let wce = WithdrawCollateralExecute::new(wc, sig.clone())
      .with_spot_leverage(true)
      .with_sequencer_risk_check(false);
    assert_eq!(
      (wce.spot_leverage(), wce.sequencer_risk_check()),
      (Some(true), Some(false))
    );

    let wc2 = WithdrawCollateralV2::new(
      sub,
      ProductId::QUOTE,
      TokenAmount::from_raw(1_000_000_000_000_000_000),
      2,
      EvmAddress::ZERO,
    );
    let wc2e = WithdrawCollateralV2Execute::new(wc2, sig.clone())
      .with_max_fee_x18(U128X18::ONE)
      .with_spot_leverage(false);
    assert_eq!(wc2e.max_fee_x18(), Some(U128X18::ONE));
    assert_eq!(wc2e.spot_leverage(), Some(false));

    let tq = TransferQuote::new(sub, sub, U128X18::ONE, 3);
    assert_eq!(
      (tq.sender(), tq.recipient(), tq.amount(), tq.nonce()),
      (sub, sub, U128X18::ONE, 3)
    );
    let tqe = TransferQuoteExecute::new(tq, sig.clone());
    assert_eq!(*tqe.tx(), tq);

    let tq2 = TransferQuoteV2::new(sub, sub, U128X18::ONE, 4);
    let tq2e = TransferQuoteV2Execute::new(tq2, sig.clone(), U128X18::ONE);
    assert_eq!(tq2e.max_fee_x18(), U128X18::ONE);
    assert_eq!(*tq2e.tx(), tq2);

    let liq = LiquidateSubaccount::new(sub, sub, pid, true, I128X18::ONE, 5);
    assert_eq!(
      (
        liq.sender(),
        liq.liquidatee(),
        liq.product_id(),
        liq.is_encoded_spread(),
        liq.amount(),
        liq.nonce(),
      ),
      (sub, sub, pid, true, I128X18::ONE, 5)
    );
    let liqe = LiquidateSubaccountExecute::new(liq, sig.clone());
    assert_eq!(*liqe.tx(), liq);

    let mint = MintNlp::new(sub, U128X18::ONE, 6);
    assert_eq!(
      (mint.sender(), mint.quote_amount(), mint.nonce()),
      (sub, U128X18::ONE, 6)
    );
    let minte = MintNlpExecute::new(mint, sig.clone()).with_spot_leverage(true);
    assert_eq!(minte.spot_leverage(), Some(true));

    let burn = BurnNlp::new(sub, U128X18::ONE, 7);
    assert_eq!(
      (burn.sender(), burn.nlp_amount(), burn.nonce()),
      (sub, U128X18::ONE, 7)
    );
    let burne = BurnNlpExecute::new(burn, sig.clone());
    assert_eq!(*burne.tx(), burn);

    let link = LinkSigner::new(sub, sub, 8);
    assert_eq!((link.sender(), link.signer(), link.nonce()), (sub, sub, 8));
    let linke = LinkSignerExecute::new(link, sig.clone());
    assert_eq!(*linke.tx(), link);

    let add_os = AddOrderSigner::new(sub, addr, 9);
    assert_eq!(
      (add_os.sender(), add_os.signer().owner(), add_os.nonce()),
      (sub, addr, 9)
    );
    let add_ose = AddOrderSignerExecute::new(add_os, sig.clone());
    let del_os = DeleteOrderSigner::new(sub, addr, 10);
    assert_eq!(
      (del_os.sender(), del_os.signer().owner(), del_os.nonce()),
      (sub, addr, 10)
    );
    let del_ose = DeleteOrderSignerExecute::new(del_os, sig.clone());

    let ose_add = OrderSignerExecute::AddOrderSigner(add_ose.clone());
    assert!(ose_add.is_add_order_signer());
    assert_eq!(ose_add.clone().unwrap_add_order_signer(), add_ose);
    assert!(ose_add.try_unwrap_delete_order_signer().is_err());
    let ose_del = OrderSignerExecute::DeleteOrderSigner(del_ose.clone());
    assert!(ose_del.is_delete_order_signer());
    assert_eq!(ose_del.unwrap_delete_order_signer(), del_ose);

    let gw_exec = GatewayExecute::PlaceOrder(Box::new(place.clone()));
    assert!(gw_exec.is_place_order());
    assert_eq!(gw_exec.unwrap_place_order().product_id(), pid);

    // Archive query/small constructors & builders.
    let cq = CandlesticksQuery::new(pid, CandlestickGranularity::OneHour)
      .with_limit(50)
      .with_max_time(TimestampSec::new(1_700_000_000));
    assert_eq!(
      (cq.product_id(), cq.granularity(), cq.limit(), cq.max_time()),
      (
        pid,
        CandlestickGranularity::OneHour,
        Some(50),
        Some(TimestampSec::new(1_700_000_000)),
      )
    );
    let mq = MatchesQuery::default()
      .with_subaccounts(ThinVec::from_slice(&[sub]))
      .with_product_ids(ThinVec::from_slice(&[pid]))
      .with_isolated(false)
      .with_limit(20)
      .with_max_time(TimestampSec::new(100))
      .with_idx(7);
    assert_eq!(mq.subaccounts(), Some([sub].as_slice()));
    assert_eq!(mq.product_ids(), Some([pid].as_slice()));
    assert_eq!(
      (mq.isolated(), mq.limit(), mq.max_time(), mq.idx()),
      (Some(false), Some(20), Some(TimestampSec::new(100)), Some(7))
    );

    let hoq = HistoricalOrdersQuery::default()
      .with_subaccounts(ThinVec::from_slice(&[sub]))
      .with_product_ids(ThinVec::from_slice(&[pid]))
      .with_digests(ThinVec::from_slice(&[digest]))
      .with_isolated(true)
      .with_limit(10)
      .with_max_time(TimestampSec::new(200))
      .with_idx(8);
    assert_eq!(hoq.digests(), Some([digest].as_slice()));
    assert_eq!(hoq.idx(), Some(8));

    let eq = EventsQuery::default()
      .with_subaccounts(ThinVec::from_slice(&[sub]))
      .with_product_ids(ThinVec::from_slice(&[pid]))
      .with_event_types(ThinVec::from_slice(&[Utf8Bytes::from_static(
        "match_orders",
      )]))
      .with_isolated(false)
      .with_limit(EventsLimit::Raw(15))
      .with_max_time(TimestampSec::new(300))
      .with_idx(9);
    assert_eq!(eq.event_types().unwrap().len(), 1);
    assert_eq!(eq.limit(), Some(EventsLimit::Raw(15)));
    assert_eq!(eq.idx(), Some(9));

    let fr = FundingRate::new(pid, I128X18::ONE, TimestampSec::new(10));
    assert_eq!(
      (fr.product_id(), fr.funding_rate_x18(), fr.update_time()),
      (pid, I128X18::ONE, TimestampSec::new(10))
    );
    let op = OraclePrice::new(pid, I128X18::ONE, TimestampSec::new(11));
    assert_eq!(
      (op.product_id(), op.oracle_price_x18(), op.update_time()),
      (pid, I128X18::ONE, TimestampSec::new(11))
    );
    let pp = PerpPrice::new(
      pid,
      I128X18::ONE,
      I128X18::from_whole(2),
      TimestampSec::new(12),
    );
    assert_eq!(
      (
        pp.product_id(),
        pp.index_price_x18(),
        pp.mark_price_x18(),
        pp.update_time()
      ),
      (
        pid,
        I128X18::ONE,
        I128X18::from_whole(2),
        TimestampSec::new(12)
      )
    );
    let mnf = MarketNetFees::new(pid, I128X18::ONE, TimestampSec::new(13));
    assert_eq!(
      (mnf.product_id(), mnf.net_fees_x18(), mnf.timestamp()),
      (pid, I128X18::ONE, TimestampSec::new(13))
    );
    let pt = PortfolioPoint::new(TimestampSec::new(14), Decimal::ONE);
    assert_eq!(
      (pt.timestamp(), pt.value()),
      (TimestampSec::new(14), Decimal::ONE)
    );
    let cnt = PortfolioCountPoint::new(TimestampSec::new(14), 3);
    assert_eq!((cnt.timestamp(), cnt.count()), (TimestampSec::new(14), 3));
    assert!(PortfolioPeriod::from("day").is_day());
    assert_eq!(DirectDepositAddress::new(addr).v1_address(), addr);
    assert_eq!(QuotePrice::new(I128X18::ONE).price_x18(), I128X18::ONE);
    assert_eq!(ArchiveProductQuery::new(pid).product_id(), pid);
    assert_eq!(
      ArchiveProductsQuery::new(ThinVec::from_slice(&[pid])).product_ids(),
      &[pid]
    );
    let asq = ArchiveSnapshotsQuery::new(3_600)
      .with_count(24)
      .with_max_time(TimestampSec::new(500));
    assert_eq!(
      (asq.granularity(), asq.count(), asq.max_time()),
      (3_600, Some(24), Some(TimestampSec::new(500)))
    );
    let msq = MarketSnapshotsQuery::new(asq).with_product_ids(ThinVec::from_slice(&[pid]));
    assert_eq!(msq.interval().granularity(), 3_600);
    assert_eq!(msq.product_ids(), Some([pid].as_slice()));
    assert_eq!(ArchiveSubaccountQuery::new(sub).subaccount(), sub);
    assert!(ArchiveQuery::QuotePrice(Empty).is_quote_price());
    assert!(ArchiveQuery::SequencerBacklog(Empty).is_sequencer_backlog());

    // Trigger structs & builders.
    let ttc = TimeTriggerCriteria::new(60).with_amounts(ThinVec::from_slice(&[I128X18::ONE]));
    assert_eq!(ttc.interval(), 60);
    assert_eq!(ttc.amounts(), Some([I128X18::ONE].as_slice()));
    assert!(TriggerCriteria::TimeTrigger(ttc).is_time_trigger());
    let dep = TriggerDependency::new(digest, true);
    assert_eq!((dep.digest(), dep.on_partial_fill()), (digest, true));
    let tc = TriggerCriteria::PriceTrigger(
      PriceTriggerCriteria::new(PriceRequirement::OraclePriceAbove(I128X18::ONE))
        .with_dependency(dep),
    );
    let pto = PlaceTriggerOrderExecute::new(pid, order, tc.clone(), sig.clone())
      .with_digest(digest)
      .with_spot_leverage(true)
      .with_borrow_margin(false)
      .with_id(99);
    assert_eq!(pto.product_id(), pid);
    assert_eq!(*pto.order(), order);
    assert_eq!(pto.trigger(), &tc);
    assert_eq!(pto.signature(), &sig);
    assert_eq!(pto.digest(), Some(digest));
    assert_eq!(pto.spot_leverage(), Some(true));
    assert_eq!(pto.borrow_margin(), Some(false));
    assert_eq!(pto.id(), Some(99));
    let TriggerCriteria::PriceTrigger(price) = pto.trigger() else {
      panic!("expected price trigger");
    };
    assert_eq!(price.dependency(), Some(&dep));

    let replacement_digest = OrderDigest::new([0x22; 32]);
    let du = DependencyUpdate::new(sub, digest, replacement_digest, nonce);
    assert_eq!(
      (du.sender(), du.old_digest(), du.new_digest(), du.nonce()),
      (sub, digest, replacement_digest, nonce)
    );
    let ude = UpdateDependencyExecute::new(du, sig.clone());
    assert_eq!(*ude.tx(), du);
    assert_eq!(ude.signature(), &sig);
    assert!(TriggerExecute::UpdateDependency(ude).is_update_dependency());

    let lttx = ListTriggerOrdersTx::new(sub, TimestampMs::new(1_700_000_000_000));
    assert_eq!(
      (lttx.sender(), lttx.recv_time()),
      (sub, TimestampMs::new(1_700_000_000_000))
    );
    let ltq = ListTriggerOrdersQuery::new(lttx, sig.clone())
      .with_product_ids(ThinVec::from_slice(&[pid]))
      .with_trigger_types(ThinVec::from_slice(&[Utf8Bytes::from_static(
        "price_above",
      )]))
      .with_status_types(ThinVec::from_slice(&[TriggerOrderStatus::WaitingPrice]))
      .with_max_update_time(TimestampSec::new(100))
      .with_max_digest(digest)
      .with_digests(ThinVec::from_slice(&[digest]))
      .with_limit(25)
      .with_reduce_only(true);
    assert_eq!(*ltq.tx(), lttx);
    assert_eq!(ltq.signature(), &sig);
    assert_eq!(ltq.product_ids(), Some([pid].as_slice()));
    assert_eq!(ltq.trigger_types().unwrap().len(), 1);
    assert_eq!(ltq.status_types().unwrap().len(), 1);
    assert_eq!(ltq.max_update_time(), Some(TimestampSec::new(100)));
    assert_eq!(ltq.max_digest(), Some(digest));
    assert_eq!(ltq.digests(), Some([digest].as_slice()));
    assert_eq!(ltq.limit(), Some(25));
    assert_eq!(ltq.reduce_only(), Some(true));
    assert_eq!(ListTwapExecutionsQuery::new(digest).digest(), digest);

    // WebSocket structs & enum helpers.
    let ps = WsProductStream::new(pid);
    assert_eq!(ps.product_id(), pid);
    let cs = WsCandlestickStream::new(pid, CandlestickGranularity::FiveMinutes);
    assert_eq!(
      (cs.product_id(), cs.granularity()),
      (pid, CandlestickGranularity::FiveMinutes)
    );
    let ss = WsSubaccountStream::new(sub).with_product_id(pid);
    assert_eq!((ss.subaccount(), ss.product_id()), (sub, Some(pid)));

    let specs = [
      (
        WsStreamSpec::BestBidOffer(ps),
        "best_bid_offer",
        WsStreamType::BestBidOffer,
        false,
      ),
      (
        WsStreamSpec::BookDepth(ps),
        "book_depth",
        WsStreamType::BookDepth,
        false,
      ),
      (WsStreamSpec::Trade(ps), "trade", WsStreamType::Trade, false),
      (
        WsStreamSpec::LatestCandlestick(cs),
        "latest_candlestick",
        WsStreamType::LatestCandlestick,
        false,
      ),
      (
        WsStreamSpec::FundingRate(ps),
        "funding_rate",
        WsStreamType::FundingRate,
        false,
      ),
      (
        WsStreamSpec::Liquidation(ps),
        "liquidation",
        WsStreamType::Liquidation,
        false,
      ),
      (WsStreamSpec::Fill(ss), "fill", WsStreamType::Fill, false),
      (
        WsStreamSpec::OrderUpdate(ss),
        "order_update",
        WsStreamType::OrderUpdate,
        true,
      ),
      (
        WsStreamSpec::PositionChange(ss),
        "position_change",
        WsStreamType::PositionChange,
        false,
      ),
    ];
    for (spec, tag, st, needs_auth) in specs {
      assert_eq!(spec.stream_type_str(), tag);
      assert_eq!(spec.stream_type(), st);
      assert_eq!(spec.requires_auth(), needs_auth);
    }
    assert!(WsStreamSpec::BestBidOffer(ps).is_best_bid_offer());
    assert!(WsStreamSpec::BookDepth(ps).is_book_depth());
    assert!(WsStreamSpec::Trade(ps).is_trade());
    assert!(WsStreamSpec::LatestCandlestick(cs).is_latest_candlestick());
    assert!(WsStreamSpec::FundingRate(ps).is_funding_rate());
    assert!(WsStreamSpec::Liquidation(ps).is_liquidation());
    assert!(WsStreamSpec::Fill(ss).is_fill());
    assert!(WsStreamSpec::OrderUpdate(ss).is_order_update());
    assert!(WsStreamSpec::PositionChange(ss).is_position_change());

    let auth_tx = StreamAuthenticationTx::new(sub, TimestampMs::new(1_700_000_000_000));
    assert_eq!(
      (auth_tx.sender(), auth_tx.expiration()),
      (sub, TimestampMs::new(1_700_000_000_000))
    );
    let sub_req = WsSubscribeRequest::new(WsStreamSpec::BestBidOffer(ps), 1);
    let unsub_req = WsUnsubscribeRequest::new(WsStreamSpec::BookDepth(ps), 2);
    let list_req = WsListSubscriptionsRequest::new(3);
    let auth_req = WsAuthRequest::new(auth_tx, sig.clone(), 4);
    assert_eq!(
      (sub_req.stream(), sub_req.id()),
      (WsStreamSpec::BestBidOffer(ps), 1)
    );
    assert_eq!(
      (unsub_req.stream(), unsub_req.id()),
      (WsStreamSpec::BookDepth(ps), 2)
    );
    assert_eq!(list_req.id(), 3);
    assert_eq!(
      (*auth_req.tx(), auth_req.signature(), auth_req.id()),
      (auth_tx, &sig, 4)
    );

    let c_sub = WsSubscriptionCommand::Subscribe(sub_req);
    let c_unsub = WsSubscriptionCommand::Unsubscribe(unsub_req);
    let c_list = WsSubscriptionCommand::List(list_req);
    let c_auth = WsSubscriptionCommand::Authenticate(auth_req);
    assert_eq!((c_sub.method(), c_sub.id()), (WsMethod::Subscribe, 1));
    assert_eq!((c_unsub.method(), c_unsub.id()), (WsMethod::Unsubscribe, 2));
    assert_eq!((c_list.method(), c_list.id()), (WsMethod::List, 3));
    assert_eq!((c_auth.method(), c_auth.id()), (WsMethod::Authenticate, 4));
    assert!(c_sub.is_subscribe());
    assert!(c_unsub.is_unsubscribe());
    assert!(c_list.is_list());
    assert!(c_auth.is_authenticate());

    let ack_ok = WsAck::ok(10);
    assert!(ack_ok.is_ok());
    assert!(!ack_ok.is_error());
    assert_eq!(
      (ack_ok.id(), ack_ok.result(), ack_ok.error()),
      (Some(10), None, None)
    );
    let ack_err = WsAck::err(None, "boom");
    assert!(!ack_err.is_ok());
    assert!(ack_err.is_error());
    assert_eq!((ack_err.id(), ack_err.error()), (None, Some("boom")));
    assert!(WsMessage::Ack(ack_ok).is_ack());

    let gw_q = WsGatewayRequest::Query(GatewayQuery::Status);
    assert!(gw_q.is_query());
    assert_eq!(gw_q.correlation_id(), None);
    let gw_e = WsGatewayRequest::Execute(Box::new(GatewayExecute::PlaceOrder(Box::new(place))));
    assert!(gw_e.is_execute());
    assert_eq!(gw_e.correlation_id(), Some(5));
    let v2_q = WsV2GatewayRequest::query(GatewayQuery::Status);
    assert!(v2_q.is_query());
    let v2_e = WsV2GatewayRequest::execute(GatewayExecute::CancelOrders(cancel_exec.with_id(2)));
    assert!(v2_e.is_execute());
    assert_eq!(v2_e.correlation_id(), Some(2));
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_alloc_tests {
  use nadocurl_types::{
    CandlestickGranularity, ChainId, Decimal, Empty, EnvelopeError, ErrorCode, EvmAddress,
    GatewayResponse, HealthKind, I128X18, OrderAppendix, OrderDigest, OrderNonce, OrderSide,
    OrderType, OrderUpdateReason, PositionDirection, ProductId, ProductType, SequencerStatus,
    SignatureHex, Subaccount, Symbol, ThinVec, TimestampMs, TimestampNs, TimestampSec,
    TradingStatus, TriggerOrderStatus, TxHash, TxType, U128X18, Utf8Bytes, WsStreamType,
    archive::{
      ArchiveProductQuery, ArchiveProductsQuery, ArchiveQuery, ArchiveSnapshotsQuery,
      ArchiveSubaccountQuery, CandlesticksQuery, CandlesticksResponse, DirectDepositAddress,
      EventsLimit, EventsQuery, EventsResponse, FastWithdrawalSignature, FundingRate,
      FundingRateHistory, HistoricalOrdersQuery, HistoricalOrdersResponse, InterestAndFunding,
      IsolatedSubaccountInfo, IsolatedSubaccountsResponse, LinkedSignerEvent, LiquidationFeedEntry,
      MarketNetFees, MarketSnapshot, MarketSnapshotsQuery, MarketSnapshotsResponse, MatchesQuery,
      MatchesResponse, NlpPayment, NlpSnapshotsResponse, OraclePrice, OraclePricesResponse,
      OrderSignerEvent, PerpPrice, PerpPricesResponse, PortfolioResponse, ProductSnapshot,
      QuotePrice, SequencerBacklog, SubaccountSnapshot, TxSignatureRecord,
    },
    gateway::{
      AllProducts, CancelAndPlaceExecute, CancelOrdersExecute, CancelOrdersResponse,
      CancelProductOrdersExecute, Cancellation, CancellationProducts, Contracts, DynamicFeeQuote,
      DynamicFeeQuoteQuery, EdgeAllProducts, FeeRates, FeeRatesQuery, GatewayExecute, GatewayQuery,
      HealthGroup, HealthGroups, Insurance, IsolatedPositions, IsolatedPositionsQuery,
      LinkedSigner, LinkedSignerQuery, MarketLiquidityQuery, MarketPrice, MarketPriceQuery,
      MarketPrices, MarketPricesQuery, MaxNlpAmount, MaxNlpQuery, MaxOrderSize, MaxOrderSizeQuery,
      MaxWithdrawable, MaxWithdrawableQuery, NlpLockedBalances, NlpLockedBalancesQuery,
      NlpPoolInfo, Nonces, NoncesQuery, OpenOrder, Order, OrderBook, OrderQuery,
      OrderSignerExecute, OrderSigners, OrderSignersQuery, OrdersQuery, PlaceOrderExecute,
      PlaceOrderResponse, PlaceOrdersExecute, ProductOrders, SubaccountInfo, SubaccountInfoQuery,
      SubaccountOrders, SymbolsData, SymbolsQuery, TokenAmount, V2Asset, V2Contract, V2OrderBook,
      V2Ticker, V2Trade,
      execute::{
        AddOrderSigner, AddOrderSignerExecute, BurnNlp, BurnNlpExecute, DeleteOrderSigner,
        DeleteOrderSignerExecute, LinkSigner, LinkSignerExecute, LiquidateSubaccount,
        LiquidateSubaccountExecute, MintNlp, MintNlpExecute, TransferQuote, TransferQuoteExecute,
        TransferQuoteV2, TransferQuoteV2Execute, WithdrawCollateral, WithdrawCollateralExecute,
        WithdrawCollateralV2, WithdrawCollateralV2Execute,
      },
    },
    rewards::{
      LeaderboardRankType, LeaderboardSortOrder, PointsLeaderboardQuery, PointsLeaderboardResponse,
      QualificationStatus, RewardsQuery, RewardsResponse, RewardsSummary, XStockMetadata,
    },
    trigger::{
      DependencyUpdate, ListTriggerOrdersQuery, ListTriggerOrdersResponse, ListTriggerOrdersTx,
      ListTwapExecutionsQuery, ListTwapExecutionsResponse, PlaceTriggerOrderExecute,
      PriceRequirement, PriceTriggerCriteria, TimeTriggerCriteria, TriggerCriteria,
      TriggerDependency, TriggerExecute, UpdateDependencyExecute,
    },
    ws::{
      StreamAuthenticationTx, WsAck, WsAuthRequest, WsCandlestickStream, WsEvent, WsGatewayRequest,
      WsListSubscriptionsRequest, WsMessage, WsProductStream, WsStreamSpec, WsSubaccountStream,
      WsSubscribeRequest, WsSubscriptionCommand, WsSubscriptionsList, WsUnsubscribeRequest,
      WsV2GatewayRequest,
    },
  };

  const ADDR_HEX: &str = "0x05ec92d78ed421f3d3ada77ffde167106565974e";
  const SUB_HEX: &str = "0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000";
  const DIGEST_HEX: &str = "0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
  const TX_HEX: &str = "0x0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
  const SIG_HEX: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

  fn round_trip<T>(value: &T) -> T
  where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + core::fmt::Debug,
  {
    let json = serde_json::to_string(value).unwrap();
    let decoded: T = serde_json::from_str(&json).unwrap();
    assert_eq!(&decoded, value);
    decoded
  }

  fn check_open_enum_serde<T>(known: &[T], other: T)
  where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + core::fmt::Debug + Clone,
  {
    for variant in known {
      let json = serde_json::to_string(variant).unwrap();
      let from_s: T = serde_json::from_str(&json).unwrap();
      assert_eq!(&from_s, variant);
      let val: serde_json::Value = serde_json::from_str(&json).unwrap();
      let from_v: T = serde_json::from_value(val).unwrap();
      assert_eq!(&from_v, variant);
    }
    let other_json = serde_json::to_string(&other).unwrap();
    let from_s = serde_json::from_str::<T>(&other_json);
    let from_v = serde_json::from_value::<T>(serde_json::from_str(&other_json).unwrap());
    #[cfg(feature = "strict-serde")]
    {
      assert!(from_s.is_err());
      assert!(from_v.is_err());
    }
    #[cfg(not(feature = "strict-serde"))]
    {
      assert_eq!(from_s.unwrap(), other);
      assert_eq!(from_v.unwrap(), other);
    }
    // Wrong JSON type triggers `expecting`.
    assert!(serde_json::from_str::<T>("123").is_err());
  }

  #[test]
  fn open_enums_serde_and_strict_serde_coverage() {
    check_open_enum_serde(
      &[
        TradingStatus::Live,
        TradingStatus::ReduceOnly,
        TradingStatus::PostOnly,
        TradingStatus::Paused,
        TradingStatus::Delisted,
      ],
      TradingStatus::from("future_status"),
    );
    check_open_enum_serde(
      &[
        SequencerStatus::Active,
        SequencerStatus::Starting,
        SequencerStatus::Stopping,
        SequencerStatus::Failed,
      ],
      SequencerStatus::from("future_seq"),
    );
    check_open_enum_serde(
      &[
        TxType::PlaceOrder,
        TxType::PlaceOrders,
        TxType::CancelOrders,
        TxType::CancelProductOrders,
        TxType::CancelAndPlace,
        TxType::WithdrawCollateral,
        TxType::WithdrawCollateralV2,
        TxType::TransferQuote,
        TxType::TransferQuoteV2,
        TxType::LiquidateSubaccount,
        TxType::MintNlp,
        TxType::BurnNlp,
        TxType::LinkSigner,
        TxType::AddOrderSigner,
        TxType::DeleteOrderSigner,
        TxType::PlaceTriggerOrder,
        TxType::CancelTriggerOrders,
        TxType::CancelProductTriggerOrders,
        TxType::UpdateDependency,
      ],
      TxType::from("future_tx"),
    );
    check_open_enum_serde(
      &[
        OrderUpdateReason::Placed,
        OrderUpdateReason::Filled,
        OrderUpdateReason::Cancelled,
        OrderUpdateReason::Expired,
      ],
      OrderUpdateReason::from("future_reason"),
    );
    check_open_enum_serde(
      &[
        TriggerOrderStatus::WaitingPrice,
        TriggerOrderStatus::WaitingDependency,
        TriggerOrderStatus::Triggered,
        TriggerOrderStatus::Cancelled,
        TriggerOrderStatus::InternalError,
      ],
      TriggerOrderStatus::from("future_trig"),
    );
    check_open_enum_serde(
      &[
        WsStreamType::BestBidOffer,
        WsStreamType::BookDepth,
        WsStreamType::Trade,
        WsStreamType::LatestCandlestick,
        WsStreamType::FundingRate,
        WsStreamType::Liquidation,
        WsStreamType::Fill,
        WsStreamType::OrderUpdate,
        WsStreamType::PositionChange,
      ],
      WsStreamType::from("future_stream"),
    );
  }

  #[test]
  fn gateway_response_and_query_models_full_coverage() {
    // GatewayResponse full envelope round-trip + failure without error message.
    let full_env: GatewayResponse<Contracts> = serde_json::from_str(&format!(
      r#"{{"status":"success","data":{{"chain_id":"57073","endpoint_addr":"{ADDR_HEX}"}},"request_type":"query_contracts","signature":"{SIG_HEX}","id":7}}"#
    ))
    .unwrap();
    let rt_env = round_trip(&full_env);
    assert_eq!(rt_env.id(), Some(7));
    assert_eq!(rt_env.signature().unwrap().as_str(), SIG_HEX);
    assert_eq!(rt_env.request_type(), Some("query_contracts"));

    let no_msg_fail: GatewayResponse<Contracts> =
      serde_json::from_str(r#"{"status":"failure"}"#).unwrap();
    assert_eq!(
      no_msg_fail.clone().into_data(),
      Err(EnvelopeError::UnexpectedFailureStatus)
    );
    assert_eq!(
      no_msg_fail.into_optional_data(),
      Err(EnvelopeError::UnexpectedFailureStatus)
    );
    let no_data_ok: GatewayResponse<Contracts> =
      serde_json::from_str(r#"{"status":"success"}"#).unwrap();
    assert_eq!(no_data_ok.into_optional_data(), Ok(None));

    // SymbolInfo with all optional fields.
    let symbols: SymbolsData = serde_json::from_str(
      r#"{
        "symbols": {
          "BTC-PERP": {
            "type": "perp",
            "product_id": 2,
            "symbol": "BTC-PERP",
            "price_increment_x18": "1000000000000000000",
            "size_increment": "1000000000000000",
            "min_size": "1000000000000000",
            "maker_fee_rate_x18": "0",
            "taker_fee_rate_x18": "350000000000000",
            "long_weight_initial_x18": "950000000000000000",
            "long_weight_maintenance_x18": "975000000000000000",
            "short_weight_initial_x18": "1050000000000000000",
            "short_weight_maintenance_x18": "1025000000000000000",
            "max_open_interest_x18": "5000000000000000000000",
            "trading_status": "live",
            "isolated_only": false,
            "delisted": false
          }
        }
      }"#,
    )
    .unwrap();
    let symbols = round_trip(&symbols);
    let btc = symbols
      .symbols()
      .get(&Symbol::from_static("BTC-PERP"))
      .unwrap();
    assert_eq!(btc.product_type(), ProductType::Perp);
    assert_eq!(btc.product_id(), ProductId::new(2));
    assert_eq!(btc.symbol().as_str(), "BTC-PERP");
    assert_eq!(btc.price_increment_x18(), I128X18::ONE);
    assert_eq!(btc.size_increment().raw(), 1_000_000_000_000_000);
    assert_eq!(btc.min_size().raw(), 1_000_000_000_000_000);
    assert_eq!(btc.maker_fee_rate_x18(), I128X18::ZERO);
    assert_eq!(btc.taker_fee_rate_x18().raw(), 350_000_000_000_000);
    assert_eq!(btc.long_weight_initial_x18().raw(), 950_000_000_000_000_000);
    assert_eq!(
      btc.long_weight_maintenance_x18().raw(),
      975_000_000_000_000_000
    );
    assert_eq!(
      btc.short_weight_initial_x18().unwrap().raw(),
      1_050_000_000_000_000_000
    );
    assert_eq!(
      btc.short_weight_maintenance_x18().unwrap().raw(),
      1_025_000_000_000_000_000
    );
    assert_eq!(
      btc.max_open_interest_x18().unwrap(),
      I128X18::from_whole(5_000)
    );
    assert_eq!(btc.trading_status(), &TradingStatus::Live);
    assert!(!btc.isolated_only());
    assert_eq!(btc.delisted(), Some(false));

    // SpotProduct, PerpProduct, AllProducts, EdgeAllProducts, SubaccountInfo, IsolatedPositions, NlpPoolInfo.
    let spot_prod_json = format!(
      r#"{{
        "product_id": 0,
        "oracle_price_x18": "1000000000000000000",
        "risk": {{
          "long_weight_initial_x18": "1000000000000000000",
          "short_weight_initial_x18": "1000000000000000000",
          "long_weight_maintenance_x18": "1000000000000000000",
          "short_weight_maintenance_x18": "1000000000000000000",
          "large_position_penalty_x18": "0",
          "price_x18": "1000000000000000000"
        }},
        "config": {{
          "token": "{ADDR_HEX}",
          "interest_inflection_util_x18": "800000000000000000",
          "interest_floor_x18": "10000000000000000",
          "interest_small_cap_x18": "40000000000000000",
          "interest_large_cap_x18": "1000000000000000000",
          "withdraw_fee_x18": "1000000000000000000",
          "min_deposit_rate_x18": "0"
        }},
        "state": {{
          "cumulative_deposits_multiplier_x18": "1000000000000000000",
          "cumulative_borrows_multiplier_x18": "1000000000000000000",
          "total_deposits_normalized": "5000000000000000000000",
          "total_borrows_normalized": "100000000000000000000"
        }},
        "book_info": {{
          "size_increment": "1000000000000000",
          "price_increment_x18": "1000000000000000",
          "min_size": "10000000000000000",
          "collected_fees": "0",
          "lp_spread_x18": "100000000000000"
        }}
      }}"#
    );
    let perp_prod_json = r#"{
      "product_id": 2,
      "oracle_price_x18": "50000000000000000000000",
      "risk": {
        "long_weight_initial_x18": "950000000000000000",
        "short_weight_initial_x18": "1050000000000000000",
        "long_weight_maintenance_x18": "975000000000000000",
        "short_weight_maintenance_x18": "1025000000000000000"
      },
      "state": {
        "cumulative_funding_long_x18": "100000000000000000",
        "cumulative_funding_short_x18": "-100000000000000000",
        "available_settle": "50000000000000000000",
        "open_interest": "250000000000000000000"
      },
      "book_info": {
        "size_increment": "1000000000000000",
        "price_increment_x18": "1000000000000000000",
        "min_size": "1000000000000000",
        "collected_fees": "1000000000000000000"
      }
    }"#;

    let all_prods: AllProducts = serde_json::from_str(&format!(
      r#"{{"spot_products":[{spot_prod_json}],"perp_products":[{perp_prod_json}]}}"#
    ))
    .unwrap();
    let all_prods = round_trip(&all_prods);
    let sp = &all_prods.spot_products()[0];
    assert_eq!(sp.product_id(), ProductId::QUOTE);
    assert_eq!(sp.oracle_price_x18(), I128X18::ONE);
    assert_eq!(sp.risk().long_weight_initial_x18(), I128X18::ONE);
    assert_eq!(sp.risk().short_weight_initial_x18(), I128X18::ONE);
    assert_eq!(sp.risk().long_weight_maintenance_x18(), I128X18::ONE);
    assert_eq!(sp.risk().short_weight_maintenance_x18(), I128X18::ONE);
    assert_eq!(sp.risk().large_position_penalty_x18(), Some(I128X18::ZERO));
    assert_eq!(sp.risk().price_x18(), Some(I128X18::ONE));
    assert_eq!(sp.config().token(), EvmAddress::MAINNET_ENDPOINT);
    assert_eq!(
      sp.config().interest_inflection_util_x18().raw(),
      800_000_000_000_000_000
    );
    assert_eq!(
      sp.config().interest_floor_x18().raw(),
      10_000_000_000_000_000
    );
    assert_eq!(
      sp.config().interest_small_cap_x18().raw(),
      40_000_000_000_000_000
    );
    assert_eq!(sp.config().interest_large_cap_x18(), I128X18::ONE);
    assert_eq!(sp.config().withdraw_fee_x18(), Some(I128X18::ONE));
    assert_eq!(sp.config().min_deposit_rate_x18(), Some(I128X18::ZERO));
    assert_eq!(
      sp.state().cumulative_deposits_multiplier_x18(),
      I128X18::ONE
    );
    assert_eq!(sp.state().cumulative_borrows_multiplier_x18(), I128X18::ONE);
    assert_eq!(
      sp.state().total_deposits_normalized(),
      I128X18::from_whole(5_000)
    );
    assert_eq!(
      sp.state().total_borrows_normalized(),
      I128X18::from_whole(100)
    );
    assert_eq!(sp.book_info().size_increment().raw(), 1_000_000_000_000_000);
    assert_eq!(
      sp.book_info().price_increment_x18().raw(),
      1_000_000_000_000_000
    );
    assert_eq!(sp.book_info().min_size().raw(), 10_000_000_000_000_000);
    assert_eq!(sp.book_info().collected_fees(), I128X18::ZERO);
    assert_eq!(
      sp.book_info().lp_spread_x18().unwrap().raw(),
      100_000_000_000_000
    );

    let pp = &all_prods.perp_products()[0];
    assert_eq!(pp.product_id(), ProductId::new(2));
    assert_eq!(pp.oracle_price_x18(), I128X18::from_whole(50_000));
    assert_eq!(
      pp.risk().long_weight_initial_x18().raw(),
      950_000_000_000_000_000
    );
    assert_eq!(
      pp.state().cumulative_funding_long_x18().raw(),
      100_000_000_000_000_000
    );
    assert_eq!(
      pp.state().cumulative_funding_short_x18().raw(),
      -100_000_000_000_000_000
    );
    assert_eq!(pp.state().available_settle(), I128X18::from_whole(50));
    assert_eq!(pp.state().open_interest(), I128X18::from_whole(250));
    assert_eq!(pp.book_info().collected_fees(), I128X18::ONE);

    let edge_all: EdgeAllProducts = serde_json::from_str(&format!(
      r#"{{"edge_all_products":{{"57073":{{"spot_products":[{spot_prod_json}],"perp_products":[{perp_prod_json}]}}}}}}"#
    ))
    .unwrap();
    let edge_all = round_trip(&edge_all);
    assert!(
      edge_all
        .edge_all_products()
        .contains_key(&ChainId::INK_MAINNET)
    );

    let sub_info_json = format!(
      r#"{{
        "subaccount": "{SUB_HEX}",
        "exists": true,
        "healths": [
          {{"assets": "10", "liabilities": "1", "health": "9"}},
          {{"assets": "10", "liabilities": "2", "health": "8"}},
          {{"assets": "10", "liabilities": "0", "health": "10"}}
        ],
        "health_contributions": [["1", "2", "3"]],
        "spot_count": 1,
        "perp_count": 1,
        "spot_balances": [{{"product_id": 0, "balance": {{"amount": "10"}}}}],
        "perp_balances": [{{"product_id": 2, "balance": {{"amount": "1", "v_quote_balance": "-5", "last_cumulative_funding_x18": "0"}}}}],
        "spot_products": [{spot_prod_json}],
        "perp_products": [{perp_prod_json}]
      }}"#
    );
    let sub_info: SubaccountInfo = serde_json::from_str(&sub_info_json).unwrap();
    let sub_info = round_trip(&sub_info);
    assert_eq!(sub_info.subaccount().to_string(), SUB_HEX);
    assert!(sub_info.exists());
    assert_eq!(sub_info.healths().len(), 3);
    assert_eq!(
      sub_info.health(HealthKind::Initial),
      sub_info.initial_health()
    );
    assert_eq!(
      sub_info.health(HealthKind::Maintenance),
      sub_info.maintenance_health()
    );
    assert_eq!(
      sub_info.health(HealthKind::Unweighted),
      sub_info.unweighted_health()
    );
    assert_eq!(sub_info.health_contributions().len(), 1);
    assert_eq!((sub_info.spot_count(), sub_info.perp_count()), (1, 1));
    assert_eq!(sub_info.spot_balances().len(), 1);
    assert_eq!(sub_info.perp_balances().len(), 1);
    assert_eq!(sub_info.spot_products().len(), 1);
    assert_eq!(sub_info.perp_products().len(), 1);

    let iso: IsolatedPositions = serde_json::from_str(&format!(
      r#"{{
        "isolated_positions": [{{
          "subaccount": "{SUB_HEX}",
          "quote_balance": {{"product_id": 0, "balance": {{"amount": "100"}}}},
          "base_balance": {{"product_id": 2, "balance": {{"amount": "1", "v_quote_balance": "-50", "last_cumulative_funding_x18": "0"}}}},
          "quote_product": {spot_prod_json},
          "base_product": {perp_prod_json},
          "quote_healths": ["1", "2", "3"],
          "base_healths": ["4", "5", "6"],
          "healths": [
            {{"assets": "10", "liabilities": "1", "health": "9"}},
            {{"assets": "10", "liabilities": "2", "health": "8"}},
            {{"assets": "10", "liabilities": "0", "health": "10"}}
          ]
        }}]
      }}"#
    ))
    .unwrap();
    let iso = round_trip(&iso);
    let ip = &iso.isolated_positions()[0];
    assert_eq!(ip.subaccount().to_string(), SUB_HEX);
    assert_eq!(ip.quote_balance().product_id(), ProductId::QUOTE);
    assert_eq!(ip.base_balance().product_id(), ProductId::new(2));
    assert_eq!(ip.quote_product().product_id(), ProductId::QUOTE);
    assert_eq!(ip.base_product().product_id(), ProductId::new(2));
    assert!(ip.quote_healths().is_some());
    assert!(ip.base_healths().is_some());
    assert!(ip.healths().is_some());

    let nlp: NlpPoolInfo = serde_json::from_str(&format!(
      r#"{{"nlp_pools":[{{"pool_id":0,"subaccount":"{SUB_HEX}","owner":"{ADDR_HEX}","balance_weight_x18":"1000000000000000000","subaccount_info":{sub_info_json}}}]}}"#
    ))
    .unwrap();
    let nlp = round_trip(&nlp);
    let pool = &nlp.nlp_pools()[0];
    assert_eq!(pool.pool_id(), 0);
    assert_eq!(pool.subaccount().to_string(), SUB_HEX);
    assert_eq!(pool.owner(), EvmAddress::MAINNET_ENDPOINT);
    assert_eq!(pool.balance_weight_x18(), I128X18::ONE);
    assert!(pool.subaccount_info().exists());

    // Remaining Gateway query response structs.
    let book: OrderBook = serde_json::from_str(
      r#"{"bids":[["10","1"]],"asks":[["11","2"]],"product_id":2,"timestamp":"1000"}"#,
    )
    .unwrap();
    let book = round_trip(&book);
    assert_eq!(book.product_id(), Some(ProductId::new(2)));
    assert_eq!(book.bids().len(), 1);
    assert_eq!(book.asks().len(), 1);
    assert_eq!(book.timestamp(), TimestampNs::new(1000));

    let mps: MarketPrices =
      serde_json::from_str(r#"{"market_prices":[{"product_id":2,"bid_x18":"10","ask_x18":"11"}]}"#)
        .unwrap();
    let mps = round_trip(&mps);
    assert_eq!(mps.market_prices().len(), 1);

    let open_order_json = format!(
      r#"{{"product_id":2,"sender":"{SUB_HEX}","price_x18":"10","amount":"5","expiration":"999","nonce":"1","unfilled_amount":"3","digest":"{DIGEST_HEX}","placed_at":1700000000,"appendix":"1537","order_type":"post_only"}}"#
    );
    let oo: OpenOrder = serde_json::from_str(&open_order_json).unwrap();
    let oo = round_trip(&oo);
    assert_eq!(oo.product_id(), ProductId::new(2));
    assert_eq!(oo.sender().to_string(), SUB_HEX);
    assert_eq!(oo.price_x18().raw(), 10);
    assert_eq!(oo.amount().raw(), 5);
    assert_eq!(oo.expiration(), TimestampSec::new(999));
    assert_eq!(oo.nonce(), OrderNonce::new(1));
    assert_eq!(oo.unfilled_amount().raw(), 3);
    assert_eq!(oo.digest().to_string(), DIGEST_HEX);
    assert_eq!(oo.placed_at(), TimestampSec::new(1_700_000_000));
    assert_eq!(oo.appendix(), Some(OrderAppendix::from_raw(1537)));
    assert_eq!(oo.order_type(), Some(OrderType::PostOnly));

    let sub_orders: SubaccountOrders = serde_json::from_str(&format!(
      r#"{{"sender":"{SUB_HEX}","product_orders":[{{"product_id":2,"orders":[{open_order_json}]}}]}}"#
    ))
    .unwrap();
    let sub_orders = round_trip(&sub_orders);
    assert_eq!(sub_orders.sender().to_string(), SUB_HEX);
    assert_eq!(sub_orders.product_orders().len(), 1);
    assert_eq!(sub_orders.product_orders()[0].orders().len(), 1);

    let prod_orders: ProductOrders = serde_json::from_str(&format!(
      r#"{{"sender":"{SUB_HEX}","product_id":2,"orders":[{open_order_json}]}}"#
    ))
    .unwrap();
    let prod_orders = round_trip(&prod_orders);
    assert_eq!(prod_orders.sender().to_string(), SUB_HEX);
    assert_eq!(prod_orders.product_id(), ProductId::new(2));
    assert_eq!(prod_orders.orders().len(), 1);

    let _ = round_trip(&MaxOrderSize::new(I128X18::ONE));
    let _ = round_trip(&MaxWithdrawable::new(I128X18::ONE));
    let mna: MaxNlpAmount =
      serde_json::from_str(r#"{"max_quote_amount":"10","max_nlp_amount":"20"}"#).unwrap();
    let mna = round_trip(&mna);
    assert_eq!(mna.max_quote_amount(), Some(I128X18::from_raw(10)));
    assert_eq!(mna.max_nlp_amount(), Some(I128X18::from_raw(20)));

    let locked: NlpLockedBalances = serde_json::from_str(
      r#"{"balance_locked":{"product_id":11,"balance":{"amount":"5"}},"balance_unlocked":{"product_id":11,"balance":{"amount":"6"}},"locked_balances":[{"balance":{"product_id":11,"balance":{"amount":"5"}},"unlocked_at":"100"}]}"#,
    )
    .unwrap();
    let locked = round_trip(&locked);
    assert_eq!(locked.balance_locked().balance().amount().raw(), 5);
    assert_eq!(locked.balance_unlocked().balance().amount().raw(), 6);
    assert_eq!(locked.locked_balances().len(), 1);

    let fees: FeeRates = serde_json::from_str(
      r#"{"taker_fee_rates_x18":["1"],"maker_fee_rates_x18":["0"],"liquidation_sequencer_fee":"2","health_check_sequencer_fee":"3","taker_sequencer_fee":"4","withdraw_sequencer_fees":["5"],"fee_tier":1}"#,
    )
    .unwrap();
    let fees = round_trip(&fees);
    assert_eq!(fees.taker_fee_rates_x18().len(), 1);
    assert_eq!(fees.maker_fee_rates_x18().len(), 1);
    assert_eq!(fees.liquidation_sequencer_fee().raw(), 2);
    assert_eq!(fees.health_check_sequencer_fee().raw(), 3);
    assert_eq!(fees.taker_sequencer_fee().raw(), 4);
    assert_eq!(fees.withdraw_sequencer_fees().len(), 1);
    assert_eq!(fees.fee_tier(), Some(1));

    let _ = round_trip(&DynamicFeeQuote::new(
      I128X18::ZERO,
      I128X18::ONE,
      I128X18::ZERO,
    ));
    let hg = round_trip(&HealthGroup::new(ProductId::new(1), ProductId::new(2)));
    assert_eq!(hg.spot_product_id(), ProductId::new(1));
    let hgs: HealthGroups = serde_json::from_str(r#"{"health_groups":[[1,2]]}"#).unwrap();
    let _ = round_trip(&hgs);
    let _ = round_trip(&LinkedSigner::new(EvmAddress::MAINNET_ENDPOINT));
    let os: OrderSigners =
      serde_json::from_str(&format!(r#"{{"order_signers":["{ADDR_HEX}"]}}"#)).unwrap();
    let os = round_trip(&os);
    assert_eq!(os.order_signers().len(), 1);
    let _ = round_trip(&Insurance::new(I128X18::ONE));

    // ALL 25 GatewayQuery variants round-trip.
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);
    let digest = OrderDigest::from_hex(DIGEST_HEX).unwrap();
    let queries = [
      GatewayQuery::Status,
      GatewayQuery::Contracts,
      GatewayQuery::Nonces(NoncesQuery::new(EvmAddress::MAINNET_ENDPOINT)),
      GatewayQuery::Symbols(SymbolsQuery::default().with_product_type(ProductType::Perp)),
      GatewayQuery::AllProducts,
      GatewayQuery::EdgeAllProducts,
      GatewayQuery::MarketLiquidity(MarketLiquidityQuery::new(pid, 10)),
      GatewayQuery::MarketPrice(MarketPriceQuery::new(pid)),
      GatewayQuery::MarketPrices(MarketPricesQuery::new(ThinVec::from_slice(&[pid]))),
      GatewayQuery::Order(OrderQuery::new(pid, digest)),
      GatewayQuery::Orders(OrdersQuery::new(sub).with_product_ids(ThinVec::from_slice(&[pid]))),
      GatewayQuery::SubaccountInfo(SubaccountInfoQuery::new(sub)),
      GatewayQuery::IsolatedPositions(IsolatedPositionsQuery::new(sub)),
      GatewayQuery::MaxOrderSize(MaxOrderSizeQuery::new(
        sub,
        pid,
        I128X18::ONE,
        PositionDirection::Long,
      )),
      GatewayQuery::MaxWithdrawable(MaxWithdrawableQuery::new(sub, ProductId::QUOTE)),
      GatewayQuery::MaxNlpMintable(MaxNlpQuery::new(sub)),
      GatewayQuery::MaxNlpBurnable(MaxNlpQuery::new(sub)),
      GatewayQuery::NlpPoolInfo,
      GatewayQuery::NlpLockedBalances(NlpLockedBalancesQuery::new(sub)),
      GatewayQuery::FeeRates(FeeRatesQuery::new(sub)),
      GatewayQuery::DynamicFeeQuote(DynamicFeeQuoteQuery::withdrawal(sub, ProductId::QUOTE)),
      GatewayQuery::HealthGroups,
      GatewayQuery::LinkedSigner(LinkedSignerQuery::new(sub)),
      GatewayQuery::OrderSigners(OrderSignersQuery::new(sub)),
      GatewayQuery::Insurance,
    ];
    for q in &queries {
      let _ = round_trip(q);
    }
  }

  #[test]
  fn gateway_execute_and_v2_models_full_coverage() {
    let addr = EvmAddress::MAINNET_ENDPOINT;
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);
    let digest = OrderDigest::from_hex(DIGEST_HEX).unwrap();
    let nonce = OrderNonce::new(42);
    let sig = SignatureHex::from_static(SIG_HEX);
    let order = Order::new(
      sub,
      I128X18::from_whole(50_000),
      I128X18::ONE,
      TimestampSec::new(1_800_000_000),
      nonce,
      OrderAppendix::DEFAULT_V1,
    );
    let place = PlaceOrderExecute::new(pid, order, sig.clone())
      .with_id(1)
      .with_spot_leverage(true)
      .with_borrow_margin(false);
    let cancel_tx = Cancellation::new(
      sub,
      ThinVec::from_slice(&[pid]),
      ThinVec::from_slice(&[digest]),
      nonce,
    );
    let cancel_exec = CancelOrdersExecute::new(cancel_tx.clone(), sig.clone());
    let cancel_prod_exec = CancelProductOrdersExecute::new(
      CancellationProducts::new(sub, ThinVec::from_slice(&[pid]), nonce),
      sig.clone(),
    )
    .with_digest(digest);
    let add_os = AddOrderSignerExecute::new(AddOrderSigner::new(sub, addr, 9), sig.clone());
    let del_os = DeleteOrderSignerExecute::new(DeleteOrderSigner::new(sub, addr, 10), sig.clone());

    let executes = [
      GatewayExecute::PlaceOrder(Box::new(place.clone())),
      GatewayExecute::PlaceOrders(
        PlaceOrdersExecute::new(ThinVec::from_slice(core::slice::from_ref(&place)))
          .with_stop_on_failure(true),
      ),
      GatewayExecute::CancelOrders(cancel_exec),
      GatewayExecute::CancelProductOrders(cancel_prod_exec),
      GatewayExecute::CancelAndPlace(Box::new(CancelAndPlaceExecute::new(
        cancel_tx,
        sig.clone(),
        place,
      ))),
      GatewayExecute::WithdrawCollateral(
        WithdrawCollateralExecute::new(
          WithdrawCollateral::new(
            sub,
            ProductId::QUOTE,
            TokenAmount::from_raw(1_000_000_000_000_000_000),
            1,
          ),
          sig.clone(),
        )
        .with_spot_leverage(true)
        .with_sequencer_risk_check(true),
      ),
      GatewayExecute::WithdrawCollateralV2(
        WithdrawCollateralV2Execute::new(
          WithdrawCollateralV2::new(
            sub,
            ProductId::QUOTE,
            TokenAmount::from_raw(1_000_000_000_000_000_000),
            2,
            EvmAddress::ZERO,
          ),
          sig.clone(),
        )
        .with_max_fee_x18(U128X18::ONE)
        .with_spot_leverage(false),
      ),
      GatewayExecute::TransferQuote(TransferQuoteExecute::new(
        TransferQuote::new(sub, sub, U128X18::ONE, 3),
        sig.clone(),
      )),
      GatewayExecute::TransferQuoteV2(TransferQuoteV2Execute::new(
        TransferQuoteV2::new(sub, sub, U128X18::ONE, 4),
        sig.clone(),
        U128X18::ONE,
      )),
      GatewayExecute::LiquidateSubaccount(Box::new(LiquidateSubaccountExecute::new(
        LiquidateSubaccount::new(sub, sub, pid, false, I128X18::ONE, 5),
        sig.clone(),
      ))),
      GatewayExecute::MintNlp(
        MintNlpExecute::new(MintNlp::new(sub, U128X18::ONE, 6), sig.clone())
          .with_spot_leverage(true),
      ),
      GatewayExecute::BurnNlp(BurnNlpExecute::new(
        BurnNlp::new(sub, U128X18::ONE, 7),
        sig.clone(),
      )),
      GatewayExecute::LinkSigner(LinkSignerExecute::new(LinkSigner::new(sub, sub, 8), sig)),
      GatewayExecute::AddOrderSigner(add_os.clone()),
      GatewayExecute::DeleteOrderSigner(del_os.clone()),
    ];
    for exec in &executes {
      let _ = round_trip(exec);
    }
    let _ = round_trip(&OrderSignerExecute::AddOrderSigner(add_os));
    let _ = round_trip(&OrderSignerExecute::DeleteOrderSigner(del_os));
    let _ = round_trip(&PlaceOrderResponse::new(digest));
    let cancel_resp: CancelOrdersResponse =
      serde_json::from_str(r#"{"cancelled_orders":[]}"#).unwrap();
    let cancel_resp = round_trip(&cancel_resp);
    assert!(cancel_resp.cancelled_orders().is_empty());

    // Gateway v2 models (all 5 structs + every getter + round-trip).
    let asset: V2Asset = serde_json::from_str(
      r#"{"product_id":0,"ticker_id":"USDT0","symbol":"USDT0","name":"Tether","market_type":"spot","taker_fee":"0.0003","maker_fee":"0.0001","can_withdraw":true,"can_deposit":true}"#,
    )
    .unwrap();
    let asset = round_trip(&asset);
    assert_eq!(asset.product_id(), ProductId::QUOTE);
    assert_eq!(asset.ticker_id().unwrap().as_str(), "USDT0");
    assert_eq!(asset.symbol().as_str(), "USDT0");
    assert_eq!(asset.name(), "Tether");
    assert_eq!(asset.market_type(), Some(ProductType::Spot));
    assert_eq!(asset.taker_fee().unwrap().to_string(), "0.0003");
    assert_eq!(asset.maker_fee().unwrap().to_string(), "0.0001");
    assert!(asset.can_withdraw());
    assert!(asset.can_deposit());

    let ob: V2OrderBook = serde_json::from_str(
      r#"{"ticker_id":"BTC-PERP_USDT0","bids":[["50000","1"]],"asks":[["50001","2"]],"timestamp":1700000000123}"#,
    )
    .unwrap();
    let ob = round_trip(&ob);
    assert_eq!(ob.ticker_id().as_str(), "BTC-PERP_USDT0");
    assert_eq!(ob.bids().len(), 1);
    assert_eq!(ob.asks().len(), 1);
    assert_eq!(ob.timestamp(), TimestampMs::new(1_700_000_000_123));

    let ticker: V2Ticker = serde_json::from_str(
      r#"{"ticker_id":"BTC-PERP_USDT0","base_currency":"BTC","quote_currency":"USDT0","last_price":"50000","base_volume":"100","quote_volume":"5000000","price_change_percent_24h":"1.5","bid":"49999","ask":"50001","high":"51000","low":"49000"}"#,
    )
    .unwrap();
    let ticker = round_trip(&ticker);
    assert_eq!(ticker.ticker_id().as_str(), "BTC-PERP_USDT0");
    assert_eq!(ticker.base_currency().as_str(), "BTC");
    assert_eq!(ticker.quote_currency().as_str(), "USDT0");
    assert_eq!(ticker.last_price(), Decimal::from(50_000_u32));
    assert_eq!(ticker.base_volume(), Decimal::from(100_u32));
    assert_eq!(ticker.quote_volume(), Decimal::from(5_000_000_u32));
    assert_eq!(ticker.price_change_percent_24h().to_string(), "1.5");
    assert_eq!(ticker.bid(), Some(Decimal::from(49_999_u32)));
    assert_eq!(ticker.ask(), Some(Decimal::from(50_001_u32)));
    assert_eq!(ticker.high(), Some(Decimal::from(51_000_u32)));
    assert_eq!(ticker.low(), Some(Decimal::from(49_000_u32)));

    let trade: V2Trade = serde_json::from_str(
      r#"{"product_id":2,"ticker_id":"BTC-PERP_USDT0","trade_id":"999","price":"50000","base_filled":"1","quote_filled":"50000","timestamp":"1700000000","trade_type":"sell"}"#,
    )
    .unwrap();
    let trade = round_trip(&trade);
    assert_eq!(trade.product_id(), Some(ProductId::new(2)));
    assert_eq!(trade.ticker_id().as_str(), "BTC-PERP_USDT0");
    assert_eq!(trade.trade_id(), 999);
    assert_eq!(trade.price(), Decimal::from(50_000_u32));
    assert_eq!(trade.base_filled(), Decimal::ONE);
    assert_eq!(trade.quote_filled(), Decimal::from(50_000_u32));
    assert_eq!(trade.timestamp(), TimestampSec::new(1_700_000_000));
    assert_eq!(trade.trade_type(), OrderSide::Sell);

    let contract: V2Contract = serde_json::from_str(
      r#"{"ticker_id":"BTC-PERP_USDT0","base_currency":"BTC","quote_currency":"USDT0","product_id":2,"last_price":"50000","base_volume":"100","quote_volume":"5000000","product_type":"perp","contract_price":"50000","contract_price_currency":"USDT0","open_interest":"50","open_interest_usd":"2500000","index_price":"49999","mark_price":"50000","funding_rate":"0.0001","next_funding_rate_timestamp":"1700003600","price_change_percent_24h":"2.0"}"#,
    )
    .unwrap();
    let contract = round_trip(&contract);
    assert_eq!(contract.ticker_id().as_str(), "BTC-PERP_USDT0");
    assert_eq!(contract.base_currency().as_str(), "BTC");
    assert_eq!(contract.quote_currency().as_str(), "USDT0");
    assert_eq!(contract.product_id(), ProductId::new(2));
    assert_eq!(contract.last_price(), Decimal::from(50_000_u32));
    assert_eq!(contract.base_volume(), Decimal::from(100_u32));
    assert_eq!(contract.quote_volume(), Decimal::from(5_000_000_u32));
    assert_eq!(contract.product_type(), ProductType::Perp);
    assert_eq!(contract.contract_price(), Decimal::from(50_000_u32));
    assert_eq!(contract.contract_price_currency().as_str(), "USDT0");
    assert_eq!(contract.open_interest(), Decimal::from(50_u32));
    assert_eq!(contract.open_interest_usd(), Decimal::from(2_500_000_u32));
    assert_eq!(contract.index_price(), Decimal::from(49_999_u32));
    assert_eq!(contract.mark_price(), Decimal::from(50_000_u32));
    assert_eq!(contract.funding_rate().to_string(), "0.0001");
    assert_eq!(
      contract.next_funding_rate_timestamp(),
      TimestampSec::new(1_700_003_600)
    );
    assert_eq!(contract.price_change_percent_24h().to_string(), "2.0");
  }

  #[test]
  fn archive_models_full_coverage() {
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);
    let digest = OrderDigest::from_hex(DIGEST_HEX).unwrap();
    let tx_hash = TxHash::from_hex(TX_HEX).unwrap();

    // CandlesticksResponse & Candlestick.
    let candles: CandlesticksResponse = serde_json::from_str(
      r#"{"candlesticks":[{"product_id":2,"granularity":60,"submission_idx":"10","timestamp":"1700000000","open_x18":"1","high_x18":"3","low_x18":"1","close_x18":"2","volume":"100"}]}"#,
    )
    .unwrap();
    let candles = round_trip(&candles);
    let c = &candles.candlesticks()[0];
    assert_eq!(c.product_id(), pid);
    assert_eq!(c.granularity(), CandlestickGranularity::OneMinute);
    assert_eq!(c.submission_idx(), 10);
    assert_eq!(c.timestamp(), TimestampSec::new(1_700_000_000));
    assert_eq!(c.open_x18().raw(), 1);
    assert_eq!(c.high_x18().raw(), 3);
    assert_eq!(c.low_x18().raw(), 1);
    assert_eq!(c.close_x18().raw(), 2);
    assert_eq!(c.volume().raw(), 100);

    // MatchesResponse, MatchEvent, IndexedTx.
    let matches: MatchesResponse = serde_json::from_str(&format!(
      r#"{{
        "matches":[{{
          "digest":"{DIGEST_HEX}",
          "order":{{"sender":"{SUB_HEX}","priceX18":"10","amount":"5","expiration":"999","nonce":"1","appendix":"1"}},
          "base_filled":"5",
          "quote_filled":"50",
          "fee":"1",
          "sequencer_fee":"1",
          "cumulative_fee":"1",
          "cumulative_base_filled":"5",
          "cumulative_quote_filled":"50",
          "submission_idx":"11",
          "realized_pnl":"2",
          "builder_fee":"1",
          "isolated":false,
          "timestamp":"1700000000"
        }}],
        "txs":[{{"submission_idx":"11","timestamp":"1700000000","tx_type":"place_order"}}]
      }}"#
    ))
    .unwrap();
    let matches = round_trip(&matches);
    let m = &matches.matches()[0];
    assert_eq!(m.digest(), digest);
    assert_eq!(m.order().sender(), sub);
    assert_eq!(m.base_filled().raw(), 5);
    assert_eq!(m.quote_filled().raw(), 50);
    assert_eq!(m.fee().raw(), 1);
    assert_eq!(m.sequencer_fee().raw(), 1);
    assert_eq!(m.cumulative_fee().raw(), 1);
    assert_eq!(m.cumulative_base_filled().raw(), 5);
    assert_eq!(m.cumulative_quote_filled().raw(), 50);
    assert_eq!(m.submission_idx(), 11);
    assert_eq!(m.realized_pnl(), Some(I128X18::from_raw(2)));
    assert_eq!(m.builder_fee(), Some(I128X18::from_raw(1)));
    assert_eq!(m.isolated(), Some(false));
    assert_eq!(m.timestamp(), Some(TimestampSec::new(1_700_000_000)));
    let itx = &matches.txs()[0];
    assert_eq!(itx.submission_idx(), 11);
    assert_eq!(itx.timestamp(), TimestampSec::new(1_700_000_000));
    assert_eq!(itx.tx_type(), Some(&TxType::PlaceOrder));

    // HistoricalOrdersResponse & HistoricalOrder.
    let hist_orders: HistoricalOrdersResponse = serde_json::from_str(&format!(
      r#"{{"orders":[{{"digest":"{DIGEST_HEX}","subaccount":"{SUB_HEX}","product_id":2,"submission_idx":"12","amount":"5","price_x18":"10","base_filled":"5","quote_filled":"50","fee":"1","realized_pnl":"0","expiration":"999","nonce":"1","appendix":"1","isolated":false,"timestamp":"1700000000"}}]}}"#
    ))
    .unwrap();
    let hist_orders = round_trip(&hist_orders);
    let ho = &hist_orders.orders()[0];
    assert_eq!(ho.digest(), digest);
    assert_eq!(ho.subaccount(), sub);
    assert_eq!(ho.product_id(), pid);
    assert_eq!(ho.submission_idx(), 12);
    assert_eq!(ho.amount().raw(), 5);
    assert_eq!(ho.price_x18().raw(), 10);
    assert_eq!(ho.base_filled().raw(), 5);
    assert_eq!(ho.quote_filled().raw(), 50);
    assert_eq!(ho.fee().raw(), 1);
    assert_eq!(ho.realized_pnl().raw(), 0);
    assert_eq!(ho.expiration(), TimestampSec::new(999));
    assert_eq!(ho.nonce(), OrderNonce::new(1));
    assert_eq!(ho.appendix(), Some(OrderAppendix::DEFAULT_V1));
    assert_eq!(ho.isolated(), Some(false));
    assert_eq!(ho.timestamp(), Some(TimestampSec::new(1_700_000_000)));

    // EventsResponse, SubaccountEvent, SubaccountSnapshot.
    let ev_json = format!(
      r#"{{"subaccount":"{SUB_HEX}","product_id":2,"submission_idx":"13","event_type":"match_orders","isolated":true,"net_funding_unrealized":"1","net_funding_cumulative":"2","net_interest_unrealized":"3","net_interest_cumulative":"4","timestamp":"1700000000"}}"#
    );
    let events: EventsResponse = serde_json::from_str(&format!(
      r#"{{"events":[{ev_json}],"txs":[{{"submission_idx":"13","timestamp":"1700000000"}}]}}"#
    ))
    .unwrap();
    let events = round_trip(&events);
    let ev = &events.events()[0];
    assert_eq!(ev.subaccount(), sub);
    assert_eq!(ev.product_id(), pid);
    assert_eq!(ev.submission_idx(), 13);
    assert_eq!(ev.event_type(), "match_orders");
    assert_eq!(ev.isolated(), Some(true));
    assert_eq!(ev.net_funding_unrealized(), Some(I128X18::from_raw(1)));
    assert_eq!(ev.net_funding_cumulative(), Some(I128X18::from_raw(2)));
    assert_eq!(ev.net_interest_unrealized(), Some(I128X18::from_raw(3)));
    assert_eq!(ev.net_interest_cumulative(), Some(I128X18::from_raw(4)));
    assert_eq!(ev.timestamp(), Some(TimestampSec::new(1_700_000_000)));
    assert_eq!(events.txs().len(), 1);

    let sub_snap: SubaccountSnapshot = serde_json::from_str(&format!(
      r#"{{"subaccount":"{SUB_HEX}","timestamp":"1700000000","submission_idx":"13","events":[{ev_json}]}}"#
    ))
    .unwrap();
    let sub_snap = round_trip(&sub_snap);
    assert_eq!(sub_snap.subaccount(), sub);
    assert_eq!(sub_snap.timestamp(), TimestampSec::new(1_700_000_000));
    assert_eq!(sub_snap.submission_idx(), 13);
    assert_eq!(sub_snap.events().len(), 1);

    // Funding, interest, oracle, perp, product/market/nlp snapshots, portfolio, signers, liquidation, backlog, signatures.
    let _ = round_trip(&FundingRate::new(pid, I128X18::ONE, TimestampSec::new(10)));
    let frh: FundingRateHistory =
      serde_json::from_str(r#"{"2":{"product_id":2,"funding_rate_x18":"10","update_time":"100"}}"#)
        .unwrap();
    let frh = round_trip(&frh);
    assert_eq!(frh.funding_rates().len(), 1);

    let iaf: InterestAndFunding = serde_json::from_str(
      r#"{"product_id":2,"interest_payment_x18":"1","funding_payment_x18":"-2","timestamp":"100"}"#,
    )
    .unwrap();
    let iaf = round_trip(&iaf);
    assert_eq!(iaf.product_id(), pid);
    assert_eq!(iaf.interest_payment_x18().raw(), 1);
    assert_eq!(iaf.funding_payment_x18().raw(), -2);
    assert_eq!(iaf.timestamp(), TimestampSec::new(100));

    let _ = round_trip(&OraclePrice::new(pid, I128X18::ONE, TimestampSec::new(10)));
    let opr: OraclePricesResponse = serde_json::from_str(
      r#"{"prices":[{"product_id":2,"oracle_price_x18":"10","update_time":"100"}]}"#,
    )
    .unwrap();
    assert_eq!(round_trip(&opr).prices().len(), 1);
    let _ = round_trip(&PerpPrice::new(
      pid,
      I128X18::ONE,
      I128X18::from_whole(2),
      TimestampSec::new(10),
    ));
    let ppr: PerpPricesResponse = serde_json::from_str(
      r#"{"2":{"product_id":2,"index_price_x18":"10","mark_price_x18":"11","update_time":"100"}}"#,
    )
    .unwrap();
    assert_eq!(round_trip(&ppr).perp_prices().len(), 1);

    let ps: ProductSnapshot = serde_json::from_str(
      r#"{"product_id":2,"submission_idx":"14","oracle_price_x18":"10","open_interest":"20","cumulative_funding_long_x18":"1","cumulative_funding_short_x18":"-1","total_deposits_normalized":"30","total_borrows_normalized":"5"}"#,
    )
    .unwrap();
    let ps = round_trip(&ps);
    assert_eq!(ps.product_id(), pid);
    assert_eq!(ps.submission_idx(), 14);
    assert_eq!(ps.oracle_price_x18().raw(), 10);
    assert_eq!(ps.open_interest(), Some(I128X18::from_raw(20)));
    assert_eq!(ps.cumulative_funding_long_x18(), Some(I128X18::from_raw(1)));
    assert_eq!(
      ps.cumulative_funding_short_x18(),
      Some(I128X18::from_raw(-1))
    );
    assert_eq!(ps.total_deposits_normalized(), Some(I128X18::from_raw(30)));
    assert_eq!(ps.total_borrows_normalized(), Some(I128X18::from_raw(5)));

    let ms: MarketSnapshot = serde_json::from_str(
      r#"{"timestamp":100,"cumulative_users":"10","daily_active_users":5,"tvl":"99","cumulative_volumes":{"2":"1"},"open_interests":{"2":"2"},"funding_rates":{"2":"3"},"oracle_prices":{"2":"4"}}"#,
    )
    .unwrap();
    let ms = round_trip(&ms);
    assert_eq!(ms.timestamp(), TimestampSec::new(100));
    assert_eq!(ms.cumulative_users(), 10);
    assert_eq!(ms.daily_active_users(), 5);
    assert_eq!(ms.tvl().raw(), 99);
    assert_eq!(ms.cumulative_volumes().len(), 1);
    assert_eq!(ms.open_interests().len(), 1);
    assert_eq!(ms.funding_rates().len(), 1);
    assert_eq!(ms.oracle_prices().len(), 1);
    let msr: MarketSnapshotsResponse = serde_json::from_str(r#"{"snapshots":[]}"#).unwrap();
    assert!(round_trip(&msr).snapshots().is_empty());

    let _ = round_trip(&MarketNetFees::new(
      pid,
      I128X18::ONE,
      TimestampSec::new(10),
    ));

    let port: PortfolioResponse = serde_json::from_str(
      r#"[["day",{"accountValueHistory":[["100","123.45"]],"pnlHistory":[["100","5"]],"volumeHistory":[["100","1000"]],"tradeSizeHistory":[["100","10"]],"marketCountHistory":[["100","2"]]}]]"#,
    )
    .unwrap();
    let port = round_trip(&port);
    assert_eq!(port.periods().len(), 1);
    assert!(port.periods()[0].period().is_day());
    assert_eq!(
      port.periods()[0].timeframe().market_count_history()[0].count(),
      2
    );

    let nlp_snaps: NlpSnapshotsResponse = serde_json::from_str(
      r#"{"snapshots":[{"submission_idx":"50","timestamp":"100","cumulative_volume":"1","cumulative_trades":"2","cumulative_mint_quote":"3","cumulative_burn_quote":"4","cumulative_pnl":"5","tvl":"6","oracle_price_x18":"7","depositors":8}]}"#,
    )
    .unwrap();
    let nlp_snaps = round_trip(&nlp_snaps);
    let ns = &nlp_snaps.snapshots()[0];
    assert_eq!(ns.submission_idx(), 50);
    assert_eq!(ns.timestamp(), TimestampSec::new(100));
    assert_eq!(ns.cumulative_volume().raw(), 1);
    assert_eq!(ns.cumulative_trades(), 2);
    assert_eq!(ns.cumulative_mint_quote().raw(), 3);
    assert_eq!(ns.cumulative_burn_quote().raw(), 4);
    assert_eq!(ns.cumulative_pnl().raw(), 5);
    assert_eq!(ns.tvl().raw(), 6);
    assert_eq!(ns.oracle_price_x18().raw(), 7);
    assert_eq!(ns.depositors(), 8);

    let pay: NlpPayment = serde_json::from_str(
      r#"{"product_id":2,"submission_idx":"51","timestamp":"100","payment_amount_x18":"-5"}"#,
    )
    .unwrap();
    let pay = round_trip(&pay);
    assert_eq!(pay.product_id(), pid);
    assert_eq!(pay.submission_idx(), 51);
    assert_eq!(pay.timestamp(), TimestampSec::new(100));
    assert_eq!(pay.payment_amount_x18().raw(), -5);

    let lse: LinkedSignerEvent = serde_json::from_str(&format!(
      r#"{{"subaccount":"{SUB_HEX}","signer":"{ADDR_HEX}","submission_idx":"52","timestamp":"100"}}"#
    ))
    .unwrap();
    let lse = round_trip(&lse);
    assert_eq!(lse.subaccount(), sub);
    assert_eq!(lse.signer(), EvmAddress::MAINNET_ENDPOINT);
    assert_eq!(lse.submission_idx(), 52);
    assert_eq!(lse.timestamp(), TimestampSec::new(100));

    let ose: OrderSignerEvent = serde_json::from_str(&format!(
      r#"{{"subaccount":"{SUB_HEX}","signer":"{ADDR_HEX}","added":true,"submission_idx":"53","timestamp":"100"}}"#
    ))
    .unwrap();
    let ose = round_trip(&ose);
    assert_eq!(ose.subaccount(), sub);
    assert_eq!(ose.signer(), EvmAddress::MAINNET_ENDPOINT);
    assert!(ose.added());
    assert_eq!(ose.submission_idx(), 53);
    assert_eq!(ose.timestamp(), TimestampSec::new(100));

    let isi: IsolatedSubaccountInfo = serde_json::from_str(&format!(
      r#"{{"subaccount":"{SUB_HEX}","parent_subaccount":"{SUB_HEX}","product_id":2,"created_at":"100"}}"#
    ))
    .unwrap();
    let isi = round_trip(&isi);
    assert_eq!(isi.subaccount(), sub);
    assert_eq!(isi.parent_subaccount(), sub);
    assert_eq!(isi.product_id(), pid);
    assert_eq!(isi.created_at(), TimestampSec::new(100));
    let isr: IsolatedSubaccountsResponse =
      serde_json::from_str(r#"{"isolated_subaccounts":[]}"#).unwrap();
    assert!(round_trip(&isr).isolated_subaccounts().is_empty());

    let lfe: LiquidationFeedEntry = serde_json::from_str(&format!(
      r#"{{"liquidatee":"{SUB_HEX}","liquidator":"{SUB_HEX}","product_id":2,"amount":"-1","price_x18":"10","submission_idx":"54","timestamp":"100"}}"#
    ))
    .unwrap();
    let lfe = round_trip(&lfe);
    assert_eq!(lfe.liquidatee(), sub);
    assert_eq!(lfe.liquidator(), sub);
    assert_eq!(lfe.product_id(), pid);
    assert_eq!(lfe.amount().raw(), -1);
    assert_eq!(lfe.price_x18().raw(), 10);
    assert_eq!(lfe.submission_idx(), 54);
    assert_eq!(lfe.timestamp(), TimestampSec::new(100));

    let sb: SequencerBacklog = serde_json::from_str(
      r#"{"total_txs":100,"total_submissions":"95","backlog_size":5,"updated_at":"100"}"#,
    )
    .unwrap();
    let sb = round_trip(&sb);
    assert_eq!(
      (
        sb.total_txs(),
        sb.total_submissions(),
        sb.backlog_size(),
        sb.updated_at()
      ),
      (100, 95, 5, TimestampSec::new(100))
    );

    let _ = round_trip(&DirectDepositAddress::new(EvmAddress::MAINNET_ENDPOINT));
    let _ = round_trip(&QuotePrice::new(I128X18::ONE));

    let tsr: TxSignatureRecord = serde_json::from_str(&format!(
      r#"{{"submission_idx":"55","digest":"{DIGEST_HEX}","signature":"{SIG_HEX}","tx_hash":"{TX_HEX}"}}"#
    ))
    .unwrap();
    let tsr = round_trip(&tsr);
    assert_eq!(tsr.submission_idx(), 55);
    assert_eq!(tsr.digest(), digest);
    assert_eq!(tsr.signature().as_str(), SIG_HEX);
    assert_eq!(tsr.tx_hash(), Some(tx_hash));

    let fws: FastWithdrawalSignature = serde_json::from_str(&format!(
      r#"{{"idx":"56","tx":"withdraw","tx_bytes":"0xdeadbeef","signatures":["{SIG_HEX}"]}}"#
    ))
    .unwrap();
    let fws = round_trip(&fws);
    assert_eq!(fws.idx(), 56);
    assert_eq!(fws.tx(), "withdraw");
    assert_eq!(fws.tx_bytes(), "0xdeadbeef");
    assert_eq!(fws.signatures().len(), 1);

    // ALL 15 ArchiveQuery variants round-trip.
    let aqs = [
      ArchiveQuery::Candlesticks(
        CandlesticksQuery::new(pid, CandlestickGranularity::OneHour).with_limit(10),
      ),
      ArchiveQuery::EdgeCandlesticks(CandlesticksQuery::new(
        pid,
        CandlestickGranularity::OneMinute,
      )),
      ArchiveQuery::Orders(HistoricalOrdersQuery::default().with_idx(10)),
      ArchiveQuery::Matches(MatchesQuery::default().with_idx(11)),
      ArchiveQuery::Events(
        EventsQuery::default()
          .with_event_types(ThinVec::from_slice(&[Utf8Bytes::from_static("x")]))
          .with_limit(EventsLimit::Txs(5)),
      ),
      ArchiveQuery::FundingRate(ArchiveProductQuery::new(pid)),
      ArchiveQuery::FundingRates(ArchiveProductsQuery::new(ThinVec::from_slice(&[pid]))),
      ArchiveQuery::OraclePrice(ArchiveProductsQuery::new(ThinVec::from_slice(&[pid]))),
      ArchiveQuery::PerpPrices(ArchiveProductsQuery::new(ThinVec::from_slice(&[pid]))),
      ArchiveQuery::MarketSnapshots(MarketSnapshotsQuery::new(
        ArchiveSnapshotsQuery::new(3_600).with_count(5),
      )),
      ArchiveQuery::NlpSnapshots(ArchiveSnapshotsQuery::new(3_600).with_count(5)),
      ArchiveQuery::Portfolio(ArchiveSubaccountQuery::new(sub)),
      ArchiveQuery::IsolatedSubaccounts(ArchiveSubaccountQuery::new(sub)),
      ArchiveQuery::QuotePrice(Empty),
      ArchiveQuery::SequencerBacklog(Empty),
    ];
    for q in &aqs {
      let _ = round_trip(q);
    }
  }

  #[test]
  fn trigger_and_rewards_models_full_coverage() {
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);
    let digest = OrderDigest::from_hex(DIGEST_HEX).unwrap();
    let nonce = OrderNonce::new(7);
    let sig = SignatureHex::from_static(SIG_HEX);
    let order = Order::new(
      sub,
      I128X18::from_whole(45_000),
      I128X18::NEG_ONE,
      TimestampSec::new(1_800_000_000),
      nonce,
      OrderAppendix::DEFAULT_V1,
    );

    // All price requirements and the time trigger.
    let criteria = [
      TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
        PriceRequirement::OraclePriceAbove(I128X18::from_whole(50_000)),
      )),
      TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
        PriceRequirement::OraclePriceBelow(I128X18::from_whole(40_000)),
      )),
      TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(PriceRequirement::LastPriceAbove(
        I128X18::from_whole(51_000),
      ))),
      TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(PriceRequirement::LastPriceBelow(
        I128X18::from_whole(39_000),
      ))),
      TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(PriceRequirement::MidPriceAbove(
        I128X18::from_whole(52_000),
      ))),
      TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(PriceRequirement::MidPriceBelow(
        I128X18::from_whole(38_000),
      ))),
      TriggerCriteria::TimeTrigger(
        TimeTriggerCriteria::new(60).with_amounts(ThinVec::from_slice(&[I128X18::ONE])),
      ),
    ];
    for c in &criteria {
      let _ = round_trip(c);
    }

    // All 4 TriggerExecute variants.
    let dep = TriggerDependency::new(digest, false);
    let t_execs = [
      TriggerExecute::PlaceOrder(Box::new(
        PlaceTriggerOrderExecute::new(
          pid,
          order,
          TriggerCriteria::PriceTrigger(
            PriceTriggerCriteria::new(PriceRequirement::OraclePriceAbove(I128X18::ONE))
              .with_dependency(dep),
          ),
          sig.clone(),
        )
        .with_digest(digest),
      )),
      TriggerExecute::CancelOrders(CancelOrdersExecute::new(
        Cancellation::new(
          sub,
          ThinVec::from_slice(&[pid]),
          ThinVec::from_slice(&[digest]),
          nonce,
        ),
        sig.clone(),
      )),
      TriggerExecute::CancelProductOrders(CancelProductOrdersExecute::new(
        CancellationProducts::new(sub, ThinVec::from_slice(&[pid]), nonce),
        sig.clone(),
      )),
      TriggerExecute::UpdateDependency(UpdateDependencyExecute::new(
        DependencyUpdate::new(sub, digest, OrderDigest::new([0x22; 32]), nonce),
        sig.clone(),
      )),
    ];
    for te in &t_execs {
      let _ = round_trip(te);
    }

    let _ = round_trip(
      &ListTriggerOrdersQuery::new(
        ListTriggerOrdersTx::new(sub, TimestampMs::new(1_700_000_000_000)),
        sig,
      )
      .with_limit(10),
    );
    let _ = round_trip(&ListTwapExecutionsQuery::new(digest));

    let ltor: ListTriggerOrdersResponse = serde_json::from_str(&format!(
      r#"{{
        "orders":[{{
          "order":{{
            "product_id":2,
            "order":{{"sender":"{SUB_HEX}","priceX18":"45000","amount":"-1","expiration":"999","nonce":"7","appendix":"1"}},
            "trigger":{{"price_trigger":{{"price_requirement":{{"oracle_price_above":"50000"}}}}}},
            "digest":"{DIGEST_HEX}",
            "signature":"{SIG_HEX}",
            "dependency":{{"digest":"{DIGEST_HEX}","on_partial_fill":true}}
          }},
          "status":"waiting_price",
          "updated_at":1700000000000
        }}]
      }}"#
    ))
    .unwrap();
    let ltor = round_trip(&ltor);
    let info = &ltor.orders()[0];
    assert_eq!(info.status().name(), Some("waiting_price"));
    assert_eq!(info.updated_at(), Some(TimestampMs::new(1_700_000_000_000)));
    let inner = info.order();
    assert_eq!(inner.product_id(), pid);
    assert_eq!(inner.order().sender(), sub);
    assert!(inner.trigger().is_price_trigger());
    assert_eq!(inner.digest(), digest);
    assert_eq!(inner.signature().as_str(), SIG_HEX);
    assert!(inner.dependency().unwrap().on_partial_fill());

    let lter: ListTwapExecutionsResponse = serde_json::from_str(&format!(
      r#"{{"executions":[{{"execution_id":"1","digest":"{DIGEST_HEX}","executed_time":"1700000000","status":"triggered","filled_amount":"10","error":"none"}}]}}"#
    ))
    .unwrap();
    let lter = round_trip(&lter);
    let ex = &lter.executions()[0];
    assert_eq!(ex.execution_id(), 1);
    assert_eq!(ex.digest(), digest);
    assert_eq!(ex.executed_time(), TimestampSec::new(1_700_000_000));
    assert_eq!(ex.status(), &TriggerOrderStatus::Triggered);
    assert_eq!(ex.filled_amount(), Some(I128X18::from_raw(10)));
    assert_eq!(ex.error(), Some("none"));

    // Rewards models: RewardsSummary, PointsLeaderboardResponse, XStockMetadata, RewardsResponse.
    let rr: RewardsResponse<RewardsSummary> = serde_json::from_str(
      r#"{
        "data":{
          "points_per_epoch":[{
            "epoch":1,
            "description":"Private Alpha",
            "start_time":"1700000000",
            "end_time":"1700086400",
            "total_points":"1000000000000000000000",
            "points":"50000000000000000000",
            "rank":3,
            "tier":2
          }],
          "all_time_points":{"points":"100000000000000000000","rank":3,"tier":2}
        }
      }"#,
    )
    .unwrap();
    let rr = round_trip(&rr);
    assert_eq!(rr.error(), None);
    let sum = rr.data().unwrap();
    assert_eq!(sum.all_time_points().rank(), 3);
    assert_eq!(sum.all_time_points().tier(), 2);
    let ep = &sum.points_per_epoch()[0];
    assert_eq!(ep.epoch(), 1);
    assert_eq!(ep.description(), "Private Alpha");
    assert_eq!(ep.start_time(), TimestampSec::new(1_700_000_000));
    assert_eq!(ep.end_time(), TimestampSec::new(1_700_086_400));
    assert_eq!(ep.rank(), 3);
    assert_eq!(ep.tier(), 2);

    let rr_err: RewardsResponse<Empty> = serde_json::from_str(r#"{"error":"not found"}"#).unwrap();
    let rr_err = round_trip(&rr_err);
    assert_eq!(rr_err.data(), None);
    assert_eq!(rr_err.error(), Some("not found"));

    let _ = round_trip(&RewardsQuery::Leaderboard(
      PointsLeaderboardQuery::new(1)
        .with_rank_type(LeaderboardRankType::Roi)
        .with_start(0)
        .with_limit(10)
        .with_order(LeaderboardSortOrder::Desc),
    ));

    let lb: PointsLeaderboardResponse = serde_json::from_str(&format!(
      r#"{{"positions":[{{"subaccount":"{SUB_HEX}","contest_id":1,"account_value":"12345.67","update_time":"1700000000","tracks":{{"roi":{{"value":"0.42","rank":"1","qualification_status":"qualified"}}}},"social_accounts":[{{"provider":"twitter","provider_user_id":"42","username":"alice","display_name":"Alice","profile_image_url":"https://example.com/a.png"}}]}}]}}"#
    ))
    .unwrap();
    let lb = round_trip(&lb);
    let entry = &lb.positions()[0];
    assert_eq!(entry.subaccount(), sub);
    assert_eq!(entry.contest_id(), 1);
    assert_eq!(entry.account_value().to_string(), "12345.67");
    let roi = entry.tracks().get(&LeaderboardRankType::Roi).unwrap();
    assert_eq!(roi.rank(), 1);
    assert_eq!(roi.qualification_status(), &QualificationStatus::Qualified);
    assert_eq!(entry.social_accounts().len(), 1);
    assert_eq!(entry.social_accounts()[0].provider(), "twitter");

    let xs: XStockMetadata = serde_json::from_str(&format!(
      r#"{{"marketId":"115","marketType":null,"network":"prod","tokens":[{{"address":"{ADDR_HEX}","symbol":"wQQQx","decimals":18,"isXstock":true}}],"createdAt":"2026-06-19T15:06:46Z"}}"#
    ))
    .unwrap();
    let xs = round_trip(&xs);
    assert_eq!(xs.market_id(), "115");
    assert_eq!(xs.market_type(), None);
    assert_eq!(xs.network(), "prod");
    assert_eq!(xs.tokens().len(), 1);
    assert!(xs.tokens()[0].is_xstock());
    assert_eq!(xs.created_at(), "2026-06-19T15:06:46Z");

    // Extra round-trip checks for Nonces and MarketPrice plus ErrorCode usage.
    let _ = round_trip(&Nonces::new(1, nonce));
    let _ = round_trip(&MarketPrice::new(pid, I128X18::ONE, I128X18::from_whole(2)));
    let _ = round_trip(&ErrorCode::INVALID_BUILDER);
  }

  #[test]
  fn websocket_models_full_coverage() {
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);
    let digest = OrderDigest::from_hex(DIGEST_HEX).unwrap();
    let nonce = OrderNonce::new(1);
    let sig = SignatureHex::from_static(SIG_HEX);

    // Gateway WS v1 & v2 untagged requests + error paths.
    let cancel_exec = GatewayExecute::CancelOrders(
      CancelOrdersExecute::new(
        Cancellation::new(
          sub,
          ThinVec::from_slice(&[pid]),
          ThinVec::from_slice(&[digest]),
          nonce,
        ),
        sig.clone(),
      )
      .with_id(2),
    );
    let q_req = round_trip(&WsGatewayRequest::Query(GatewayQuery::Status));
    assert_eq!(
      serde_json::to_string(&q_req).unwrap(),
      r#"{"type":"status"}"#
    );
    let e_req = round_trip(&WsGatewayRequest::Execute(Box::new(cancel_exec.clone())));
    assert_eq!(e_req.correlation_id(), Some(2));
    assert!(
      serde_json::to_string(&e_req)
        .unwrap()
        .contains(r#""cancel_orders""#)
    );
    let _ = round_trip(&WsV2GatewayRequest::query(GatewayQuery::Contracts));
    let _ = round_trip(&WsV2GatewayRequest::execute(cancel_exec));
    assert!(serde_json::from_str::<WsGatewayRequest>("123").is_err());
    assert!(serde_json::from_str::<WsGatewayRequest>(r#"{"unknown":1}"#).is_err());

    // WsStreamSpec: ALL 9 variants round-trip + error paths.
    let ps = WsProductStream::new(pid);
    let cs = WsCandlestickStream::new(pid, CandlestickGranularity::OneHour);
    let ss = WsSubaccountStream::new(sub).with_product_id(pid);
    let all_specs = [
      WsStreamSpec::BestBidOffer(ps),
      WsStreamSpec::BookDepth(ps),
      WsStreamSpec::Trade(ps),
      WsStreamSpec::LatestCandlestick(cs),
      WsStreamSpec::FundingRate(ps),
      WsStreamSpec::Liquidation(ps),
      WsStreamSpec::Fill(ss),
      WsStreamSpec::OrderUpdate(ss),
      WsStreamSpec::PositionChange(ss),
    ];
    for spec in &all_specs {
      let _ = round_trip(spec);
    }
    assert!(serde_json::from_str::<WsStreamSpec>("123").is_err());
    assert!(
      serde_json::from_str::<WsStreamSpec>(r#"{"type":"trade","type":"trade","product_id":2}"#)
        .is_err()
    );
    assert!(serde_json::from_str::<WsStreamSpec>(r#"{"product_id":2}"#).is_err());
    assert!(serde_json::from_str::<WsStreamSpec>(r#"{"type":"unknown","product_id":2}"#).is_err());

    // Individual command requests round-trip + wrong-method errors.
    let sub_req = round_trip(&WsSubscribeRequest::new(all_specs[0], 1));
    let unsub_req = round_trip(&WsUnsubscribeRequest::new(all_specs[1], 2));
    let list_req = round_trip(&WsListSubscriptionsRequest::new(3));
    let auth_req = round_trip(&WsAuthRequest::new(
      StreamAuthenticationTx::new(sub, TimestampMs::new(1_700_000_000_000)),
      sig,
      4,
    ));
    assert!(
      serde_json::from_str::<WsSubscribeRequest>(&serde_json::to_string(&list_req).unwrap())
        .is_err()
    );
    assert!(
      serde_json::from_str::<WsUnsubscribeRequest>(&serde_json::to_string(&list_req).unwrap())
        .is_err()
    );
    assert!(
      serde_json::from_str::<WsListSubscriptionsRequest>(&serde_json::to_string(&sub_req).unwrap())
        .is_err()
    );
    assert!(
      serde_json::from_str::<WsAuthRequest>(&serde_json::to_string(&list_req).unwrap()).is_err()
    );

    // WsSubscriptionCommand: all 4 variants round-trip (method-first & method-last) + all error paths.
    let cmds = [
      WsSubscriptionCommand::Subscribe(sub_req),
      WsSubscriptionCommand::Unsubscribe(unsub_req),
      WsSubscriptionCommand::List(list_req),
      WsSubscriptionCommand::Authenticate(auth_req),
    ];
    for cmd in &cmds {
      let _ = round_trip(cmd);
    }
    // Method-first direct streaming paths (`stream` after `method`, `tx` after `method`).
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(
        r#"{"method":"unsubscribe","stream":{"type":"trade","product_id":2},"id":2}"#
      )
      .unwrap()
      .is_unsubscribe()
    );
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(&format!(
        r#"{{"method":"authenticate","tx":{{"sender":"{SUB_HEX}","expiration":"10"}},"signature":"{SIG_HEX}","id":4}}"#
      ))
      .unwrap()
      .is_authenticate()
    );
    // Error paths on WsSubscriptionCommand.
    assert!(serde_json::from_str::<WsSubscriptionCommand>("123").is_err());
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(r#"{"method":"list","method":"list","id":1}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(r#"{"method":"list","id":1,"id":2}"#).is_err()
    );
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(
        r#"{"method":"subscribe","stream":{"type":"trade","product_id":2},"stream":{"type":"trade","product_id":2},"id":1}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(&format!(
        r#"{{"method":"authenticate","tx":{{"sender":"{SUB_HEX}","expiration":"1"}},"tx":{{"sender":"{SUB_HEX}","expiration":"2"}},"signature":"{SIG_HEX}","id":1}}"#
      ))
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(&format!(
        r#"{{"method":"authenticate","tx":{{"sender":"{SUB_HEX}","expiration":"1"}},"signature":"{SIG_HEX}","signature":"{SIG_HEX}","id":1}}"#
      ))
      .is_err()
    );
    assert!(serde_json::from_str::<WsSubscriptionCommand>(r#"{"id":1}"#).is_err());
    assert!(serde_json::from_str::<WsSubscriptionCommand>(r#"{"method":"list"}"#).is_err());
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(r#"{"method":"subscribe","id":1}"#).is_err()
    );
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(&format!(
        r#"{{"method":"authenticate","signature":"{SIG_HEX}","id":1}}"#
      ))
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsSubscriptionCommand>(&format!(
        r#"{{"method":"authenticate","tx":{{"sender":"{SUB_HEX}","expiration":"1"}},"id":1}}"#
      ))
      .is_err()
    );
    // Unknown & cross-method fields.
    let cmd_unknown =
      serde_json::from_str::<WsSubscriptionCommand>(r#"{"method":"list","id":1,"extra":1}"#);
    let sub_with_sig = serde_json::from_str::<WsSubscriptionCommand>(&format!(
      r#"{{"method":"subscribe","stream":{{"type":"trade","product_id":2}},"signature":"{SIG_HEX}","id":1}}"#
    ));
    let list_with_stream = serde_json::from_str::<WsSubscriptionCommand>(
      r#"{"method":"list","stream":{"type":"trade","product_id":2},"id":1}"#,
    );
    let list_with_tx = serde_json::from_str::<WsSubscriptionCommand>(&format!(
      r#"{{"method":"list","tx":{{"sender":"{SUB_HEX}","expiration":"1"}},"id":1}}"#
    ));
    let list_with_sig = serde_json::from_str::<WsSubscriptionCommand>(&format!(
      r#"{{"method":"list","signature":"{SIG_HEX}","id":1}}"#
    ));
    let auth_with_stream = serde_json::from_str::<WsSubscriptionCommand>(&format!(
      r#"{{"method":"authenticate","stream":{{"type":"trade","product_id":2}},"tx":{{"sender":"{SUB_HEX}","expiration":"1"}},"signature":"{SIG_HEX}","id":1}}"#
    ));
    #[cfg(feature = "strict-serde")]
    {
      assert!(cmd_unknown.is_err());
      assert!(sub_with_sig.is_err());
      assert!(list_with_stream.is_err());
      assert!(list_with_tx.is_err());
      assert!(list_with_sig.is_err());
      assert!(auth_with_stream.is_err());
    }
    #[cfg(not(feature = "strict-serde"))]
    {
      assert!(cmd_unknown.is_ok());
      assert!(sub_with_sig.is_ok());
      assert!(list_with_stream.is_ok());
      assert!(list_with_tx.is_ok());
      assert!(list_with_sig.is_ok());
      assert!(auth_with_stream.is_ok());
    }

    // WsSubscriptionsList & WsAck all serialize/deserialize forms.
    let list_ack: WsAck = serde_json::from_str(
      r#"{"result":[{"type":"default"},{"type":"best_bid_offer","product_id":2}],"id":3}"#,
    )
    .unwrap();
    let list_ack = round_trip(&list_ack);
    let list_ref: &WsSubscriptionsList = list_ack.result().unwrap();
    assert_eq!(list_ref.subscriptions().len(), 2);
    assert!(list_ref.subscriptions()[0].is_default());
    let _ = round_trip(list_ref);
    let _ = round_trip(&WsAck::ok(5));
    let _ = round_trip(&WsAck::err(Some(6), "denied"));
    let _ = round_trip(&WsAck::err(None, "anonymous"));

    // ALL 9 WsEvent variants (out-of-order type LAST) + EVERY getter + serialize round-trip!
    let ev_jsons = [
      (
        "best_bid_offer",
        WsStreamType::BestBidOffer,
        r#"{"timestamp":"100","product_id":2,"bid_price":"10","bid_qty":"1","ask_price":"11","ask_qty":"2","type":"best_bid_offer"}"#.to_string(),
      ),
      (
        "book_depth",
        WsStreamType::BookDepth,
        r#"{"min_timestamp":"10","max_timestamp":"20","last_max_timestamp":"5","product_id":2,"bids":[["10","1"]],"asks":[["11","2"]],"type":"book_depth"}"#.to_string(),
      ),
      (
        "trade",
        WsStreamType::Trade,
        r#"{"timestamp":"100","product_id":2,"price":"10","taker_qty":"1","maker_qty":"1","is_taker_buyer":true,"type":"trade"}"#.to_string(),
      ),
      (
        "latest_candlestick",
        WsStreamType::LatestCandlestick,
        r#"{"timestamp":"100","product_id":2,"granularity":300,"open_x18":"1","high_x18":"3","low_x18":"1","close_x18":"2","volume":"50","type":"latest_candlestick"}"#.to_string(),
      ),
      (
        "funding_rate",
        WsStreamType::FundingRate,
        r#"{"timestamp":"100","product_id":2,"funding_rate_x18":"10","update_time":"1700000000","type":"funding_rate"}"#.to_string(),
      ),
      (
        "liquidation",
        WsStreamType::Liquidation,
        format!(
          r#"{{"timestamp":"100","product_ids":[2],"liquidatee":"{SUB_HEX}","liquidator":"{SUB_HEX}","amount":"-1","price":"10","type":"liquidation"}}"#
        ),
      ),
      (
        "fill",
        WsStreamType::Fill,
        format!(
          r#"{{"timestamp":"100","product_id":2,"subaccount":"{SUB_HEX}","order_digest":"{DIGEST_HEX}","filled_qty":"1","remaining_qty":"2","original_qty":"3","price":"10","is_taker":true,"is_bid":false,"is_client":true,"fee":"1","builder_fee":"1","appendix":"1","type":"fill"}}"#
        ),
      ),
      (
        "order_update",
        WsStreamType::OrderUpdate,
        format!(
          r#"{{"timestamp":"100","product_id":2,"digest":"{DIGEST_HEX}","amount":"5","reason":"placed","subaccount":"{SUB_HEX}","appendix":"1","type":"order_update"}}"#
        ),
      ),
      (
        "position_change",
        WsStreamType::PositionChange,
        format!(
          r#"{{"timestamp":"100","product_id":2,"subaccount":"{SUB_HEX}","isolated":false,"reason":"fill","amount":"1","v_quote_amount":"-10","type":"position_change"}}"#
        ),
      ),
    ];

    for (tag, st, raw) in &ev_jsons {
      let ev: WsEvent = serde_json::from_str(raw).unwrap();
      assert_eq!(ev.event_type_str(), *tag);
      assert_eq!(ev.stream_type(), *st);
      let ev = round_trip(&ev);
      let msg = round_trip(&WsMessage::Event(Box::new(ev.clone())));
      assert!(msg.is_event());
      match ev {
        WsEvent::BestBidOffer(b) => {
          assert_eq!(b.timestamp(), TimestampNs::new(100));
          assert_eq!(b.product_id(), pid);
          assert_eq!(b.bid_price().raw(), 10);
          assert_eq!(b.bid_qty().raw(), 1);
          assert_eq!(b.ask_price().raw(), 11);
          assert_eq!(b.ask_qty().raw(), 2);
        }
        WsEvent::BookDepth(d) => {
          assert_eq!(d.min_timestamp(), TimestampNs::new(10));
          assert_eq!(d.max_timestamp(), TimestampNs::new(20));
          assert_eq!(d.last_max_timestamp(), TimestampNs::new(5));
          assert_eq!(d.product_id(), pid);
          assert_eq!(d.bids().len(), 1);
          assert_eq!(d.asks().len(), 1);
        }
        WsEvent::Trade(t) => {
          assert_eq!(t.timestamp(), TimestampNs::new(100));
          assert_eq!(t.product_id(), pid);
          assert_eq!(t.price().raw(), 10);
          assert_eq!(t.taker_qty().raw(), 1);
          assert_eq!(t.maker_qty().raw(), 1);
          assert!(t.is_taker_buyer());
        }
        WsEvent::LatestCandlestick(c) => {
          assert_eq!(c.timestamp(), 100);
          assert_eq!(c.product_id(), pid);
          assert_eq!(c.granularity(), CandlestickGranularity::FiveMinutes);
          assert_eq!(c.open_x18().raw(), 1);
          assert_eq!(c.high_x18().raw(), 3);
          assert_eq!(c.low_x18().raw(), 1);
          assert_eq!(c.close_x18().raw(), 2);
          assert_eq!(c.volume().raw(), 50);
        }
        WsEvent::FundingRate(f) => {
          assert_eq!(f.timestamp(), TimestampNs::new(100));
          assert_eq!(f.product_id(), pid);
          assert_eq!(f.funding_rate_x18().raw(), 10);
          assert_eq!(f.update_time(), TimestampSec::new(1_700_000_000));
        }
        WsEvent::Liquidation(l) => {
          assert_eq!(l.timestamp(), TimestampNs::new(100));
          assert_eq!(l.product_ids(), &[pid]);
          assert_eq!(l.liquidatee(), sub);
          assert_eq!(l.liquidator(), sub);
          assert_eq!(l.amount().raw(), -1);
          assert_eq!(l.price_x18().raw(), 10);
        }
        WsEvent::Fill(f) => {
          assert_eq!(f.timestamp(), TimestampNs::new(100));
          assert_eq!(f.product_id(), pid);
          assert_eq!(f.subaccount(), sub);
          assert_eq!(f.order_digest(), digest);
          assert_eq!(f.filled_qty().raw(), 1);
          assert_eq!(f.remaining_qty().raw(), 2);
          assert_eq!(f.original_qty().raw(), 3);
          assert_eq!(f.price().raw(), 10);
          assert!(f.is_taker());
          assert!(!f.is_bid());
          assert_eq!(f.is_client(), Some(true));
          assert_eq!(f.fee(), Some(I128X18::from_raw(1)));
          assert_eq!(f.builder_fee(), Some(I128X18::from_raw(1)));
          assert_eq!(f.appendix(), Some(OrderAppendix::DEFAULT_V1));
        }
        WsEvent::OrderUpdate(u) => {
          assert_eq!(u.timestamp(), TimestampNs::new(100));
          assert_eq!(u.product_id(), pid);
          assert_eq!(u.digest(), digest);
          assert_eq!(u.amount().raw(), 5);
          assert_eq!(u.reason(), &OrderUpdateReason::Placed);
          assert_eq!(u.subaccount(), Some(sub));
          assert_eq!(u.appendix(), Some(OrderAppendix::DEFAULT_V1));
        }
        WsEvent::PositionChange(p) => {
          assert_eq!(p.timestamp(), TimestampNs::new(100));
          assert_eq!(p.product_id(), pid);
          assert_eq!(p.subaccount(), sub);
          assert!(!p.isolated());
          assert_eq!(p.reason(), "fill");
          assert_eq!(p.amount(), Some(I128X18::from_raw(1)));
          assert_eq!(p.v_quote_balance(), Some(I128X18::from_raw(-10)));
        }
        _ => panic!("unexpected WsEvent variant"),
      }
    }

    // WsEvent & WsMessage error paths (expecting, dup type, missing type, unknown variant).
    assert!(serde_json::from_str::<WsEvent>("123").is_err());
    assert!(serde_json::from_str::<WsEvent>(r#"{"type":"trade","type":"trade"}"#).is_err());
    assert!(serde_json::from_str::<WsEvent>(r#"{"product_id":2}"#).is_err());
    assert!(serde_json::from_str::<WsEvent>(r#"{"type":"unknown"}"#).is_err());

    let _ = round_trip(&WsMessage::Ack(WsAck::ok(1)));
    assert!(serde_json::from_str::<WsMessage>("123").is_err());
    assert!(serde_json::from_str::<WsMessage>(r#"{"type":"trade","type":"trade"}"#).is_err());
    assert!(serde_json::from_str::<WsMessage>(r#"{"type":"unknown"}"#).is_err());
  }
}
