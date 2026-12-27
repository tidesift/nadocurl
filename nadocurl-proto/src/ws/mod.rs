//! Transport-blind Nado WebSocket session state machines and L2 order book synchronization.

/// Deterministic L2 order book state synchronized from `market_liquidity` snapshots and
/// `book_depth` nanosecond deltas.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod book;
/// Subscriptions WS (`/gateway/v1/subscribe`) and Gateway Execution WS (`/gateway/v1/ws` &
/// `/gateway/ws/v2`) session state machines.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod session;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use book::{BookApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use session::{
  GatewayWsVersion, WsGatewayConfig, WsGatewayDecodeFailure, WsGatewayDisposition,
  WsGatewayOutcome, WsGatewayProjectionError, WsGatewayReply, WsGatewayRequestInfo,
  WsGatewaySession, WsOutbound, WsSessionEvent, WsSubscriptionConfig, WsSubscriptionSession,
};
