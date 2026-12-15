//! Error codes, uniform Nado Gateway response envelopes, and parse/validation errors.

use core::fmt;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;
use vitrina::View;

use crate::enums::OrderType;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{enums::ResponseStatus, ids::SignatureHex};

/// Transparent numeric Nado Gateway / sequencer error code (`i32`).
///
/// Covers documented HTTP, rate-limit, authentication, order-validation, risk-engine, and Builder
/// Fee codes via associated constants while accepting unknown future codes losslessly.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct ErrorCode(i32);

impl ErrorCode {
  // HTTP / transport codes
  /// HTTP 400 Bad Request (`400`).
  pub const BAD_REQUEST: Self = Self(400);
  /// HTTP 401 Unauthorized (`401`).
  pub const UNAUTHORIZED: Self = Self(401);
  /// HTTP 403 Forbidden (`403`; also returned when `permessage-deflate` is omitted on WS upgrade).
  pub const FORBIDDEN: Self = Self(403);
  /// HTTP 404 Not Found (`404`).
  pub const NOT_FOUND: Self = Self(404);
  /// HTTP 429 Rate Limited (`429`).
  pub const RATE_LIMITED: Self = Self(429);
  /// HTTP 500 Internal Server Error (`500`).
  pub const INTERNAL_SERVER_ERROR: Self = Self(500);

  // Gateway & sequencer engine codes
  /// IP or wallet rate-limit bucket exhausted (`1000`).
  pub const RATE_LIMIT_EXCEEDED: Self = Self(1000);
  /// Invalid EIP-712 signature or signer mismatch (`2000`).
  pub const INVALID_SIGNATURE: Self = Self(2000);
  /// Stale, replayed, or out-of-window nonce (`2001`).
  pub const INVALID_NONCE: Self = Self(2001);
  /// Malformed or rejected order parameters (`2002`).
  pub const INVALID_ORDER_PARAMS: Self = Self(2002);
  /// Unknown or unsupported product ID (`2003`).
  pub const INVALID_PRODUCT: Self = Self(2003);
  /// Insufficient cross or isolated margin health (`2006`).
  pub const INSUFFICIENT_HEALTH: Self = Self(2006);
  /// Target order digest not found (`2007`).
  pub const ORDER_NOT_FOUND: Self = Self(2007);
  /// Reduce-only order cannot reduce an existing position (`2008`).
  pub const REDUCE_ONLY_FAILED: Self = Self(2008);
  /// Post-only order would immediately cross the book (`2009`).
  pub const POST_ONLY_WOULD_CROSS: Self = Self(2009);
  /// Fill-or-kill order could not be completely filled (`2010`).
  pub const FOK_UNFILLED: Self = Self(2010);
  /// Maximum 500 open orders per product per subaccount exceeded (`2011`).
  pub const MAX_OPEN_ORDERS_EXCEEDED: Self = Self(2011);
  /// Invalid subaccount bytes or state (`2012`).
  pub const INVALID_SUBACCOUNT: Self = Self(2012);
  /// Expired or invalid order expiration timestamp (`2013`).
  pub const INVALID_EXPIRATION: Self = Self(2013);
  /// Order price is not aligned to `price_increment_x18` (`2014`).
  pub const INVALID_PRICE_INCREMENT: Self = Self(2014);
  /// Order size is not aligned to `size_increment` (`2015`).
  pub const INVALID_SIZE_INCREMENT: Self = Self(2015);
  /// Order size is below `min_size` (`2016`).
  pub const BELOW_MIN_SIZE: Self = Self(2016);
  /// Order would self-trade (`2017`).
  pub const SELF_TRADE: Self = Self(2017);
  /// Linked signer authorization error or limit exceeded (`2020`).
  pub const INVALID_LINKED_SIGNER: Self = Self(2020);
  /// Delegated order signer authorization error (`2021`).
  pub const INVALID_ORDER_SIGNER: Self = Self(2021);
  /// Maximum 25 pending trigger orders per product per subaccount exceeded (`2030`).
  pub const MAX_PENDING_TRIGGERS_EXCEEDED: Self = Self(2030);
  /// Invalid isolated margin collateral or mode (`2040`).
  pub const ISOLATED_MARGIN_INVALID: Self = Self(2040);
  /// Open interest cap reached for this product (`2050`).
  pub const MAX_OPEN_INTEREST_EXCEEDED: Self = Self(2050);
  /// NLP vault shares are locked and cannot yet be burned (`2060`).
  pub const NLP_LOCKED: Self = Self(2060);
  /// Invalid Builder ID or non-zero `builder_fee_rate` with `builder_id == 0` (`2118`).
  pub const INVALID_BUILDER: Self = Self(2118);

  /// Creates an [`ErrorCode`] from its raw numeric code.
  #[inline]
  pub const fn new(code: i32) -> Self {
    Self(code)
  }

  /// Returns the raw numeric error code.
  #[inline]
  pub const fn get(self) -> i32 {
    self.0
  }

  /// Returns `true` if this code represents rate limiting (`429` or `1000`).
  #[inline]
  pub const fn is_rate_limit(self) -> bool {
    matches!(self.0, 429 | 1000)
  }

  /// Returns `true` if this code represents an authentication or signer rejection.
  #[inline]
  pub const fn is_auth_error(self) -> bool {
    matches!(self.0, 401 | 403 | 2000 | 2020 | 2021)
  }

  /// Returns `true` if this code is `2118 InvalidBuilder`.
  #[inline]
  pub const fn is_builder_error(self) -> bool {
    self.0 == Self::INVALID_BUILDER.0
  }
}

impl From<i32> for ErrorCode {
  #[inline]
  fn from(code: i32) -> Self {
    Self(code)
  }
}

impl From<ErrorCode> for i32 {
  #[inline]
  fn from(code: ErrorCode) -> Self {
    code.0
  }
}

impl fmt::Display for ErrorCode {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

/// Empty payload placeholder for void Nado Gateway executes and null acknowledgements.
///
/// Accepts `null` or `{}` on deserialization (rejecting unknown keys under `strict-serde`) and
/// serializes as `{}`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct Empty;

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for Empty {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let map = serializer.serialize_map(Some(0))?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for Empty {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct EmptyVisitor;

      impl<'de> Visitor<'de> for EmptyVisitor {
        type Value = Empty;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("null or an empty JSON object")
        }

        fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          #[cfg(feature = "strict-serde")]
          {
            struct RejectKey;

            impl Visitor<'_> for RejectKey {
              type Value = ();

              fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("no fields")
              }

              fn visit_str<E: DeError>(self, key: &str) -> Result<(), E> {
                Err(E::unknown_field(key, &[]))
              }
            }

            struct RejectKeySeed;

            impl<'de> serde::de::DeserializeSeed<'de> for RejectKeySeed {
              type Value = ();

              fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
                deserializer.deserialize_str(RejectKey)
              }
            }

            if map.next_key_seed(RejectKeySeed)?.is_some() {
              return Err(A::Error::custom("unexpected field in empty object"));
            }
          }
          #[cfg(not(feature = "strict-serde"))]
          while map
            .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
            .is_some()
          {}
          Ok(Empty)
        }
      }

      deserializer.deserialize_any(EmptyVisitor)
    }
  }
};

/// Structured error extracted from a failed [`GatewayResponse`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("Nado API error ({code:?}): {message}")]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct ApiError {
  /// Optional numeric Nado error code.
  code: Option<ErrorCode>,
  /// Human-readable server error message.
  #[view(new(into), get(const = false))]
  message: Utf8Bytes,
  /// Optional echoed Gateway `request_type`.
  #[view(default, get(const = false))]
  request_type: Option<Utf8Bytes>,
}

/// Uniform Nado Gateway REST & WS response envelope
/// (`{"status": "success"|"failure", "data"?, "request_type"?, "error"?, "error_code"?, "signature"?, "id"?}`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct GatewayResponse<T> {
  /// Envelope status (`"success"` or `"failure"`).
  status: ResponseStatus,
  /// Typed response payload when `status == "success"`.
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<T>,
  /// Echoed request type name (for example, `"query_contracts"` or `"execute_place_order"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  request_type: Option<Utf8Bytes>,
  /// Human-readable error message when `status == "failure"`.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<Utf8Bytes>,
  /// Numeric Nado error code when `status == "failure"`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error_code: Option<ErrorCode>,
  /// Optional echoed execute signature on Gateway execute responses.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signature: Option<SignatureHex>,
  /// Optional client-supplied correlation identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
}

/// Alias for [`GatewayResponse`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub type ResponseEnvelope<T> = GatewayResponse<T>;

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> GatewayResponse<T> {
  /// Constructs a successful response envelope carrying `data`.
  #[inline]
  pub const fn success(data: T) -> Self {
    Self {
      status: ResponseStatus::Success,
      data: Some(data),
      request_type: None,
      error: None,
      error_code: None,
      signature: None,
      id: None,
    }
  }

  /// Constructs a failed response envelope carrying an optional [`ErrorCode`] and message.
  #[inline]
  pub fn failure(error_code: Option<ErrorCode>, error: impl Into<Utf8Bytes>) -> Self {
    Self {
      status: ResponseStatus::Failure,
      data: None,
      request_type: None,
      error: Some(error.into()),
      error_code,
      signature: None,
      id: None,
    }
  }

  /// Returns `true` if `status` is [`ResponseStatus::Success`].
  #[inline]
  pub const fn is_success(&self) -> bool {
    self.status.is_success()
  }

  /// Returns `true` if `status` is [`ResponseStatus::Failure`].
  #[inline]
  pub const fn is_failure(&self) -> bool {
    self.status.is_failure()
  }

  /// Extracts `Ok(data)` on `success` when `data` is present, or [`EnvelopeError`] otherwise.
  #[inline]
  pub fn into_data(self) -> Result<T, EnvelopeError> {
    match self.status {
      ResponseStatus::Success => self.data.ok_or(EnvelopeError::MissingData),
      ResponseStatus::Failure => match self.error {
        Some(message) => Err(EnvelopeError::Api(ApiError {
          code: self.error_code,
          message,
          request_type: self.request_type,
        })),
        None => Err(EnvelopeError::UnexpectedFailureStatus),
      },
    }
  }

  /// Extracts `Ok(Option<T>)` on `success` (supporting void executes) or [`EnvelopeError`] on
  /// `failure`.
  #[inline]
  pub fn into_optional_data(self) -> Result<Option<T>, EnvelopeError> {
    match self.status {
      ResponseStatus::Success => Ok(self.data),
      ResponseStatus::Failure => match self.error {
        Some(message) => Err(EnvelopeError::Api(ApiError {
          code: self.error_code,
          message,
          request_type: self.request_type,
        })),
        None => Err(EnvelopeError::UnexpectedFailureStatus),
      },
    }
  }
}

/// Error returned when unwrapping a [`GatewayResponse`] envelope.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum EnvelopeError {
  /// The server returned `status: "failure"` with an error message.
  #[error(transparent)]
  Api(#[from] ApiError),
  /// The server returned `status: "success"` without a `data` payload where one was expected.
  #[error("Nado API returned status success with no data payload")]
  MissingData,
  /// The server returned `status: "failure"` without an error message.
  #[error("Nado API returned status failure with no error message")]
  UnexpectedFailureStatus,
}

/// Error returned when parsing a [`Decimal`](crate::fixed::Decimal) fails.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("invalid decimal value: {0}")]
pub struct ParseDecimalError(rust_decimal::Error);

impl ParseDecimalError {
  #[inline]
  pub(crate) const fn new(inner: rust_decimal::Error) -> Self {
    Self(inner)
  }
}

/// Error returned when converting losslessly between [`Decimal`](crate::fixed::Decimal) and
/// `x18` fixed-point integers (`I128X18` / `U128X18`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[non_exhaustive]
pub enum FixedConversionError {
  /// Value exceeds the target numeric range.
  #[error("fixed-point conversion overflow")]
  Overflow,
  /// Decimal has non-zero fractional digits beyond the 18-decimal `x18` scale.
  #[error("decimal scale {0} exceeds 18 fractional digits")]
  ExcessPrecision(u32),
  /// Unsigned `U128X18` conversion rejected a negative decimal value.
  #[error("cannot convert negative decimal into unsigned U128X18")]
  NegativeValue,
}

/// Error returned when parsing a closed enumeration from a wire string or integer fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid value for {expected}")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct ParseEnumError {
  /// Name of the target enumeration type.
  expected: &'static str,
}

impl ParseEnumError {
  /// Creates a [`ParseEnumError`] naming the expected enum type.
  #[inline]
  pub const fn new(expected: &'static str) -> Self {
    Self { expected }
  }
}

/// Error returned when parsing a fixed-width `0x`-prefixed hexadecimal byte array fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid hex bytes: expected 0x prefix followed by {expected_bytes} bytes")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct InvalidHexBytesError {
  /// Expected byte length (for example, `20` for `EvmAddress` or `32` for `Subaccount`).
  expected_bytes: usize,
}

impl InvalidHexBytesError {
  /// Creates an [`InvalidHexBytesError`] for `expected_bytes`.
  #[inline]
  pub const fn new(expected_bytes: usize) -> Self {
    Self { expected_bytes }
  }
}

/// Error returned when constructing a [`Subaccount`](crate::ids::Subaccount) from an owner address
/// and UTF-8 name string fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[non_exhaustive]
pub enum InvalidSubaccountNameError {
  /// UTF-8 byte length exceeds the 12-byte suffix capacity.
  #[error("subaccount name length {0} exceeds 12 bytes")]
  TooLong(usize),
  /// Subaccount name contained an embedded NUL byte (`\0`).
  #[error("subaccount name must not contain interior NUL bytes")]
  InteriorNul,
}

/// Error returned when constructing a [`BuilderFeeDeciBps`](crate::ids::BuilderFeeDeciBps) above
/// `1023` (`102.3 bps`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid builder fee {value}: must be in 0..=1023 (0.1 bps units)")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct InvalidBuilderFeeError {
  /// Rejected raw fee value.
  value: u16,
}

impl InvalidBuilderFeeError {
  /// Creates an [`InvalidBuilderFeeError`] for `value`.
  #[inline]
  pub const fn new(value: u16) -> Self {
    Self { value }
  }
}

/// Error returned when packing an [`OrderNonce`](crate::ids::OrderNonce) fails range validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[non_exhaustive]
pub enum InvalidOrderNonceError {
  /// `recv_time_ms` exceeds the 44-bit capacity (`u64::MAX >> 20`).
  #[error("order nonce recv_time_ms {0} exceeds 44-bit maximum")]
  RecvTimeOverflow(u64),
  /// Random entropy bits exceed the 20-bit capacity (`0xF_FFFF`).
  #[error("order nonce random bits {0} exceed 20-bit maximum (0xF_FFFF)")]
  RandomBitsOverflow(u32),
}

/// Error returned when validating or building an [`OrderAppendix`](crate::ids::OrderAppendix).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[non_exhaustive]
pub enum InvalidOrderAppendixError {
  /// Appendix version is unsupported (expected `1`).
  #[error("unsupported order appendix version {0} (expected 1)")]
  UnsupportedVersion(u8),
  /// Reserved bits `14..38` must be zero.
  #[error("order appendix reserved bits must be zero (got {0:#x})")]
  NonZeroReserved(u32),
  /// Non-zero `builder_fee_rate` requires a non-zero `builder_id` (Nado error `2118`).
  #[error("order appendix builder_fee_rate {0} requires a non-zero builder_id")]
  FeeWithoutBuilder(u16),
  /// Isolated margin and TWAP modes share bits `64..128` and cannot both be set.
  #[error("order appendix cannot combine isolated margin with TWAP trigger mode")]
  IsolatedTwapConflict,
  /// TWAP orders require `OrderType::ImmediateOrCancel`.
  #[error("TWAP order appendix requires OrderType::ImmediateOrCancel (got {0})")]
  TwapRequiresIoc(OrderType),
}

/// Error returned when validating a [`SignatureHex`](crate::ids::SignatureHex) fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid hex signature: expected 0x prefix followed by non-empty even hex digits")]
#[view(view = copy)]
pub struct InvalidSignatureHexError;

impl InvalidSignatureHexError {
  /// Creates a new [`InvalidSignatureHexError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}
