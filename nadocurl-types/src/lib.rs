#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(any(feature = "std", feature = "alloc"))]
#[inline]
pub(crate) fn utf8_from_string(s: std::string::String) -> packvec::Utf8Bytes {
  #[cfg(target_has_atomic = "ptr")]
  {
    packvec::Utf8Bytes::from(s)
  }
  #[cfg(not(target_has_atomic = "ptr"))]
  {
    packvec::Utf8Bytes::copy_from_str(s.as_str())
  }
}

#[macro_use]
mod macros;

#[cfg(feature = "serde")]
mod utils;

/// Archive (Indexer) v1 query requests and historical market/account response models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod archive;

/// Closed and open protocol enumerations for Nado REST and WebSocket APIs.
pub mod enums;

/// Error codes, uniform Gateway response envelopes, and parse/validation errors.
pub mod error;

/// Exact base-10 [`Decimal`] seam and lossless `x18` fixed-point wire types ([`I128X18`], [`U128X18`]).
pub mod fixed;

/// Gateway v1 (queries & signed executes) and v2 (human-readable market data) REST models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod gateway;

/// Strongly-typed Nado identifiers, 32-byte subaccounts, 128-bit `OrderAppendix`, `OrderNonce`,
/// chain IDs, and unit-explicit timestamps.
pub mod ids;

/// Rewards Service v1 wire models (points, epochs, leaderboards, xStocks metadata).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod rewards;

/// Trigger Service v1 models for conditional TP/SL, TWAP, and dependent orders.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod trigger;

/// WebSocket models for Gateway Execution WS v1/v2 and Subscriptions WS (`/gateway/v1/subscribe`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod ws;

pub use enums::{
  CandlestickGranularity, HealthKind, OrderSide, OrderType, PositionDirection, ProductType,
  ResponseStatus, TriggerKind, WsMethod,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use enums::{
  OrderUpdateReason, SequencerStatus, TradingStatus, TriggerOrderStatus, TxType, WsStreamType,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiError, EnvelopeError, GatewayResponse, ResponseEnvelope};
pub use error::{
  Empty, ErrorCode, FixedConversionError, InvalidBuilderFeeError, InvalidHexBytesError,
  InvalidOrderAppendixError, InvalidOrderNonceError, InvalidSignatureHexError,
  InvalidSubaccountNameError, ParseDecimalError, ParseEnumError,
};
pub use fixed::{Decimal, I128X18, U128X18, X18_DECIMALS, X18_SCALE_I128, X18_SCALE_U128};
pub use ids::{
  BuilderFeeDeciBps, BuilderId, ChainId, EvmAddress, OrderAppendix, OrderAppendixBuilder,
  OrderDigest, OrderNonce, ProductId, Subaccount, TimestampMs, TimestampNs, TimestampSec,
  TwapAppendixParams, TxHash,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ids::{SignatureHex, Symbol};
pub use packvec::{ThinVec, Utf8Bytes};

#[cfg(test)]
mod tests;
