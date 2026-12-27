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

/// Pure Nado Exchange wire data models.
pub use nadocurl_types as types;

/// Zero-crypto EIP-712 signing domain, per-product vs. endpoint `verifyingContract` derivation,
/// signer roles, and signable payload seams.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod auth;
/// Validated multi-tier Ink L2 REST/WS endpoint configuration and WebSocket handshake
/// requirements.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod endpoints;
/// Protocol encoding, decoding, signing, endpoint validation, and WebSocket errors.
pub mod error;
/// Transport-blind Nado REST operations across Gateway v1/v2, Archive v1, Trigger v1, and
/// Rewards v1.
pub mod http;
/// Nado Ink L2 environments, routing tiers, logical services, EIP-712 constants, and limits.
pub mod network;
/// Dual-window (10 s + 1 min) IP, Edge, and Wallet rate-limit accounting and header parsing.
pub mod rate_limit;
/// Transport-blind Nado WebSocket session state machines and L2 order book synchronization.
pub mod ws;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use auth::{
  Eip712Domain, Eip712PrimaryType, NadoSignPayload, NadoSignRequest, NadoSigner, OrderSignPayload,
  SignerRole, sign_add_order_signer, sign_burn_nlp, sign_cancel_orders, sign_cancel_product_orders,
  sign_delete_order_signer, sign_link_signer, sign_liquidate_subaccount, sign_list_trigger_orders,
  sign_mint_nlp, sign_place_order, sign_stream_authentication, sign_transfer_quote,
  sign_transfer_quote_v2, sign_update_dependency, sign_withdraw_collateral,
  sign_withdraw_collateral_v2,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use endpoints::{EndpointOptions, Endpoints, WsHandshakeRequirement};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiErrorResponse, DecodeError, WsProtocolError, WsServerError};
pub use error::{EncodeError, EndpointConfigError, EndpointUrlField, SigningError};
pub use http::{AuthRequirement, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use http::{DefaultJsonCodec, HttpOperation, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use http::{EncodedBody, EncodedRequest, QueryBuilder};
pub use network::{EndpointService, EndpointTier, Environment};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use rate_limit::{DualWindowBudget, RateLimitTracker};
pub use rate_limit::{NadoResponseHeaders, RateLimitBucket};
pub use tidecurl_utils::{ClockOffsetTracker, SlidingWindowConfig};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ws::{BookApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use ws::{
  GatewayWsVersion, WsGatewayConfig, WsGatewayDecodeFailure, WsGatewayDisposition,
  WsGatewayOutcome, WsGatewayProjectionError, WsGatewayReply, WsGatewayRequestInfo,
  WsGatewaySession, WsOutbound, WsSessionEvent, WsSubscriptionConfig, WsSubscriptionSession,
};

#[cfg(test)]
mod tests;
