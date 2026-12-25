use core::fmt;
#[cfg(any(feature = "std", feature = "alloc"))]
use core::marker::PhantomData;
#[cfg(any(feature = "std", feature = "alloc"))]
use std::{string::String, vec::Vec};

#[cfg(any(feature = "std", feature = "alloc"))]
use serde::{
  Deserialize,
  de::{
    DeserializeOwned, IntoDeserializer, MapAccess, SeqAccess,
    value::{MapAccessDeserializer, MapDeserializer, SeqDeserializer, StringDeserializer},
  },
};
use serde::{
  Deserializer, Serializer,
  de::{Error, Visitor},
};

/// Formats an unsigned `u128` into a stack buffer and passes the `&str` to `serializer`.
///
/// Works in pure `no_std` without allocation and without `unsafe`.
#[inline]
pub(crate) fn serialize_u128_str<S: Serializer>(
  mut value: u128,
  serializer: S,
) -> Result<S::Ok, S::Error> {
  // u128::MAX has 39 decimal digits.
  let mut buf = [0u8; 40];
  let mut idx = buf.len();
  if value == 0 {
    return serializer.serialize_str("0");
  }
  while value > 0 {
    idx -= 1;
    buf[idx] = b'0' + (value % 10) as u8;
    value /= 10;
  }
  match core::str::from_utf8(&buf[idx..]) {
    Ok(s) => serializer.serialize_str(s),
    Err(_) => Err(serde::ser::Error::custom("invalid utf-8 in integer buffer")),
  }
}

/// Formats a signed `i128` into a stack buffer and passes the `&str` to `serializer`.
///
/// Works in pure `no_std` without allocation and without `unsafe`.
#[inline]
pub(crate) fn serialize_i128_str<S: Serializer>(
  value: i128,
  serializer: S,
) -> Result<S::Ok, S::Error> {
  // i128::MIN has 39 decimal digits plus a leading '-'.
  let mut buf = [0u8; 40];
  let mut idx = buf.len();
  let negative = value < 0;
  let mut mag = value.unsigned_abs();
  if mag == 0 {
    return serializer.serialize_str("0");
  }
  while mag > 0 {
    idx -= 1;
    buf[idx] = b'0' + (mag % 10) as u8;
    mag /= 10;
  }
  if negative {
    idx -= 1;
    buf[idx] = b'-';
  }
  match core::str::from_utf8(&buf[idx..]) {
    Ok(s) => serializer.serialize_str(s),
    Err(_) => Err(serde::ser::Error::custom("invalid utf-8 in integer buffer")),
  }
}

/// Deserializes a signed `i128` strictly from a base-10 JSON string.
#[inline]
pub(crate) fn deserialize_i128_str<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> Result<i128, D::Error> {
  struct I128StrVisitor;

  impl Visitor<'_> for I128StrVisitor {
    type Value = i128;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a base-10 signed 128-bit integer string")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      value
        .parse::<i128>()
        .map_err(|_| E::custom(format_args!("invalid i128 string `{value}`")))
    }
  }

  deserializer.deserialize_str(I128StrVisitor)
}

/// Deserializes an unsigned `u128` strictly from a base-10 JSON string.
#[inline]
pub(crate) fn deserialize_u128_str<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> Result<u128, D::Error> {
  struct U128StrVisitor;

  impl Visitor<'_> for U128StrVisitor {
    type Value = u128;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a base-10 unsigned 128-bit integer string")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      value
        .parse::<u128>()
        .map_err(|_| E::custom(format_args!("invalid u128 string `{value}`")))
    }
  }

  deserializer.deserialize_str(U128StrVisitor)
}

/// Deserializes a signed `i64` strictly from a base-10 JSON string.
#[inline]
pub(crate) fn deserialize_i64_str<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> Result<i64, D::Error> {
  struct I64StrVisitor;

  impl Visitor<'_> for I64StrVisitor {
    type Value = i64;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a base-10 signed 64-bit integer string")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      value
        .parse::<i64>()
        .map_err(|_| E::custom(format_args!("invalid i64 string `{value}`")))
    }
  }

  deserializer.deserialize_str(I64StrVisitor)
}

/// Deserializes an unsigned `u64` strictly from a base-10 JSON string.
#[inline]
pub(crate) fn deserialize_u64_str<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> Result<u64, D::Error> {
  struct U64StrVisitor;

  impl Visitor<'_> for U64StrVisitor {
    type Value = u64;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a base-10 unsigned 64-bit integer string")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      value
        .parse::<u64>()
        .map_err(|_| E::custom(format_args!("invalid u64 string `{value}`")))
    }
  }

  deserializer.deserialize_str(U64StrVisitor)
}

/// Serializes a `u64` as a base-10 JSON string and deserializes strictly from a JSON string.
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod u64_as_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &u64, serializer: S) -> Result<S::Ok, S::Error> {
    serialize_u128_str(u128::from(*value), serializer)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    deserialize_u64_str(deserializer)
  }
}

/// Optional variant of [`u64_as_str`].
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod opt_u64_as_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<u64>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serialize_u128_str(u128::from(*v), serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<u64>, D::Error> {
    struct OptU64StrVisitor;

    impl<'de> Visitor<'de> for OptU64StrVisitor {
      type Value = Option<u64>;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an optional base-10 unsigned 64-bit integer string")
      }

      fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
        Ok(None)
      }

      fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(None)
      }

      fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserialize_u64_str(deserializer).map(Some)
      }

      fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        value
          .parse::<u64>()
          .map(Some)
          .map_err(|_| E::custom(format_args!("invalid u64 string `{value}`")))
      }
    }

    deserializer.deserialize_option(OptU64StrVisitor)
  }
}

/// Serializes a `u64` as a JSON string and deserializes from either a JSON string or integer.
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod u64_str_or_num {
  use super::*;

  struct U64StrOrNumVisitor;

  impl Visitor<'_> for U64StrOrNumVisitor {
    type Value = u64;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a u64 integer or base-10 string")
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
      Ok(value)
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
      u64::try_from(value).map_err(|_| E::custom(format_args!("u64 out of range: {value}")))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      value
        .parse::<u64>()
        .map_err(|_| E::custom(format_args!("invalid u64 string `{value}`")))
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &u64, serializer: S) -> Result<S::Ok, S::Error> {
    serialize_u128_str(u128::from(*value), serializer)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    deserializer.deserialize_any(U64StrOrNumVisitor)
  }
}

/// Serializes a `u64` as a JSON integer and deserializes from either a JSON integer or string.
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod u64_num_or_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &u64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u64(*value)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    u64_str_or_num::deserialize(deserializer)
  }
}

/// Serializes a [`TimestampMs`](crate::ids::TimestampMs) as a JSON integer (`u64`) and accepts
/// either an integer or decimal string on deserialization (used by V2 REST endpoints).
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod ts_ms_as_int {
  use super::*;
  use crate::ids::TimestampMs;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &TimestampMs,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_u64(value.as_millis())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<TimestampMs, D::Error> {
    u64_str_or_num::deserialize(deserializer).map(TimestampMs::new)
  }
}

/// Serializes a [`TimestampSec`](crate::ids::TimestampSec) as a JSON integer (`u64`) and accepts
/// either an integer or decimal string on deserialization.
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod ts_sec_as_int {
  use super::*;
  use crate::ids::TimestampSec;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &TimestampSec,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_u64(value.as_secs())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<TimestampSec, D::Error> {
    u64_str_or_num::deserialize(deserializer).map(TimestampSec::new)
  }
}

/// Serializes a [`Decimal`](crate::fixed::Decimal) as a JSON string and deserializes from either
/// a JSON string (including scientific notation) or a finite JSON number (used by V2 REST and
/// Archive/Rewards endpoints).
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod decimal_str_or_num {
  use serde::Serialize;

  use super::*;
  use crate::fixed::Decimal;

  struct DecimalStrOrNumVisitor;

  impl Visitor<'_> for DecimalStrOrNumVisitor {
    type Value = Decimal;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a decimal string or finite JSON number")
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
      Ok(Decimal::from(value))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
      Ok(Decimal::from(value))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
      if !value.is_finite() {
        return Err(E::custom("non-finite floating-point value for Decimal"));
      }
      let formatted = std::format!("{value}");
      Decimal::from_float_str(&formatted)
        .map_err(|err| E::custom(format_args!("invalid Decimal float `{formatted}`: {err}")))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      Decimal::from_str_or_scientific(value)
        .map_err(|err| E::custom(format_args!("invalid Decimal string `{value}`: {err}")))
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Decimal,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    value.serialize(serializer)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Decimal, D::Error> {
    deserializer.deserialize_any(DecimalStrOrNumVisitor)
  }
}

/// Optional variant of [`decimal_str_or_num`].
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod opt_decimal_str_or_num {
  use serde::Serialize;

  use super::*;
  use crate::fixed::Decimal;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<Decimal>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => v.serialize(serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<Decimal>, D::Error> {
    struct OptDecimalVisitor;

    impl<'de> Visitor<'de> for OptDecimalVisitor {
      type Value = Option<Decimal>;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an optional decimal string or finite JSON number")
      }

      fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
        Ok(None)
      }

      fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(None)
      }

      fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        decimal_str_or_num::deserialize(deserializer).map(Some)
      }

      fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
        Ok(Some(Decimal::from(value)))
      }

      fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
        Ok(Some(Decimal::from(value)))
      }

      fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
        if !value.is_finite() {
          return Err(E::custom("non-finite floating-point value for Decimal"));
        }
        let formatted = std::format!("{value}");
        Decimal::from_float_str(&formatted)
          .map(Some)
          .map_err(|err| E::custom(format_args!("invalid Decimal float `{formatted}`: {err}")))
      }

      fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        Decimal::from_str_or_scientific(value)
          .map(Some)
          .map_err(|err| E::custom(format_args!("invalid Decimal string `{value}`: {err}")))
      }
    }

    deserializer.deserialize_option(OptDecimalVisitor)
  }
}

/// Serializes `ThinVec<[Decimal; 2]>` as `[string, string]` pairs and deserializes pairs whose
/// elements are either JSON strings or finite JSON numbers (used by `V2OrderBook`).
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) mod decimal_pair_vec {
  use packvec::ThinVec;
  use serde::Serialize;

  use super::*;
  use crate::fixed::Decimal;

  #[derive(Deserialize)]
  #[repr(transparent)]
  struct WireDecimal(#[serde(with = "decimal_str_or_num")] Decimal);

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &ThinVec<[Decimal; 2]>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    value.serialize(serializer)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<ThinVec<[Decimal; 2]>, D::Error> {
    let pairs: Vec<[WireDecimal; 2]> = Vec::deserialize(deserializer)?;
    let mut out = Vec::with_capacity(pairs.len());
    for [price, qty] in pairs {
      out.push([price.0, qty.0]);
    }
    Ok(ThinVec::from_slice(&out))
  }
}

/// Owned value buffer used when a JSON object places discriminator-dependent fields before its
/// tag (`type`, `method`, or response keys).
///
/// Preserves exact entry order and duplicate map keys via `Vec<(Self, Self)>` so inner
/// `Deserialize` implementations enforce `strict-serde` duplicate and unknown-field rules
/// identically to the zero-allocation streaming fast path.
#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) enum BufferedValue {
  Null,
  Bool(bool),
  I64(i64),
  U64(u64),
  I128(i128),
  U128(u128),
  F64(f64),
  Char(char),
  Str(String),
  Bytes(Vec<u8>),
  Seq(Vec<Self>),
  Map(Vec<(Self, Self)>),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl BufferedValue {
  #[inline]
  pub(crate) fn deserialize_into<T, E>(self) -> Result<T, E>
  where
    T: DeserializeOwned,
    E: Error,
  {
    T::deserialize(BufferedDeserializer::<E>::new(self))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<'de> Deserialize<'de> for BufferedValue {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    struct BufferedValueVisitor;

    impl<'de> Visitor<'de> for BufferedValueVisitor {
      type Value = BufferedValue;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any valid value")
      }

      fn visit_bool<E: Error>(self, v: bool) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bool(v))
      }

      fn visit_i64<E: Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(BufferedValue::I64(v))
      }

      fn visit_u64<E: Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(BufferedValue::U64(v))
      }

      fn visit_i128<E: Error>(self, v: i128) -> Result<Self::Value, E> {
        Ok(BufferedValue::I128(v))
      }

      fn visit_u128<E: Error>(self, v: u128) -> Result<Self::Value, E> {
        Ok(BufferedValue::U128(v))
      }

      fn visit_f64<E: Error>(self, v: f64) -> Result<Self::Value, E> {
        Ok(BufferedValue::F64(v))
      }

      fn visit_char<E: Error>(self, v: char) -> Result<Self::Value, E> {
        Ok(BufferedValue::Char(v))
      }

      fn visit_str<E: Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(String::from(v)))
      }

      fn visit_string<E: Error>(self, v: String) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(v))
      }

      fn visit_bytes<E: Error>(self, v: &[u8]) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(Vec::from(v)))
      }

      fn visit_byte_buf<E: Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(v))
      }

      fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_newtype_struct<D: Deserializer<'de>>(
        self,
        deserializer: D,
      ) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(1024));
        while let Some(elem) = seq.next_element()? {
          items.push(elem);
        }
        Ok(BufferedValue::Seq(items))
      }

      fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = Vec::with_capacity(map.size_hint().unwrap_or(0).min(1024));
        while let Some(entry) = map.next_entry()? {
          entries.push(entry);
        }
        Ok(BufferedValue::Map(entries))
      }
    }

    deserializer.deserialize_any(BufferedValueVisitor)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
pub(crate) struct BufferedDeserializer<E> {
  value: BufferedValue,
  _error: PhantomData<fn() -> E>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<E> BufferedDeserializer<E> {
  #[inline]
  fn new(value: BufferedValue) -> Self {
    Self {
      value,
      _error: PhantomData,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<E: Error> IntoDeserializer<'_, E> for BufferedValue {
  type Deserializer = BufferedDeserializer<E>;

  #[inline]
  fn into_deserializer(self) -> Self::Deserializer {
    BufferedDeserializer::new(self)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<'de, E: Error> Deserializer<'de> for BufferedDeserializer<E> {
  type Error = E;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
    match self.value {
      BufferedValue::Null => visitor.visit_unit(),
      BufferedValue::Bool(v) => visitor.visit_bool(v),
      BufferedValue::I64(v) => visitor.visit_i64(v),
      BufferedValue::U64(v) => visitor.visit_u64(v),
      BufferedValue::I128(v) => visitor.visit_i128(v),
      BufferedValue::U128(v) => visitor.visit_u128(v),
      BufferedValue::F64(v) => visitor.visit_f64(v),
      BufferedValue::Char(v) => visitor.visit_char(v),
      BufferedValue::Str(v) => visitor.visit_string(v),
      BufferedValue::Bytes(v) => visitor.visit_byte_buf(v),
      BufferedValue::Seq(items) => visitor.visit_seq(SeqDeserializer::new(items.into_iter())),
      BufferedValue::Map(entries) => visitor.visit_map(MapDeserializer::new(entries.into_iter())),
    }
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
    match self.value {
      BufferedValue::Null => visitor.visit_none(),
      other => visitor.visit_some(Self::new(other)),
    }
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, E> {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, E> {
    match self.value {
      BufferedValue::Str(s) => visitor.visit_enum(StringDeserializer::new(s)),
      BufferedValue::Map(entries) => visitor.visit_enum(MapAccessDeserializer::new(
        MapDeserializer::new(entries.into_iter()),
      )),
      other => Self::new(other).deserialize_any(visitor),
    }
  }

  fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
    drop(self.value);
    visitor.visit_unit()
  }

  serde::forward_to_deserialize_any! {
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
    bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier
  }
}
