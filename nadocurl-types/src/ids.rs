//! Strongly-typed Nado identifiers, 32-byte subaccounts, 128-bit bit-packed `OrderAppendix`,
//! 64-bit `OrderNonce`, chain IDs, and unit-explicit timestamps.

use core::{fmt, str::FromStr};

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::error::InvalidSignatureHexError;
use crate::{
  enums::{OrderType, TriggerKind},
  error::{
    InvalidBuilderFeeError, InvalidHexBytesError, InvalidOrderAppendixError,
    InvalidOrderNonceError, InvalidSubaccountNameError,
  },
  fixed::{Decimal, I128X18},
};

#[inline]
const fn hex_nibble(byte: u8) -> Option<u8> {
  match byte {
    b'0'..=b'9' => Some(byte - b'0'),
    b'a'..=b'f' => Some(byte - b'a' + 10),
    b'A'..=b'F' => Some(byte - b'A' + 10),
    _ => None,
  }
}

#[inline]
fn decode_hex_array<const N: usize>(s: &str) -> Result<[u8; N], InvalidHexBytesError> {
  let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
    return Err(InvalidHexBytesError::new(N));
  };
  let bytes = hex.as_bytes();
  if bytes.len() != N * 2 {
    return Err(InvalidHexBytesError::new(N));
  }
  let mut out = [0u8; N];
  let mut i = 0;
  while i < N {
    let Some(hi) = hex_nibble(bytes[i * 2]) else {
      return Err(InvalidHexBytesError::new(N));
    };
    let Some(lo) = hex_nibble(bytes[i * 2 + 1]) else {
      return Err(InvalidHexBytesError::new(N));
    };
    out[i] = (hi << 4) | lo;
    i += 1;
  }
  Ok(out)
}

#[inline]
const fn encode_hex_array<const N: usize, const OUT: usize>(bytes: &[u8; N]) -> [u8; OUT] {
  const HEX: &[u8; 16] = b"0123456789abcdef";
  let mut out = [0u8; OUT];
  out[0] = b'0';
  out[1] = b'x';
  let mut i = 0;
  while i < N {
    let b = bytes[i];
    out[2 + i * 2] = HEX[(b >> 4) as usize];
    out[2 + i * 2 + 1] = HEX[(b & 0x0f) as usize];
    i += 1;
  }
  out
}

#[inline]
fn fmt_hex_bytes<const N: usize, const OUT: usize>(
  bytes: &[u8; N],
  f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
  let buf = encode_hex_array::<N, OUT>(bytes);
  match core::str::from_utf8(&buf) {
    Ok(s) => f.write_str(s),
    Err(_) => Err(fmt::Error),
  }
}

int_id_newtype!(
  /// Numeric Nado product identifier (`u32`; `0` is the quote asset `USDT0`).
  ProductId(u32)
);

impl ProductId {
  /// Quote collateral product ID (`0` = `USDT0`).
  pub const QUOTE: Self = Self(0);

  /// Derives the per-product EIP-712 `verifyingContract` address (`[0u8; 16] || id.to_be_bytes()`).
  ///
  /// For example, product `2` (`BTC-PERP`) maps to `0x0000000000000000000000000000000000000002`.
  #[inline]
  pub const fn verifying_contract(self) -> EvmAddress {
    EvmAddress::from_product_id(self)
  }
}

/// 20-byte EVM address serialized as a `0x`-prefixed 40-hex-digit lowercase string.
///
/// Used for Ink L2 contract addresses (`endpoint_addr`, token addresses, linked/order signers),
/// subaccount owners, and per-product EIP-712 order `verifyingContract` derivation.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct EvmAddress([u8; 20]);

impl EvmAddress {
  /// The zero EVM address (`0x0000000000000000000000000000000000000000`).
  pub const ZERO: Self = Self([0u8; 20]);

  /// Ink Mainnet (`chain_id = 57073`) Endpoint contract (`0x05ec92d78ed421f3d3ada77ffde167106565974e`).
  pub const MAINNET_ENDPOINT: Self = Self([
    0x05, 0xec, 0x92, 0xd7, 0x8e, 0xd4, 0x21, 0xf3, 0xd3, 0xad, 0xa7, 0x7f, 0xfd, 0xe1, 0x67, 0x10,
    0x65, 0x65, 0x97, 0x4e,
  ]);

  /// Ink Sepolia Testnet (`chain_id = 763373`) Endpoint contract (`0x698d87105274292b5673367dec81874ce3633ac2`).
  pub const TESTNET_ENDPOINT: Self = Self([
    0x69, 0x8d, 0x87, 0x10, 0x52, 0x74, 0x29, 0x2b, 0x56, 0x73, 0x36, 0x7d, 0xec, 0x81, 0x87, 0x4c,
    0xe3, 0x63, 0x3a, 0xc2,
  ]);

  /// Creates an [`EvmAddress`] from 20 raw bytes.
  #[inline]
  pub const fn new(bytes: [u8; 20]) -> Self {
    Self(bytes)
  }

  /// Derives the big-endian 20-byte EIP-712 `verifyingContract` for an `Order` on `product_id`.
  #[inline]
  pub const fn from_product_id(product_id: ProductId) -> Self {
    let b = product_id.get().to_be_bytes();
    Self([
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, b[0], b[1], b[2], b[3],
    ])
  }

  /// Parses a `0x`-prefixed 40-hex-digit EVM address string.
  #[inline]
  pub fn from_hex(s: &str) -> Result<Self, InvalidHexBytesError> {
    decode_hex_array::<20>(s).map(Self)
  }

  /// Returns a reference to the raw 20-byte array.
  #[inline]
  pub const fn as_bytes(&self) -> &[u8; 20] {
    &self.0
  }

  /// Consumes `self` and returns the raw 20-byte array.
  #[inline]
  pub const fn to_bytes(self) -> [u8; 20] {
    self.0
  }

  /// Returns `true` if every byte is zero.
  #[inline]
  pub const fn is_zero(self) -> bool {
    let mut i = 0;
    while i < 20 {
      if self.0[i] != 0 {
        return false;
      }
      i += 1;
    }
    true
  }

  /// Encodes this address as lowercase ASCII `"0x..."` bytes on the stack.
  #[inline]
  pub const fn to_hex_bytes(self) -> [u8; 42] {
    encode_hex_array::<20, 42>(&self.0)
  }
}

impl From<[u8; 20]> for EvmAddress {
  #[inline]
  fn from(bytes: [u8; 20]) -> Self {
    Self(bytes)
  }
}

impl From<EvmAddress> for [u8; 20] {
  #[inline]
  fn from(addr: EvmAddress) -> Self {
    addr.0
  }
}

impl AsRef<[u8]> for EvmAddress {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    &self.0
  }
}

impl fmt::Display for EvmAddress {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt_hex_bytes::<20, 42>(&self.0, f)
  }
}

impl fmt::Debug for EvmAddress {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(self, f)
  }
}

impl FromStr for EvmAddress {
  type Err = InvalidHexBytesError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, InvalidHexBytesError> {
    Self::from_hex(s)
  }
}

impl TryFrom<&str> for EvmAddress {
  type Error = InvalidHexBytesError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, InvalidHexBytesError> {
    Self::from_hex(s)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, Visitor},
  };

  impl Serialize for EvmAddress {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let buf = self.to_hex_bytes();
      match core::str::from_utf8(&buf) {
        Ok(s) => serializer.serialize_str(s),
        Err(_) => Err(serde::ser::Error::custom("invalid utf-8 in hex buffer")),
      }
    }
  }

  impl<'de> Deserialize<'de> for EvmAddress {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct EvmAddressVisitor;

      impl Visitor<'_> for EvmAddressVisitor {
        type Value = EvmAddress;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a 0x-prefixed 20-byte hex EVM address")
        }

        fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
          EvmAddress::from_hex(value)
            .map_err(|_| E::custom(format_args!("invalid 20-byte hex EVM address `{value}`")))
        }
      }

      deserializer.deserialize_str(EvmAddressVisitor)
    }
  }
};

/// 32-byte Nado subaccount identifier (`bytes32`: `20-byte EVM owner || 12-byte UTF-8 name`,
/// zero-padded on the right).
///
/// Serialized on the wire as a 66-character `0x`-prefixed lowercase hexadecimal string (for
/// example, NLP pool 0 is `0x0000000000000000000000000000000000000000000000000000000000000002`).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Subaccount([u8; 32]);

impl Subaccount {
  /// The all-zero 32-byte subaccount.
  pub const ZERO: Self = Self([0u8; 32]);

  /// Creates a [`Subaccount`] from 32 raw bytes.
  #[inline]
  pub const fn new(bytes: [u8; 32]) -> Self {
    Self(bytes)
  }

  /// Creates a [`Subaccount`] from a 20-byte [`EvmAddress`] owner and 12 raw subaccount name bytes.
  #[inline]
  pub const fn from_owner_and_name_bytes(owner: EvmAddress, name: [u8; 12]) -> Self {
    let o = owner.to_bytes();
    Self([
      o[0], o[1], o[2], o[3], o[4], o[5], o[6], o[7], o[8], o[9], o[10], o[11], o[12], o[13],
      o[14], o[15], o[16], o[17], o[18], o[19], name[0], name[1], name[2], name[3], name[4],
      name[5], name[6], name[7], name[8], name[9], name[10], name[11],
    ])
  }

  /// Creates the canonical `"default"` subaccount (`owner || b"default\0\0\0\0\0"`) for `owner`.
  #[inline]
  pub const fn default_for(owner: EvmAddress) -> Self {
    Self::from_owner_and_name_bytes(owner, *b"default\0\0\0\0\0")
  }

  /// Creates a [`Subaccount`] from an [`EvmAddress`] owner and a UTF-8 subaccount name of at most
  /// 12 bytes without interior NUL bytes.
  #[inline]
  pub fn from_owner_and_name(
    owner: EvmAddress,
    name: &str,
  ) -> Result<Self, InvalidSubaccountNameError> {
    let src = name.as_bytes();
    if src.len() > 12 {
      return Err(InvalidSubaccountNameError::TooLong(src.len()));
    }
    if src.contains(&0) {
      return Err(InvalidSubaccountNameError::InteriorNul);
    }
    let mut name_bytes = [0u8; 12];
    name_bytes[..src.len()].copy_from_slice(src);
    Ok(Self::from_owner_and_name_bytes(owner, name_bytes))
  }

  /// Parses a `0x`-prefixed 64-hex-digit 32-byte subaccount string.
  #[inline]
  pub fn from_hex(s: &str) -> Result<Self, InvalidHexBytesError> {
    decode_hex_array::<32>(s).map(Self)
  }

  /// Extracts the leading 20-byte owner [`EvmAddress`].
  #[inline]
  pub const fn owner(self) -> EvmAddress {
    let b = self.0;
    EvmAddress::new([
      b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13],
      b[14], b[15], b[16], b[17], b[18], b[19],
    ])
  }

  /// Extracts the trailing 12-byte subaccount name suffix.
  #[inline]
  pub const fn name_bytes(self) -> [u8; 12] {
    let b = self.0;
    [
      b[20], b[21], b[22], b[23], b[24], b[25], b[26], b[27], b[28], b[29], b[30], b[31],
    ]
  }

  /// Decodes the trailing 12-byte suffix as UTF-8 after stripping trailing zero padding bytes.
  #[inline]
  pub fn name_str(&self) -> Result<&str, core::str::Utf8Error> {
    let suffix = &self.0[20..32];
    let mut end = suffix.len();
    while end > 0 && suffix[end - 1] == 0 {
      end -= 1;
    }
    core::str::from_utf8(&suffix[..end])
  }

  /// Returns a reference to the raw 32-byte array.
  #[inline]
  pub const fn as_bytes(&self) -> &[u8; 32] {
    &self.0
  }

  /// Consumes `self` and returns the raw 32-byte array.
  #[inline]
  pub const fn to_bytes(self) -> [u8; 32] {
    self.0
  }

  /// Encodes this subaccount as lowercase ASCII `"0x..."` bytes on the stack.
  #[inline]
  pub const fn to_hex_bytes(self) -> [u8; 66] {
    encode_hex_array::<32, 66>(&self.0)
  }
}

impl From<[u8; 32]> for Subaccount {
  #[inline]
  fn from(bytes: [u8; 32]) -> Self {
    Self(bytes)
  }
}

impl From<Subaccount> for [u8; 32] {
  #[inline]
  fn from(subaccount: Subaccount) -> Self {
    subaccount.0
  }
}

impl AsRef<[u8]> for Subaccount {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    &self.0
  }
}

impl fmt::Display for Subaccount {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt_hex_bytes::<32, 66>(&self.0, f)
  }
}

impl fmt::Debug for Subaccount {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(self, f)
  }
}

impl FromStr for Subaccount {
  type Err = InvalidHexBytesError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, InvalidHexBytesError> {
    Self::from_hex(s)
  }
}

impl TryFrom<&str> for Subaccount {
  type Error = InvalidHexBytesError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, InvalidHexBytesError> {
    Self::from_hex(s)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, Visitor},
  };

  impl Serialize for Subaccount {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let buf = self.to_hex_bytes();
      match core::str::from_utf8(&buf) {
        Ok(s) => serializer.serialize_str(s),
        Err(_) => Err(serde::ser::Error::custom("invalid utf-8 in hex buffer")),
      }
    }
  }

  impl<'de> Deserialize<'de> for Subaccount {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct SubaccountVisitor;

      impl Visitor<'_> for SubaccountVisitor {
        type Value = Subaccount;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a 0x-prefixed 32-byte hex subaccount")
        }

        fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
          Subaccount::from_hex(value)
            .map_err(|_| E::custom(format_args!("invalid 32-byte hex subaccount `{value}`")))
        }
      }

      deserializer.deserialize_str(SubaccountVisitor)
    }
  }
};

macro_rules! bytes32_hex_newtype {
  (
    $(#[$meta:meta])*
    $name:ident,
    $expecting:literal
  ) => {
    $(#[$meta])*
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, vitrina::View)]
    #[view(view = copy, skip)]
    #[repr(transparent)]
    pub struct $name([u8; 32]);

    impl $name {
      /// The all-zero 32-byte value.
      pub const ZERO: Self = Self([0u8; 32]);

      /// Creates a value from 32 raw bytes.
      #[inline]
      pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
      }

      /// Parses a `0x`-prefixed 64-hex-digit 32-byte string.
      #[inline]
      pub fn from_hex(s: &str) -> Result<Self, InvalidHexBytesError> {
        decode_hex_array::<32>(s).map(Self)
      }

      /// Returns a reference to the raw 32-byte array.
      #[inline]
      pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
      }

      /// Consumes `self` and returns the raw 32-byte array.
      #[inline]
      pub const fn to_bytes(self) -> [u8; 32] {
        self.0
      }

      /// Encodes this value as lowercase ASCII `"0x..."` bytes on the stack.
      #[inline]
      pub const fn to_hex_bytes(self) -> [u8; 66] {
        encode_hex_array::<32, 66>(&self.0)
      }
    }

    impl From<[u8; 32]> for $name {
      #[inline]
      fn from(bytes: [u8; 32]) -> Self {
        Self(bytes)
      }
    }

    impl From<$name> for [u8; 32] {
      #[inline]
      fn from(value: $name) -> Self {
        value.0
      }
    }

    impl AsRef<[u8]> for $name {
      #[inline]
      fn as_ref(&self) -> &[u8] {
        &self.0
      }
    }

    impl fmt::Display for $name {
      #[inline]
      fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_hex_bytes::<32, 66>(&self.0, f)
      }
    }

    impl fmt::Debug for $name {
      #[inline]
      fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
      }
    }

    impl FromStr for $name {
      type Err = InvalidHexBytesError;

      #[inline]
      fn from_str(s: &str) -> Result<Self, InvalidHexBytesError> {
        Self::from_hex(s)
      }
    }

    impl TryFrom<&str> for $name {
      type Error = InvalidHexBytesError;

      #[inline]
      fn try_from(s: &str) -> Result<Self, InvalidHexBytesError> {
        Self::from_hex(s)
      }
    }

    #[cfg(feature = "serde")]
    const _: () = {
      use serde::{
        Deserialize, Deserializer, Serialize, Serializer,
        de::{Error, Visitor},
      };

      impl Serialize for $name {
        #[inline]
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
          let buf = self.to_hex_bytes();
          match core::str::from_utf8(&buf) {
            Ok(s) => serializer.serialize_str(s),
            Err(_) => Err(serde::ser::Error::custom("invalid utf-8 in hex buffer")),
          }
        }
      }

      impl<'de> Deserialize<'de> for $name {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
          struct Bytes32Visitor;

          impl Visitor<'_> for Bytes32Visitor {
            type Value = $name;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
              formatter.write_str($expecting)
            }

            fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
              $name::from_hex(value).map_err(|_| {
                E::custom(format_args!("invalid 32-byte hex value `{value}`"))
              })
            }
          }

          deserializer.deserialize_str(Bytes32Visitor)
        }
      }
    };
  };
}

bytes32_hex_newtype!(
  /// 32-byte EIP-712 order digest (`bytes32`, serialized as a 66-char `0x`-prefixed hex string).
  OrderDigest,
  "a 0x-prefixed 32-byte hex order digest"
);

bytes32_hex_newtype!(
  /// 32-byte on-chain transaction hash (`bytes32`, serialized as a 66-char `0x`-prefixed hex string).
  TxHash,
  "a 0x-prefixed 32-byte hex transaction hash"
);

int_id_newtype!(
  /// Registered 16-bit Nado Builder ID (`0` = no builder, `1..=65535` = registered builder).
  BuilderId(u16)
);

impl BuilderId {
  /// Sentinel value (`0`) representing no builder attribution.
  pub const NONE: Self = Self(0);

  /// Returns `true` when this builder ID is `0` (no builder).
  #[inline]
  pub const fn is_none(self) -> bool {
    self.0 == 0
  }
}

/// 10-bit Nado builder fee rate in `0.1 bps` units (`0..=1023`; e.g., `50` = `5 bps` = `0.0005`).
///
/// Encoded inside [`OrderAppendix`] bits `38..48`; converts to `x18` via `units * 10^13`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct BuilderFeeDeciBps(u16);

impl BuilderFeeDeciBps {
  /// Zero builder fee (`0`).
  pub const ZERO: Self = Self(0);

  /// Maximum representable 10-bit fee value (`1023` = `102.3 bps`).
  pub const MAX_RAW: u16 = 0x03FF;

  /// Maximum valid [`BuilderFeeDeciBps`] (`1023`).
  pub const MAX: Self = Self(Self::MAX_RAW);

  /// Fixed-point `x18` increment per `0.1 bps` unit (`10^13`).
  pub const UNIT_X18: i128 = 10_000_000_000_000;

  /// Validates and constructs a [`BuilderFeeDeciBps`] in `0..=1023`.
  #[inline]
  pub const fn try_new(deci_bps: u16) -> Result<Self, InvalidBuilderFeeError> {
    if deci_bps > Self::MAX_RAW {
      Err(InvalidBuilderFeeError::new(deci_bps))
    } else {
      Ok(Self(deci_bps))
    }
  }

  /// Returns the raw `0.1 bps` integer (`0..=1023`).
  #[inline]
  pub const fn get(self) -> u16 {
    self.0
  }

  /// Returns `true` if the builder fee rate is zero.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }

  /// Converts this fee rate into a fixed-point [`I128X18`] (`units * 10^13`).
  #[inline]
  pub const fn to_x18(self) -> I128X18 {
    I128X18::from_raw((self.0 as i128) * Self::UNIT_X18)
  }

  /// Converts this fee rate into an exact base-10 [`Decimal`] fraction (`units * 10^-5`).
  #[inline]
  pub fn to_decimal(self) -> Decimal {
    Decimal::from_parts(u32::from(self.0), 0, 0, false, 5)
  }
}

impl From<BuilderFeeDeciBps> for u16 {
  #[inline]
  fn from(fee: BuilderFeeDeciBps) -> Self {
    fee.0
  }
}

impl TryFrom<u16> for BuilderFeeDeciBps {
  type Error = InvalidBuilderFeeError;

  #[inline]
  fn try_from(value: u16) -> Result<Self, InvalidBuilderFeeError> {
    Self::try_new(value)
  }
}

impl fmt::Display for BuilderFeeDeciBps {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

  impl Serialize for BuilderFeeDeciBps {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u16(self.0)
    }
  }

  impl<'de> Deserialize<'de> for BuilderFeeDeciBps {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      let raw = u16::deserialize(deserializer)?;
      Self::try_new(raw).map_err(|err| D::Error::custom(format_args!("{err}")))
    }
  }
};

/// 64-bit bit-packed Nado order nonce (`(recv_time_ms << 20) | (random_20bit & 0xF_FFFF)`).
///
/// Serialized strictly as a base-10 JSON string on the wire because `(recv_time_ms << 20)` exceeds
/// IEEE-754 double precision (`2^53 - 1`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct OrderNonce(u64);

impl OrderNonce {
  /// Mask for the lower 20 random entropy bits (`0xF_FFFF`).
  pub const RANDOM_BITS_MASK: u64 = 0xF_FFFF;

  /// Maximum representable 44-bit `recv_time_ms` value (`u64::MAX >> 20`).
  pub const MAX_RECV_TIME_MS: u64 = u64::MAX >> 20;

  /// Creates an [`OrderNonce`] from a raw 64-bit value.
  #[inline]
  pub const fn from_raw(raw: u64) -> Self {
    Self(raw)
  }

  /// Creates an [`OrderNonce`] from a raw 64-bit value, identical to [`Self::from_raw`].
  #[inline]
  pub const fn new(raw: u64) -> Self {
    Self(raw)
  }

  /// Packs a `recv_time` timestamp (Unix milliseconds) and 20-bit random nonce suffix.
  ///
  /// Rejects `recv_time > MAX_RECV_TIME_MS` or `random_20bit > 0xF_FFFF` rather than silently
  /// truncating bits.
  #[inline]
  pub const fn try_pack(
    recv_time: TimestampMs,
    random_20bit: u32,
  ) -> Result<Self, InvalidOrderNonceError> {
    let ms = recv_time.as_millis();
    if ms > Self::MAX_RECV_TIME_MS {
      return Err(InvalidOrderNonceError::RecvTimeOverflow(ms));
    }
    if (random_20bit as u64) > Self::RANDOM_BITS_MASK {
      return Err(InvalidOrderNonceError::RandomBitsOverflow(random_20bit));
    }
    Ok(Self((ms << 20) | (random_20bit as u64)))
  }

  /// Returns the raw 64-bit packed nonce.
  #[inline]
  pub const fn get(self) -> u64 {
    self.0
  }

  /// Extracts the upper 44-bit `recv_time` validity window timestamp in Unix milliseconds.
  #[inline]
  pub const fn recv_time_ms(self) -> TimestampMs {
    TimestampMs::new(self.0 >> 20)
  }

  /// Extracts the lower 20 random entropy bits.
  #[inline]
  pub const fn random_bits(self) -> u32 {
    (self.0 & Self::RANDOM_BITS_MASK) as u32
  }
}

impl From<u64> for OrderNonce {
  #[inline]
  fn from(raw: u64) -> Self {
    Self(raw)
  }
}

impl From<OrderNonce> for u64 {
  #[inline]
  fn from(nonce: OrderNonce) -> Self {
    nonce.0
  }
}

impl fmt::Display for OrderNonce {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for OrderNonce {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use crate::utils::serde::{deserialize_u64_str, serialize_u128_str};

  impl Serialize for OrderNonce {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serialize_u128_str(u128::from(self.0), serializer)
    }
  }

  impl<'de> Deserialize<'de> for OrderNonce {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserialize_u64_str(deserializer).map(Self)
    }
  }
};

/// Unpacked TWAP parameters stored inside [`OrderAppendix`] bits `64..128`.
///
/// Layout: bits `64..96` hold `slippage_x6`, and bits `96..128` hold `twap_times`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct TwapAppendixParams {
  /// Number of TWAP slice executions (bits `96..128`).
  twap_times: u32,
  /// Maximum per-slice slippage scaled by `10^6` (bits `64..96`).
  slippage_x6: u32,
}

impl TwapAppendixParams {
  /// Packs `twap_times` and `slippage_x6` into the 64-bit `OrderAppendix::value` payload.
  #[inline]
  pub const fn to_value_u64(self) -> u64 {
    ((self.twap_times as u64) << 32) | (self.slippage_x6 as u64)
  }

  /// Unpacks `twap_times` and `slippage_x6` from the 64-bit `OrderAppendix::value` payload.
  #[inline]
  pub const fn from_value_u64(value: u64) -> Self {
    Self {
      twap_times: (value >> 32) as u32,
      slippage_x6: value as u32,
    }
  }
}

/// 128-bit bit-packed Nado `Order.appendix` encoding version, margin mode, TIF, `reduce_only`,
/// trigger/TWAP mode, Builder Fee attribution, and mode-specific 64-bit payload.
///
/// Exact bit layout verified against `nado-rust-sdk`:
/// - `0..8` (8 bits): `version` (`1`)
/// - `8` (1 bit): `isolated` (`0` = cross margin, `1` = isolated margin)
/// - `9..11` (2 bits): `order_type` (`0` = Default/GTC, `1` = IOC, `2` = FOK, `3` = PostOnly)
/// - `11` (1 bit): `reduce_only` (`1` = reduce-only)
/// - `12..14` (2 bits): `trigger_type` (`0` = none, `1` = price trigger, `2` = TWAP, `3` = randomized TWAP)
/// - `14..38` (24 bits): `reserved` (`0`)
/// - `38..48` (10 bits): `builder_fee_rate` (`0.1 bps` units, `0..=1023`, `rate_x18 = units * 10^13`)
/// - `48..64` (16 bits): `builder_id` (`1..=65535`; `0` requires `builder_fee_rate == 0`)
/// - `64..128` (64 bits): `value` (isolated: `margin_x6`; TWAP: `[64..96] = slippage_x6`, `[96..128] = twap_times`)
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct OrderAppendix(u128);

impl OrderAppendix {
  /// Current Nado order appendix version (`1`).
  pub const CURRENT_VERSION: u8 = 1;

  /// Default cross-margin GTC appendix (`version = 1`, all flags zero).
  pub const DEFAULT_V1: Self = Self(Self::CURRENT_VERSION as u128);

  const VERSION_MASK: u128 = 0xFF;
  const ISOLATED_SHIFT: u32 = 8;
  const ORDER_TYPE_SHIFT: u32 = 9;
  const ORDER_TYPE_MASK: u128 = 0x3;
  const REDUCE_ONLY_SHIFT: u32 = 11;
  const TRIGGER_SHIFT: u32 = 12;
  const TRIGGER_MASK: u128 = 0x3;
  const RESERVED_SHIFT: u32 = 14;
  const RESERVED_MASK: u128 = 0xFF_FFFF;
  const BUILDER_FEE_SHIFT: u32 = 38;
  const BUILDER_FEE_MASK: u128 = 0x3FF;
  const BUILDER_ID_SHIFT: u32 = 48;
  const BUILDER_ID_MASK: u128 = 0xFFFF;
  const VALUE_SHIFT: u32 = 64;

  /// Wraps a raw 128-bit appendix integer without altering any bits.
  #[inline]
  pub const fn from_raw(raw: u128) -> Self {
    Self(raw)
  }

  /// Wraps a raw 128-bit appendix integer, identical to [`Self::from_raw`].
  #[inline]
  pub const fn new(raw: u128) -> Self {
    Self(raw)
  }

  /// Starts a typed [`OrderAppendixBuilder`] initialized with `version = 1` and default cross GTC.
  #[inline]
  pub const fn builder() -> OrderAppendixBuilder {
    OrderAppendixBuilder::new()
  }

  /// Returns the raw 128-bit integer value.
  #[inline]
  pub const fn raw(self) -> u128 {
    self.0
  }

  /// Returns the raw 128-bit integer value, identical to [`Self::raw`].
  #[inline]
  pub const fn get(self) -> u128 {
    self.0
  }

  /// Extracts the 8-bit appendix version (bits `0..8`).
  #[inline]
  pub const fn version(self) -> u8 {
    (self.0 & Self::VERSION_MASK) as u8
  }

  /// Returns `true` if isolated margin is enabled (bit `8`).
  #[inline]
  pub const fn is_isolated(self) -> bool {
    ((self.0 >> Self::ISOLATED_SHIFT) & 1) != 0
  }

  /// Extracts the 2-bit time-in-force [`OrderType`] (bits `9..11`).
  #[inline]
  pub const fn order_type(self) -> OrderType {
    match ((self.0 >> Self::ORDER_TYPE_SHIFT) & Self::ORDER_TYPE_MASK) as u8 {
      0 => OrderType::Default,
      1 => OrderType::ImmediateOrCancel,
      2 => OrderType::FillOrKill,
      _ => OrderType::PostOnly,
    }
  }

  /// Returns `true` if `reduce_only` is set (bit `11`).
  #[inline]
  pub const fn is_reduce_only(self) -> bool {
    ((self.0 >> Self::REDUCE_ONLY_SHIFT) & 1) != 0
  }

  /// Extracts the 2-bit [`TriggerKind`] (bits `12..14`).
  #[inline]
  pub const fn trigger_kind(self) -> TriggerKind {
    match ((self.0 >> Self::TRIGGER_SHIFT) & Self::TRIGGER_MASK) as u8 {
      0 => TriggerKind::None,
      1 => TriggerKind::Price,
      2 => TriggerKind::Twap,
      _ => TriggerKind::RandomizedTwap,
    }
  }

  /// Extracts the 24-bit reserved field (bits `14..38`; expected to be `0`).
  #[inline]
  pub const fn reserved_bits(self) -> u32 {
    ((self.0 >> Self::RESERVED_SHIFT) & Self::RESERVED_MASK) as u32
  }

  /// Extracts the 10-bit [`BuilderFeeDeciBps`] rate (bits `38..48`).
  #[inline]
  pub const fn builder_fee_rate(self) -> BuilderFeeDeciBps {
    BuilderFeeDeciBps(((self.0 >> Self::BUILDER_FEE_SHIFT) & Self::BUILDER_FEE_MASK) as u16)
  }

  /// Returns the builder fee rate converted directly to [`I128X18`] (`units * 10^13`).
  #[inline]
  pub const fn builder_fee_rate_x18(self) -> I128X18 {
    self.builder_fee_rate().to_x18()
  }

  /// Extracts the 16-bit [`BuilderId`] (bits `48..64`).
  #[inline]
  pub const fn builder_id(self) -> BuilderId {
    BuilderId::new(((self.0 >> Self::BUILDER_ID_SHIFT) & Self::BUILDER_ID_MASK) as u16)
  }

  /// Extracts the upper 64-bit `value` payload (bits `64..128`).
  #[inline]
  pub const fn value(self) -> u64 {
    (self.0 >> Self::VALUE_SHIFT) as u64
  }

  /// Returns the isolated margin collateral (`margin_x6`, 6 decimals) if `is_isolated()` is `true`.
  #[inline]
  pub const fn isolated_margin_x6(self) -> Option<u64> {
    if self.is_isolated() {
      Some(self.value())
    } else {
      None
    }
  }

  /// Returns the unpacked [`TwapAppendixParams`] if `trigger_kind()` is a TWAP mode.
  #[inline]
  pub const fn twap_params(self) -> Option<TwapAppendixParams> {
    match self.trigger_kind() {
      TriggerKind::Twap | TriggerKind::RandomizedTwap => {
        Some(TwapAppendixParams::from_value_u64(self.value()))
      }
      TriggerKind::None | TriggerKind::Price => None,
    }
  }

  /// Validates Nado protocol invariants on this packed appendix.
  ///
  /// Checks `version == 1`, `reserved == 0`, `builder_id == 0 => builder_fee_rate == 0`,
  /// non-conflicting isolated/TWAP payloads, and `TWAP => ImmediateOrCancel`.
  #[inline]
  pub const fn validate(self) -> Result<(), InvalidOrderAppendixError> {
    let version = self.version();
    if version != Self::CURRENT_VERSION {
      return Err(InvalidOrderAppendixError::UnsupportedVersion(version));
    }
    let reserved = self.reserved_bits();
    if reserved != 0 {
      return Err(InvalidOrderAppendixError::NonZeroReserved(reserved));
    }
    let fee = self.builder_fee_rate().get();
    if self.builder_id().is_none() && fee != 0 {
      return Err(InvalidOrderAppendixError::FeeWithoutBuilder(fee));
    }
    let is_twap = matches!(
      self.trigger_kind(),
      TriggerKind::Twap | TriggerKind::RandomizedTwap
    );
    if is_twap && self.is_isolated() {
      return Err(InvalidOrderAppendixError::IsolatedTwapConflict);
    }
    if is_twap && !self.order_type().is_immediate_or_cancel() {
      return Err(InvalidOrderAppendixError::TwapRequiresIoc(
        self.order_type(),
      ));
    }
    Ok(())
  }
}

impl Default for OrderAppendix {
  #[inline]
  fn default() -> Self {
    Self::DEFAULT_V1
  }
}

impl From<u128> for OrderAppendix {
  #[inline]
  fn from(raw: u128) -> Self {
    Self(raw)
  }
}

impl From<OrderAppendix> for u128 {
  #[inline]
  fn from(appendix: OrderAppendix) -> Self {
    appendix.0
  }
}

impl fmt::Display for OrderAppendix {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for OrderAppendix {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u128>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use crate::utils::serde::{deserialize_u128_str, serialize_u128_str};

  impl Serialize for OrderAppendix {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serialize_u128_str(self.0, serializer)
    }
  }

  impl<'de> Deserialize<'de> for OrderAppendix {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserialize_u128_str(deserializer).map(Self)
    }
  }
};

/// Checked `const`-capable builder for constructing a valid 128-bit [`OrderAppendix`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct OrderAppendixBuilder {
  version: u8,
  isolated: bool,
  order_type: OrderType,
  reduce_only: bool,
  trigger_kind: TriggerKind,
  builder_id: BuilderId,
  builder_fee_rate: BuilderFeeDeciBps,
  value: u64,
}

impl OrderAppendixBuilder {
  /// Creates a builder initialized to version `1`, cross margin, `OrderType::Default`, and zero
  /// builder fee.
  #[inline]
  pub const fn new() -> Self {
    Self {
      version: OrderAppendix::CURRENT_VERSION,
      isolated: false,
      order_type: OrderType::Default,
      reduce_only: false,
      trigger_kind: TriggerKind::None,
      builder_id: BuilderId::NONE,
      builder_fee_rate: BuilderFeeDeciBps::ZERO,
      value: 0,
    }
  }

  /// Sets the 8-bit appendix version (defaults to [`OrderAppendix::CURRENT_VERSION`]).
  #[inline]
  #[must_use]
  pub const fn version(mut self, version: u8) -> Self {
    self.version = version;
    self
  }

  /// Sets the 2-bit time-in-force [`OrderType`].
  #[inline]
  #[must_use]
  pub const fn order_type(mut self, order_type: OrderType) -> Self {
    self.order_type = order_type;
    self
  }

  /// Sets the `reduce_only` flag.
  #[inline]
  #[must_use]
  pub const fn reduce_only(mut self, reduce_only: bool) -> Self {
    self.reduce_only = reduce_only;
    self
  }

  /// Enables isolated margin mode with the given 6-decimal quote margin (`margin_x6`).
  #[inline]
  #[must_use]
  pub const fn isolated_margin_x6(mut self, margin_x6: u64) -> Self {
    self.isolated = true;
    self.value = margin_x6;
    self
  }

  /// Sets the 2-bit [`TriggerKind`] (`None`, `Price`, `Twap`, or `RandomizedTwap`).
  #[inline]
  #[must_use]
  pub const fn trigger_kind(mut self, trigger_kind: TriggerKind) -> Self {
    self.trigger_kind = trigger_kind;
    self
  }

  /// Configures a TWAP order (`TriggerKind::Twap` or `TriggerKind::RandomizedTwap`) with
  /// [`TwapAppendixParams`] and sets `order_type` to [`OrderType::ImmediateOrCancel`].
  #[inline]
  #[must_use]
  pub const fn twap(mut self, randomized: bool, params: TwapAppendixParams) -> Self {
    self.trigger_kind = if randomized {
      TriggerKind::RandomizedTwap
    } else {
      TriggerKind::Twap
    };
    self.order_type = OrderType::ImmediateOrCancel;
    self.value = params.to_value_u64();
    self
  }

  /// Attaches a registered [`BuilderId`] and [`BuilderFeeDeciBps`] fee rate.
  #[inline]
  #[must_use]
  pub const fn builder(mut self, builder_id: BuilderId, fee_rate: BuilderFeeDeciBps) -> Self {
    self.builder_id = builder_id;
    self.builder_fee_rate = fee_rate;
    self
  }

  /// Packs and validates the 128-bit [`OrderAppendix`].
  #[inline]
  pub const fn try_build(self) -> Result<OrderAppendix, InvalidOrderAppendixError> {
    let raw = (self.version as u128)
      | ((self.isolated as u128) << OrderAppendix::ISOLATED_SHIFT)
      | ((self.order_type.appendix_bits() as u128) << OrderAppendix::ORDER_TYPE_SHIFT)
      | ((self.reduce_only as u128) << OrderAppendix::REDUCE_ONLY_SHIFT)
      | ((self.trigger_kind.appendix_bits() as u128) << OrderAppendix::TRIGGER_SHIFT)
      | ((self.builder_fee_rate.get() as u128) << OrderAppendix::BUILDER_FEE_SHIFT)
      | ((self.builder_id.get() as u128) << OrderAppendix::BUILDER_ID_SHIFT)
      | ((self.value as u128) << OrderAppendix::VALUE_SHIFT);
    let appendix = OrderAppendix::from_raw(raw);
    match appendix.validate() {
      Ok(()) => Ok(appendix),
      Err(err) => Err(err),
    }
  }
}

impl Default for OrderAppendixBuilder {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// EVM chain identifier (`u64`) serialized strictly as a base-10 JSON string (`"57073"` /
/// `"763373"`), matching live `query?type=contracts` responses.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct ChainId(u64);

impl ChainId {
  /// Ink L2 Mainnet (`57073`).
  pub const INK_MAINNET: Self = Self(57_073);

  /// Ink Sepolia Testnet (`763373`).
  pub const INK_SEPOLIA: Self = Self(763_373);

  /// Creates a [`ChainId`] from a raw `u64`.
  #[inline]
  pub const fn new(id: u64) -> Self {
    Self(id)
  }

  /// Returns the raw numeric chain ID.
  #[inline]
  pub const fn get(self) -> u64 {
    self.0
  }
}

impl From<u64> for ChainId {
  #[inline]
  fn from(id: u64) -> Self {
    Self(id)
  }
}

impl From<ChainId> for u64 {
  #[inline]
  fn from(id: ChainId) -> Self {
    id.0
  }
}

impl fmt::Display for ChainId {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for ChainId {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use crate::utils::serde::{deserialize_u64_str, serialize_u128_str};

  impl Serialize for ChainId {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serialize_u128_str(u128::from(self.0), serializer)
    }
  }

  impl<'de> Deserialize<'de> for ChainId {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserialize_u64_str(deserializer).map(Self)
    }
  }
};

/// Unix epoch timestamp in **nanoseconds** (`i64`), serialized as a quoted base-10 JSON string
/// (for example, `market_liquidity.timestamp` and WebSocket `best_bid_offer.timestamp`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct TimestampNs(i64);

impl TimestampNs {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampNs`] from raw Unix nanoseconds.
  #[inline]
  pub const fn new(nanos: i64) -> Self {
    Self(nanos)
  }

  /// Returns the raw Unix nanoseconds value.
  #[inline]
  pub const fn as_nanos(self) -> i64 {
    self.0
  }

  /// Converts a non-negative nanosecond timestamp to whole Unix milliseconds, truncating toward
  /// zero. Returns `None` if negative.
  #[inline]
  pub const fn as_millis_trunc(self) -> Option<TimestampMs> {
    if self.0 < 0 {
      None
    } else {
      Some(TimestampMs::new((self.0 / 1_000_000) as u64))
    }
  }

  /// Converts a non-negative nanosecond timestamp to whole Unix seconds, truncating toward zero.
  /// Returns `None` if negative.
  #[inline]
  pub const fn as_secs_trunc(self) -> Option<TimestampSec> {
    if self.0 < 0 {
      None
    } else {
      Some(TimestampSec::new((self.0 / 1_000_000_000) as u64))
    }
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampNs {
  #[inline]
  fn from(nanos: i64) -> Self {
    Self(nanos)
  }
}

impl From<TimestampNs> for i64 {
  #[inline]
  fn from(ts: TimestampNs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampNs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampNs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use crate::utils::serde::{deserialize_i64_str, serialize_i128_str};

  impl Serialize for TimestampNs {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serialize_i128_str(i128::from(self.0), serializer)
    }
  }

  impl<'de> Deserialize<'de> for TimestampNs {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserialize_i64_str(deserializer).map(Self)
    }
  }
};

/// Unix epoch timestamp in **milliseconds** (`u64`), serialized as a quoted base-10 JSON string on
/// v1 / WebSocket auth payloads (and via `ts_ms_as_int` on v2 REST feeds).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct TimestampMs(u64);

impl TimestampMs {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampMs`] from raw Unix milliseconds.
  #[inline]
  pub const fn new(millis: u64) -> Self {
    Self(millis)
  }

  /// Returns the raw Unix milliseconds value.
  #[inline]
  pub const fn as_millis(self) -> u64 {
    self.0
  }

  /// Converts to whole Unix seconds, truncating toward zero.
  #[inline]
  pub const fn as_secs_trunc(self) -> TimestampSec {
    TimestampSec::new(self.0 / 1_000)
  }

  /// Converts to [`TimestampNs`], returning `None` on signed 64-bit overflow.
  #[inline]
  pub const fn to_nanos(self) -> Option<TimestampNs> {
    match self.0.checked_mul(1_000_000) {
      Some(ns) if ns <= i64::MAX as u64 => Some(TimestampNs::new(ns as i64)),
      _ => None,
    }
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<u64> for TimestampMs {
  #[inline]
  fn from(millis: u64) -> Self {
    Self(millis)
  }
}

impl From<TimestampMs> for u64 {
  #[inline]
  fn from(ts: TimestampMs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampMs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampMs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use crate::utils::serde::{deserialize_u64_str, serialize_u128_str};

  impl Serialize for TimestampMs {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serialize_u128_str(u128::from(self.0), serializer)
    }
  }

  impl<'de> Deserialize<'de> for TimestampMs {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserialize_u64_str(deserializer).map(Self)
    }
  }
};

/// Unix epoch timestamp in **seconds** (`u64`), serialized as a quoted base-10 JSON string on
/// v1 Gateway orders (`Order.expiration`) and Archive indexer records.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct TimestampSec(u64);

impl TimestampSec {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampSec`] from raw Unix seconds.
  #[inline]
  pub const fn new(secs: u64) -> Self {
    Self(secs)
  }

  /// Returns the raw Unix seconds value.
  #[inline]
  pub const fn as_secs(self) -> u64 {
    self.0
  }

  /// Converts to [`TimestampMs`], returning `None` on overflow.
  #[inline]
  pub const fn to_millis(self) -> Option<TimestampMs> {
    match self.0.checked_mul(1_000) {
      Some(ms) => Some(TimestampMs::new(ms)),
      None => None,
    }
  }

  /// Converts to [`TimestampNs`], returning `None` on signed 64-bit overflow.
  #[inline]
  pub const fn to_nanos(self) -> Option<TimestampNs> {
    match self.0.checked_mul(1_000_000_000) {
      Some(ns) if ns <= i64::MAX as u64 => Some(TimestampNs::new(ns as i64)),
      _ => None,
    }
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<u64> for TimestampSec {
  #[inline]
  fn from(secs: u64) -> Self {
    Self(secs)
  }
}

impl From<TimestampSec> for u64 {
  #[inline]
  fn from(ts: TimestampSec) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampSec {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampSec {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use crate::utils::serde::{deserialize_u64_str, serialize_u128_str};

  impl Serialize for TimestampSec {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serialize_u128_str(u128::from(self.0), serializer)
    }
  }

  impl<'de> Deserialize<'de> for TimestampSec {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserialize_u64_str(deserializer).map(Self)
    }
  }
};

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Nado product or market symbol (for example, `BTC-PERP`, `WETH`, `USDJPY-PERP`, or `USDT0`).
  Symbol
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// `0x`-prefixed hexadecimal EIP-712 signature payload (typically 65-byte ECDSA `r || s || v`,
  /// or variable-length EIP-1271 contract signature bytes).
  SignatureHex
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl SignatureHex {
  /// Validates and constructs a [`SignatureHex`] (`0x` followed by a non-empty even number of
  /// ASCII hexadecimal digits).
  #[inline]
  pub fn try_new(value: impl Into<Utf8Bytes>) -> Result<Self, InvalidSignatureHexError> {
    let s = value.into();
    if Self::is_valid_str(s.as_str()) {
      Ok(Self(s))
    } else {
      Err(InvalidSignatureHexError::new())
    }
  }

  /// Validates and constructs a [`SignatureHex`] from a borrowed string slice.
  #[inline]
  pub fn try_from_str(s: &str) -> Result<Self, InvalidSignatureHexError> {
    if Self::is_valid_str(s) {
      Ok(Self(Utf8Bytes::copy_from_str(s)))
    } else {
      Err(InvalidSignatureHexError::new())
    }
  }

  /// Returns `true` if `s` has a `0x` prefix followed by a non-empty even number of ASCII hex
  /// digits.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return false;
    };
    !hex.is_empty() && hex.len().is_multiple_of(2) && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if the stored string is valid `0x`-prefixed even-length hex.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }

  /// Returns `true` if the stored signature is a standard 65-byte ECDSA signature (`0x` + 130 hex
  /// digits).
  #[inline]
  pub fn is_standard_ecdsa(&self) -> bool {
    let Some(hex) = self
      .as_str()
      .strip_prefix("0x")
      .or_else(|| self.as_str().strip_prefix("0X"))
    else {
      return false;
    };
    hex.len() == 130 && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }
}
