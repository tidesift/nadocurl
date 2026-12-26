//! Transport-blind Nado Gateway v2 (`/gateway/v2/assets`, `/gateway/v2/orderbook`) and Archive
//! v2 (`/archive/v2/tickers`, `/archive/v2/trades`, `/archive/v2/contracts`) human-readable
//! `Decimal` REST operations.

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::collections::BTreeMap;

use nadocurl_types::{
  ProductType, Symbol, ThinVec, Utf8Bytes,
  gateway::v2::{V2Asset, V2Contract, V2OrderBook, V2Ticker, V2Trade},
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_plain_json},
  network::EndpointService,
  rate_limit::RateLimitBucket,
};

fn encode_v2_get(
  service: EndpointService,
  path_and_query: Utf8Bytes,
  weight: u32,
) -> EncodedRequest {
  EncodedRequest::new(
    service,
    HttpMethod::Get,
    path_and_query,
    EncodedBody::Empty,
    AuthRequirement::Public,
    RateLimitBucket::StandardIp,
    weight,
    true,
  )
}

/// Lists all supported Nado assets (`GET /gateway/v2/assets`, IP weight `2`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetV2Assets;

impl HttpOperation for GetV2Assets {
  type Response = ThinVec<V2Asset>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_v2_get(
      EndpointService::GatewayV2,
      Utf8Bytes::from_static("/assets"),
      2,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_plain_json(status, body, codec)
  }
}

/// Fetches a human-readable L2 order book snapshot (`GET /v2/orderbook`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetV2OrderBook {
  /// Market ticker identifier (for example, `BTC-PERP_USDT0`).
  ticker_id: Symbol,
  /// Maximum levels per side (`depth > 0`).
  depth: u32,
}

impl HttpOperation for GetV2OrderBook {
  type Response = V2OrderBook;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.ticker_id.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "v2 orderbook ticker_id must not be empty",
      )));
    }
    if self.depth == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "v2 orderbook depth must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query
      .push_str("ticker_id", self.ticker_id.as_str())
      .push_u64("depth", u64::from(self.depth));
    Ok(encode_v2_get(
      EndpointService::GatewayV2,
      utf8_from_string(query.finish("/orderbook")),
      1,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_plain_json(status, body, codec)
  }
}

/// Fetches 24-hour market tickers (`GET /archive/v2/tickers`, IP weight `2`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetV2Tickers {
  /// Optional market class filter (`spot` or `perp`).
  #[view(option, default(value = None))]
  market: Option<ProductType>,
}

impl HttpOperation for GetV2Tickers {
  type Response = BTreeMap<Symbol, V2Ticker>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    if let Some(market) = self.market {
      query.push_str("market", market.as_str());
    }
    Ok(encode_v2_get(
      EndpointService::ArchiveV2,
      utf8_from_string(query.finish("/tickers")),
      2,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_plain_json(status, body, codec)
  }
}

/// Fetches recent executed trades for a ticker (`GET /archive/v2/trades`, IP weight
/// `2 + limit / 50`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetV2Trades {
  /// Market ticker identifier (for example, `BTC-PERP_USDT0`).
  ticker_id: Symbol,
  /// Optional maximum number of trades to return (defaults to `100`, capped at `500`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
  /// Optional upper trade ID cursor for pagination.
  #[view(option, default(value = None))]
  max_trade_id: Option<u64>,
}

impl HttpOperation for GetV2Trades {
  type Response = ThinVec<V2Trade>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.ticker_id.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "v2 trades ticker_id must not be empty",
      )));
    }
    if self.limit == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "v2 trades limit must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("ticker_id", self.ticker_id.as_str());
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    if let Some(max_trade_id) = self.max_trade_id {
      query.push_u64("max_trade_id", max_trade_id);
    }
    let effective_limit = self.limit.unwrap_or(100).min(500);
    let weight = 2_u32.saturating_add(effective_limit / 50);
    Ok(encode_v2_get(
      EndpointService::ArchiveV2,
      utf8_from_string(query.finish("/trades")),
      weight,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_plain_json(status, body, codec)
  }
}

/// Fetches perpetual and spot contract specifications (`GET /archive/v2/contracts`, IP weight `2`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetV2Contracts;

impl HttpOperation for GetV2Contracts {
  type Response = BTreeMap<Symbol, V2Contract>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_v2_get(
      EndpointService::ArchiveV2,
      Utf8Bytes::from_static("/contracts"),
      2,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_plain_json(status, body, codec)
  }
}
