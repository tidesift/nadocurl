//! Nado WebSocket models for Gateway Execution WS (`/gateway/v1/ws` & `/gateway/ws/v2`) and
//! Subscriptions WS (`/gateway/v1/subscribe`).
//!
//! Note: Nado's Subscriptions WS (`/gateway/v1/subscribe`) strictly requires RFC 7692
//! `Sec-WebSocket-Extensions: permessage-deflate` on the HTTP Upgrade handshake (omitting it
//! results in HTTP 403 Forbidden).

/// Gateway Execution WebSocket v1 (sequential) and v2 (concurrent ID-correlated) models.
pub mod gateway;

/// Subscriptions WebSocket stream selectors, authentication, acknowledgements, and push events.
pub mod subscribe;

pub use gateway::{WsGatewayRequest, WsGatewayResponse, WsV2GatewayRequest, WsV2GatewayResponse};
pub use subscribe::{
  StreamAuthenticationTx, WsAck, WsAuthRequest, WsBestBidOfferEvent, WsBookDepthEvent,
  WsCandlestickStream, WsEvent, WsFillEvent, WsFundingRateEvent, WsLatestCandlestickEvent,
  WsLiquidationEvent, WsListSubscriptionsRequest, WsMessage, WsOrderUpdateEvent,
  WsPositionChangeEvent, WsProductStream, WsStreamSpec, WsSubaccountStream, WsSubscribeRequest,
  WsSubscriptionCommand, WsSubscriptionsList, WsTradeEvent, WsUnsubscribeRequest,
};
