#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Transport-blind Sans-I/O protocol layer for Nado Exchange.
pub use nadocurl_proto as proto;
/// Pure Nado Exchange wire data models.
pub use nadocurl_types as types;
/// Shared HTTP and WebSocket transport layer (`tidecurl-transport`).
#[cfg(feature = "transport")]
#[cfg_attr(docsrs, doc(cfg(feature = "transport")))]
pub use tidecurl_transport as transport;

/// Synchronous and asynchronous HTTP clients for Nado Gateway, Archive, Trigger, and Rewards
/// REST APIs.
#[cfg(all(feature = "std", feature = "transport"))]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "transport"))))]
pub mod http;

/// Synchronous and asynchronous WebSocket clients for Nado Subscriptions
/// (`/gateway/v1/subscribe`) and Gateway Execution (`/gateway/v1/ws`, `/gateway/ws/v2`) APIs.
#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
)]
pub mod ws;

#[cfg(all(feature = "std", feature = "reqwest"))]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "reqwest"))))]
pub use http::ReqwestHttpClient;
#[cfg(all(feature = "std", feature = "ureq"))]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "ureq"))))]
pub use http::UreqHttpClient;
#[cfg(all(feature = "std", feature = "transport"))]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "transport"))))]
pub use http::{AsyncHttpClient, HttpClientError, HttpDisposition, SyncHttpClient};
#[cfg(feature = "transport")]
#[cfg_attr(docsrs, doc(cfg(feature = "transport")))]
pub use tidecurl_transport::FailedResponse;
#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
)]
pub use ws::{
  AsyncGatewayWsClient, AsyncWsClient, SyncGatewayWsClient, SyncWsClient, WsClientError,
  WsClientOptions,
};
#[cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub use ws::{TokioTungsteniteGatewayWsClient, TokioTungsteniteWsClient};
#[cfg(all(feature = "std", feature = "tungstenite", feature = "serde"))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub use ws::{TungsteniteGatewayWsClient, TungsteniteWsClient};

#[cfg(test)]
mod tests;
