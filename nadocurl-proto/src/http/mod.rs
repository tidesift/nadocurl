//! Transport-blind Nado REST operations across Gateway v1 (queries, Edge queries, signed
//! executes), Gateway v2, Archive v1/v2, Trigger v1, and Rewards v1.

/// Archive (Indexer) v1 historical market and account query operations (`POST /archive/v1`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod archive;
/// Gateway v1 signed execute operations (`POST /gateway/v1/execute`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod execute;
/// Gateway v1 read-only queries (`POST /gateway/v1/query` and cached `/edge/query`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod gateway;
/// Core `HttpOperation` trait, `EncodedRequest`, and uniform response/error decoders.
pub mod operation;
/// Rewards Service v1 points, leaderboard, and xStocks operations (`POST /rewards/v1` and
/// `GET /rewards/v1/xstocks/markets`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod rewards;
/// Trigger Service v1 conditional TP/SL and TWAP operations (`POST /trigger/v1/*`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod trigger;
/// Gateway v2 (`/gateway/v2/*`) and Archive v2 (`/archive/v2/*`) human-readable `Decimal` REST
/// operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod v2;

pub use operation::AuthRequirement;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use operation::EncodedRequest;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use operation::{
  HttpOperation, decode_gateway_response, decode_gateway_void, decode_nado_error,
  decode_plain_json, decode_rewards_response,
};
pub use tidecurl_utils::HttpMethod;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use tidecurl_utils::{DefaultJsonCodec, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use tidecurl_utils::{EncodedBody, QueryBuilder};
