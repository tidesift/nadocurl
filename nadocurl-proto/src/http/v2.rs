//! Transport-blind Nado Gateway v2 human-readable `Decimal` REST operations
//! (`/v2/assets`, `/v2/orderbook`, `/v2/tickers`, `/v2/trades`, `/v2/contracts`).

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

fn encode_v2_get(path_and_query: Utf8Bytes) -> EncodedRequest {
  EncodedRequest::new(
    EndpointService::GatewayV2,
    HttpMethod::Get,
    path_and_query,
    EncodedBody::Empty,
    AuthRequirement::Public,
    RateLimitBucket::StandardIp,
    1,
    true,
  )
}

/// Lists all supported Nado assets (`GET /v2/assets`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetV2Assets;

impl HttpOperation for GetV2Assets {
  type Response = ThinVec<V2Asset>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_v2_get(Utf8Bytes::from_static("/assets")))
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
    Ok(encode_v2_get(utf8_from_string(query.finish("/orderbook"))))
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

/// Fetches 24-hour market tickers (`GET /v2/tickers`).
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
    Ok(encode_v2_get(utf8_from_string(query.finish("/tickers"))))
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

/// Fetches recent executed trades for a ticker (`GET /v2/trades`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetV2Trades {
  /// Market ticker identifier (for example, `BTC-PERP_USDT0`).
  ticker_id: Symbol,
  /// Optional maximum number of trades to return.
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
    Ok(encode_v2_get(utf8_from_string(query.finish("/trades"))))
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

/// Fetches perpetual and spot contract specifications (`GET /v2/contracts`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetV2Contracts;

impl HttpOperation for GetV2Contracts {
  type Response = BTreeMap<Symbol, V2Contract>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_v2_get(Utf8Bytes::from_static("/contracts")))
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
