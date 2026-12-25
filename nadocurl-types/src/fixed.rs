//! Exact base-10 decimal seam and lossless `x18` fixed-point wire types for Nado.
//!
//! Nado's v1 Gateway, Archive, Trigger, and EIP-712 protocols encode prices, quantities, fees,
//! weights, healths, and cumulative funding as stringified 18-decimal integers (`i128` / `u128`
//! multiplied by `10^18`, with live NLP health values exceeding 26 digits). Meanwhile, v2 market
//! endpoints expose human-readable decimal strings. This module provides [`I128X18`] and
//! [`U128X18`] for lossless v1 wire fidelity alongside [`Decimal`] for v2 feeds and ergonomic
//! checked conversions.

use core::{
  fmt,
  ops::{Add, Neg, Sub},
  str::FromStr,
};

use packvec::Utf8Bytes;
use vitrina::View;

use crate::error::{FixedConversionError, ParseDecimalError};

/// Number of fractional decimal places in Nado's `x18` fixed-point representation (`18`).
pub const X18_DECIMALS: u32 = 18;

/// Signed unit scaling factor `10^18` for [`I128X18`].
pub const X18_SCALE_I128: i128 = 1_000_000_000_000_000_000;

/// Unsigned unit scaling factor `10^18` for [`U128X18`].
pub const X18_SCALE_U128: u128 = 1_000_000_000_000_000_000;

/// Exact base-10 decimal number serialized strictly as a JSON string on the wire.
///
/// Used for Nado v2 REST feeds and ergonomic conversions to and from [`I128X18`] / [`U128X18`].
/// This transparent wrapper isolates the underlying backend so the crate can swap decimal
/// implementations without changing its public API while preserving trailing fractional zeros.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Decimal(rust_decimal::Decimal);

impl Decimal {
  /// The additive identity (`0`).
  pub const ZERO: Self = Self(rust_decimal::Decimal::ZERO);

  /// The multiplicative identity (`1`).
  pub const ONE: Self = Self(rust_decimal::Decimal::ONE);

  /// The value `10`.
  pub const TEN: Self = Self(rust_decimal::Decimal::TEN);

  /// Constructs a `Decimal` from raw 96-bit mantissa parts, sign flag, and base-10 scale (`0..=28`).
  #[inline]
  pub const fn from_parts(lo: u32, mid: u32, hi: u32, negative: bool, scale: u32) -> Self {
    Self(rust_decimal::Decimal::from_parts(
      lo, mid, hi, negative, scale,
    ))
  }

  /// Parses an exact base-10 decimal string without silent precision rounding.
  #[inline]
  pub fn from_str_exact(s: &str) -> Result<Self, ParseDecimalError> {
    rust_decimal::Decimal::from_str_exact(s)
      .map(Self)
      .map_err(ParseDecimalError::new)
  }

  /// Parses a decimal string accepting scientific notation (for example, `"1e-5"`).
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[inline]
  pub(crate) fn from_str_or_scientific(s: &str) -> Result<Self, ParseDecimalError> {
    rust_decimal::Decimal::from_str_exact(s)
      .or_else(|_| rust_decimal::Decimal::from_scientific(s))
      .map(Self)
      .map_err(ParseDecimalError::new)
  }

  /// Parses a formatted IEEE-754 floating-point string into a [`Decimal`], rounding trailing
  /// fractional digits beyond 28 decimal places if required.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[inline]
  pub(crate) fn from_float_str(s: &str) -> Result<Self, ParseDecimalError> {
    <rust_decimal::Decimal as FromStr>::from_str(s)
      .or_else(|_| rust_decimal::Decimal::from_scientific(s))
      .map(Self)
      .map_err(ParseDecimalError::new)
  }

  /// Constructs a `Decimal` from a scaled signed integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_i64(unscaled: i64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Constructs a `Decimal` from a scaled unsigned integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_u64(unscaled: u64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Returns `true` if the value is zero.
  #[inline]
  pub const fn is_zero(&self) -> bool {
    self.0.is_zero()
  }

  /// Returns `true` if the value is strictly less than zero.
  #[inline]
  pub const fn is_negative(&self) -> bool {
    self.0.is_sign_negative() && !self.0.is_zero()
  }

  /// Returns `true` if the value is strictly greater than zero.
  #[inline]
  pub const fn is_positive(&self) -> bool {
    self.0.is_sign_positive() && !self.0.is_zero()
  }

  /// Returns the number of fractional digits preserved by this value.
  #[inline]
  pub const fn scale(&self) -> u32 {
    self.0.scale()
  }

  /// Returns the absolute value of `self`.
  #[inline]
  pub fn abs(self) -> Self {
    Self(self.0.abs())
  }

  /// Strips trailing fractional zeros (for example, `"100.00"` becomes `"100"`).
  #[inline]
  pub fn normalize(self) -> Self {
    Self(self.0.normalize())
  }

  /// Checked addition, returning `None` on overflow.
  #[inline]
  pub fn checked_add(self, rhs: Self) -> Option<Self> {
    self.0.checked_add(rhs.0).map(Self)
  }

  /// Checked subtraction, returning `None` on overflow.
  #[inline]
  pub fn checked_sub(self, rhs: Self) -> Option<Self> {
    self.0.checked_sub(rhs.0).map(Self)
  }

  /// Checked multiplication, returning `None` on overflow.
  #[inline]
  pub fn checked_mul(self, rhs: Self) -> Option<Self> {
    self.0.checked_mul(rhs.0).map(Self)
  }

  /// Checked division, returning `None` on division by zero or overflow.
  #[inline]
  pub fn checked_div(self, rhs: Self) -> Option<Self> {
    self.0.checked_div(rhs.0).map(Self)
  }

  /// Converts this decimal into a lossless signed [`I128X18`] fixed-point integer.
  ///
  /// Fails if `self` has non-zero fractional digits beyond 18 decimal places or overflows `i128`.
  #[inline]
  pub fn to_i128_x18(self) -> Result<I128X18, FixedConversionError> {
    I128X18::try_from_decimal(self)
  }

  /// Converts this decimal into a lossless unsigned [`U128X18`] fixed-point integer.
  ///
  /// Fails if `self` is negative, has non-zero fractional digits beyond 18 decimal places, or
  /// overflows `u128`.
  #[inline]
  pub fn to_u128_x18(self) -> Result<U128X18, FixedConversionError> {
    U128X18::try_from_decimal(self)
  }
}

impl fmt::Display for Decimal {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

impl FromStr for Decimal {
  type Err = ParseDecimalError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<&str> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<Utf8Bytes> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: Utf8Bytes) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl TryFrom<std::string::String> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: std::string::String) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

macro_rules! impl_from_int {
  ($($int:ty),* $(,)?) => {
    $(
      impl From<$int> for Decimal {
        #[inline]
        fn from(value: $int) -> Self {
          Self(rust_decimal::Decimal::from(value))
        }
      }
    )*
  };
}

impl_from_int!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Neg for Decimal {
  type Output = Self;

  #[inline]
  fn neg(self) -> Self::Output {
    Self(-self.0)
  }
}

impl Add for Decimal {
  type Output = Self;

  #[inline]
  fn add(self, rhs: Self) -> Self::Output {
    Self(self.0 + rhs.0)
  }
}

impl Sub for Decimal {
  type Output = Self;

  #[inline]
  fn sub(self, rhs: Self) -> Self::Output {
    Self(self.0 - rhs.0)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  impl Serialize for Decimal {
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
      S: Serializer,
    {
      rust_decimal::serde::str::serialize(&self.0, serializer)
    }
  }

  impl<'de> Deserialize<'de> for Decimal {
    #[inline]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
      D: Deserializer<'de>,
    {
      rust_decimal::serde::str::deserialize(deserializer).map(Self)
    }
  }
};

/// Lossless signed 18-decimal fixed-point integer (`value * 10^18`) serialized strictly as a
/// base-10 JSON string on Nado's v1 wire protocol.
///
/// Preserves full 128-bit range without overflow or rounding (including 26+ digit NLP vault health
/// balances such as `"-11000283661236613539298247"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct I128X18(i128);

impl I128X18 {
  /// Additive identity (`0`).
  pub const ZERO: Self = Self(0);

  /// Multiplicative identity (`1.0` = `10^18`).
  pub const ONE: Self = Self(X18_SCALE_I128);

  /// Negative one (`-1.0` = `-10^18`).
  pub const NEG_ONE: Self = Self(-X18_SCALE_I128);

  /// Number of fixed-point decimal places (`18`).
  pub const SCALE: u32 = X18_DECIMALS;

  /// Creates an [`I128X18`] from a raw scaled `i128` value.
  #[inline]
  pub const fn from_raw(raw: i128) -> Self {
    Self(raw)
  }

  /// Creates an [`I128X18`] from a raw scaled `i128` value, identical to [`Self::from_raw`].
  #[inline]
  pub const fn new(raw: i128) -> Self {
    Self(raw)
  }

  /// Creates an [`I128X18`] from a whole signed integer (`units * 10^18`).
  ///
  /// Cannot overflow because `i64::MIN * 10^18` and `i64::MAX * 10^18` both fit in `i128`.
  #[inline]
  pub const fn from_whole(units: i64) -> Self {
    Self((units as i128) * X18_SCALE_I128)
  }

  /// Returns the raw scaled `i128` integer.
  #[inline]
  pub const fn raw(self) -> i128 {
    self.0
  }

  /// Returns the raw scaled `i128` integer, identical to [`Self::raw`].
  #[inline]
  pub const fn get(self) -> i128 {
    self.0
  }

  /// Returns `true` if this value equals zero.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }

  /// Returns `true` if this value is strictly greater than zero.
  #[inline]
  pub const fn is_positive(self) -> bool {
    self.0 > 0
  }

  /// Returns `true` if this value is strictly less than zero.
  #[inline]
  pub const fn is_negative(self) -> bool {
    self.0 < 0
  }

  /// Checked absolute value, returning `None` for `i128::MIN`.
  #[inline]
  pub const fn checked_abs(self) -> Option<Self> {
    match self.0.checked_abs() {
      Some(v) => Some(Self(v)),
      None => None,
    }
  }

  /// Checked negation, returning `None` for `i128::MIN`.
  #[inline]
  pub const fn checked_neg(self) -> Option<Self> {
    match self.0.checked_neg() {
      Some(v) => Some(Self(v)),
      None => None,
    }
  }

  /// Checked addition, returning `None` on signed 128-bit overflow.
  #[inline]
  pub const fn checked_add(self, rhs: Self) -> Option<Self> {
    match self.0.checked_add(rhs.0) {
      Some(v) => Some(Self(v)),
      None => None,
    }
  }

  /// Checked subtraction, returning `None` on signed 128-bit overflow.
  #[inline]
  pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
    match self.0.checked_sub(rhs.0) {
      Some(v) => Some(Self(v)),
      None => None,
    }
  }

  /// Converts this `x18` integer into a lossless [`Decimal`].
  ///
  /// Strips trailing factors of `10` only if the raw 18-decimal integer exceeds `Decimal`'s 96-bit
  /// mantissa, returning [`FixedConversionError::Overflow`] if the reduced value still does not
  /// fit.
  #[inline]
  pub fn to_decimal(self) -> Result<Decimal, FixedConversionError> {
    if let Ok(d) = rust_decimal::Decimal::try_from_i128_with_scale(self.0, X18_DECIMALS) {
      return Ok(Decimal(d));
    }
    let mut mantissa = self.0;
    let mut scale = X18_DECIMALS;
    while scale > 0 && mantissa % 10 == 0 {
      mantissa /= 10;
      scale -= 1;
    }
    rust_decimal::Decimal::try_from_i128_with_scale(mantissa, scale)
      .map(Decimal)
      .map_err(|_| FixedConversionError::Overflow)
  }

  /// Converts a [`Decimal`] into an exact [`I128X18`] without silent truncation.
  ///
  /// Rejects non-zero fractional digits beyond 18 decimal places with
  /// [`FixedConversionError::ExcessPrecision`].
  #[inline]
  pub fn try_from_decimal(value: Decimal) -> Result<Self, FixedConversionError> {
    let norm = value.0.normalize();
    let scale = norm.scale();
    if scale > X18_DECIMALS {
      return Err(FixedConversionError::ExcessPrecision(scale));
    }
    let factor = 10_i128.pow(X18_DECIMALS - scale);
    norm
      .mantissa()
      .checked_mul(factor)
      .map(Self)
      .ok_or(FixedConversionError::Overflow)
  }
}

impl From<i128> for I128X18 {
  #[inline]
  fn from(raw: i128) -> Self {
    Self(raw)
  }
}

impl From<I128X18> for i128 {
  #[inline]
  fn from(value: I128X18) -> Self {
    value.0
  }
}

impl fmt::Display for I128X18 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for I128X18 {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i128>().map(Self)
  }
}

impl TryFrom<Decimal> for I128X18 {
  type Error = FixedConversionError;

  #[inline]
  fn try_from(value: Decimal) -> Result<Self, FixedConversionError> {
    Self::try_from_decimal(value)
  }
}

impl TryFrom<I128X18> for Decimal {
  type Error = FixedConversionError;

  #[inline]
  fn try_from(value: I128X18) -> Result<Self, FixedConversionError> {
    value.to_decimal()
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use crate::utils::serde::{deserialize_i128_str, serialize_i128_str};

  impl Serialize for I128X18 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serialize_i128_str(self.0, serializer)
    }
  }

  impl<'de> Deserialize<'de> for I128X18 {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserialize_i128_str(deserializer).map(Self)
    }
  }
};

/// Lossless unsigned 18-decimal fixed-point integer (`value * 10^18`) serialized strictly as a
/// base-10 JSON string on Nado's v1 wire protocol.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct U128X18(u128);

impl U128X18 {
  /// Additive identity (`0`).
  pub const ZERO: Self = Self(0);

  /// Multiplicative identity (`1.0` = `10^18`).
  pub const ONE: Self = Self(X18_SCALE_U128);

  /// Number of fixed-point decimal places (`18`).
  pub const SCALE: u32 = X18_DECIMALS;

  /// Creates a [`U128X18`] from a raw scaled `u128` value.
  #[inline]
  pub const fn from_raw(raw: u128) -> Self {
    Self(raw)
  }

  /// Creates a [`U128X18`] from a raw scaled `u128` value, identical to [`Self::from_raw`].
  #[inline]
  pub const fn new(raw: u128) -> Self {
    Self(raw)
  }

  /// Creates a [`U128X18`] from a whole unsigned integer (`units * 10^18`).
  ///
  /// Cannot overflow because `u64::MAX * 10^18` fits inside `u128`.
  #[inline]
  pub const fn from_whole(units: u64) -> Self {
    Self((units as u128) * X18_SCALE_U128)
  }

  /// Returns the raw scaled `u128` integer.
  #[inline]
  pub const fn raw(self) -> u128 {
    self.0
  }

  /// Returns the raw scaled `u128` integer, identical to [`Self::raw`].
  #[inline]
  pub const fn get(self) -> u128 {
    self.0
  }

  /// Returns `true` if this value equals zero.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }

  /// Checked addition, returning `None` on unsigned 128-bit overflow.
  #[inline]
  pub const fn checked_add(self, rhs: Self) -> Option<Self> {
    match self.0.checked_add(rhs.0) {
      Some(v) => Some(Self(v)),
      None => None,
    }
  }

  /// Checked subtraction, returning `None` on underflow.
  #[inline]
  pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
    match self.0.checked_sub(rhs.0) {
      Some(v) => Some(Self(v)),
      None => None,
    }
  }

  /// Converts this unsigned `x18` value into a signed [`I128X18`], returning
  /// [`FixedConversionError::Overflow`] if it exceeds `i128::MAX`.
  #[inline]
  pub fn to_signed(self) -> Result<I128X18, FixedConversionError> {
    i128::try_from(self.0)
      .map(I128X18)
      .map_err(|_| FixedConversionError::Overflow)
  }

  /// Converts this `x18` integer into a lossless [`Decimal`].
  #[inline]
  pub fn to_decimal(self) -> Result<Decimal, FixedConversionError> {
    if let Ok(signed) = i128::try_from(self.0)
      && let Ok(d) = rust_decimal::Decimal::try_from_i128_with_scale(signed, X18_DECIMALS)
    {
      return Ok(Decimal(d));
    }
    let mut mantissa = self.0;
    let mut scale = X18_DECIMALS;
    while scale > 0 && mantissa.is_multiple_of(10) {
      mantissa /= 10;
      scale -= 1;
    }
    let signed = i128::try_from(mantissa).map_err(|_| FixedConversionError::Overflow)?;
    rust_decimal::Decimal::try_from_i128_with_scale(signed, scale)
      .map(Decimal)
      .map_err(|_| FixedConversionError::Overflow)
  }

  /// Converts a non-negative [`Decimal`] into an exact [`U128X18`] without silent truncation.
  #[inline]
  pub fn try_from_decimal(value: Decimal) -> Result<Self, FixedConversionError> {
    if value.is_negative() {
      return Err(FixedConversionError::NegativeValue);
    }
    let norm = value.0.normalize();
    let scale = norm.scale();
    if scale > X18_DECIMALS {
      return Err(FixedConversionError::ExcessPrecision(scale));
    }
    let mantissa =
      u128::try_from(norm.mantissa()).map_err(|_| FixedConversionError::NegativeValue)?;
    let factor = 10_u128.pow(X18_DECIMALS - scale);
    mantissa
      .checked_mul(factor)
      .map(Self)
      .ok_or(FixedConversionError::Overflow)
  }
}

impl From<u128> for U128X18 {
  #[inline]
  fn from(raw: u128) -> Self {
    Self(raw)
  }
}

impl From<U128X18> for u128 {
  #[inline]
  fn from(value: U128X18) -> Self {
    value.0
  }
}

impl fmt::Display for U128X18 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for U128X18 {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u128>().map(Self)
  }
}

impl TryFrom<Decimal> for U128X18 {
  type Error = FixedConversionError;

  #[inline]
  fn try_from(value: Decimal) -> Result<Self, FixedConversionError> {
    Self::try_from_decimal(value)
  }
}

impl TryFrom<U128X18> for Decimal {
  type Error = FixedConversionError;

  #[inline]
  fn try_from(value: U128X18) -> Result<Self, FixedConversionError> {
    value.to_decimal()
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use crate::utils::serde::{deserialize_u128_str, serialize_u128_str};

  impl Serialize for U128X18 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serialize_u128_str(self.0, serializer)
    }
  }

  impl<'de> Deserialize<'de> for U128X18 {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserialize_u128_str(deserializer).map(Self)
    }
  }
};
