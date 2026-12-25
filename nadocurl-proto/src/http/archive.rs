//! Transport-blind Nado Archive (Indexer) v1 operations (`POST /archive/v1`).

use nadocurl_types::{
  Empty, Utf8Bytes,
  archive::{
    ArchiveProductQuery, ArchiveProductsQuery, ArchiveQuery, ArchiveSnapshotsQuery,
    ArchiveSubaccountQuery, CandlesticksQuery, CandlesticksResponse, EventsQuery, EventsResponse,
    FundingRate, FundingRateHistory, HistoricalOrdersQuery, HistoricalOrdersResponse,
    IsolatedSubaccountsResponse, MarketSnapshotsQuery, MarketSnapshotsResponse, MatchesQuery,
    MatchesResponse, NlpSnapshotsResponse, OraclePricesResponse, PerpPricesResponse,
    PortfolioResponse, QuotePrice, SequencerBacklog,
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_plain_json},
  network::EndpointService,
  rate_limit::RateLimitBucket,
};

fn encode_archive_query<C: JsonCodec>(
  query: &ArchiveQuery,
  bucket: RateLimitBucket,
  weight: u32,
  codec: &C,
) -> Result<EncodedRequest, EncodeError> {
  let bytes = codec.encode_vec(query)?;
  Ok(EncodedRequest::new(
    EndpointService::ArchiveV1,
    HttpMethod::Post,
    Utf8Bytes::from_static(""),
    EncodedBody::Json(bytes),
    AuthRequirement::Public,
    bucket,
    weight,
    true,
  ))
}

/// Fetches historical OHLCV candlesticks (`candlesticks`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveCandlesticks {
  /// Candlestick query parameters.
  query: CandlesticksQuery,
}

impl From<CandlesticksQuery> for GetArchiveCandlesticks {
  #[inline]
  fn from(query: CandlesticksQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveCandlesticks {
  type Response = CandlesticksResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.limit() == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "candlesticks limit must be greater than zero",
      )));
    }
    encode_archive_query(
      &ArchiveQuery::Candlesticks(self.query),
      RateLimitBucket::StandardIp,
      2,
      codec,
    )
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

/// Fetches cached cross-chain / edge OHLCV candlesticks (`edge_candlesticks`, billed against the
/// `EdgeIp` 12,000/min bucket).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveEdgeCandlesticks {
  /// Candlestick query parameters.
  query: CandlesticksQuery,
}

impl From<CandlesticksQuery> for GetArchiveEdgeCandlesticks {
  #[inline]
  fn from(query: CandlesticksQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveEdgeCandlesticks {
  type Response = CandlesticksResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.limit() == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "edge_candlesticks limit must be greater than zero",
      )));
    }
    encode_archive_query(
      &ArchiveQuery::EdgeCandlesticks(self.query),
      RateLimitBucket::EdgeIp,
      1,
      codec,
    )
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

/// Fetches historical orders (`orders`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveOrders {
  /// Historical order filters and pagination cursors.
  query: HistoricalOrdersQuery,
}

impl From<HistoricalOrdersQuery> for GetArchiveOrders {
  #[inline]
  fn from(query: HistoricalOrdersQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveOrders {
  type Response = HistoricalOrdersResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_archive_query(
      &ArchiveQuery::Orders(self.query.clone()),
      RateLimitBucket::StandardIp,
      2,
      codec,
    )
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

/// Fetches executed trade matches (`matches`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveMatches {
  /// Match filters and pagination cursors.
  query: MatchesQuery,
}

impl From<MatchesQuery> for GetArchiveMatches {
  #[inline]
  fn from(query: MatchesQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveMatches {
  type Response = MatchesResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_archive_query(
      &ArchiveQuery::Matches(self.query.clone()),
      RateLimitBucket::StandardIp,
      2,
      codec,
    )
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

/// Fetches historical subaccount balance/funding/interest events (`events`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveEvents {
  /// Subaccount event filters and pagination cursors.
  query: EventsQuery,
}

impl From<EventsQuery> for GetArchiveEvents {
  #[inline]
  fn from(query: EventsQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveEvents {
  type Response = EventsResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_archive_query(
      &ArchiveQuery::Events(self.query.clone()),
      RateLimitBucket::StandardIp,
      2,
      codec,
    )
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

/// Fetches the latest funding rate for a single perpetual product (`funding_rate`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveFundingRate {
  /// Target perpetual product.
  query: ArchiveProductQuery,
}

impl From<ArchiveProductQuery> for GetArchiveFundingRate {
  #[inline]
  fn from(query: ArchiveProductQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveFundingRate {
  type Response = FundingRate;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_archive_query(
      &ArchiveQuery::FundingRate(self.query),
      RateLimitBucket::StandardIp,
      1,
      codec,
    )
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

/// Fetches latest funding rates for multiple products (`funding_rates`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveFundingRates {
  /// Target perpetual product IDs (must be non-empty).
  query: ArchiveProductsQuery,
}

impl From<ArchiveProductsQuery> for GetArchiveFundingRates {
  #[inline]
  fn from(query: ArchiveProductsQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveFundingRates {
  type Response = FundingRateHistory;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.product_ids().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "funding_rates product_ids must not be empty",
      )));
    }
    let weight = u32::try_from(self.query.product_ids().len()).unwrap_or(u32::MAX);
    encode_archive_query(
      &ArchiveQuery::FundingRates(self.query.clone()),
      RateLimitBucket::StandardIp,
      weight,
      codec,
    )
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

/// Fetches latest oracle prices for multiple products (`oracle_price`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveOraclePrices {
  /// Target product IDs (must be non-empty).
  query: ArchiveProductsQuery,
}

impl From<ArchiveProductsQuery> for GetArchiveOraclePrices {
  #[inline]
  fn from(query: ArchiveProductsQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveOraclePrices {
  type Response = OraclePricesResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.product_ids().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "oracle_price product_ids must not be empty",
      )));
    }
    encode_archive_query(
      &ArchiveQuery::OraclePrice(self.query.clone()),
      RateLimitBucket::EdgeIp,
      1,
      codec,
    )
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

/// Fetches latest perpetual index and mark prices (`perp_prices`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchivePerpPrices {
  /// Target perpetual product IDs (must be non-empty).
  query: ArchiveProductsQuery,
}

impl From<ArchiveProductsQuery> for GetArchivePerpPrices {
  #[inline]
  fn from(query: ArchiveProductsQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchivePerpPrices {
  type Response = PerpPricesResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.product_ids().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "perp_prices product_ids must not be empty",
      )));
    }
    encode_archive_query(
      &ArchiveQuery::PerpPrices(self.query.clone()),
      RateLimitBucket::EdgeIp,
      1,
      codec,
    )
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

/// Fetches historical exchange-wide market snapshots (`market_snapshots`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveMarketSnapshots {
  /// Snapshot interval and optional product filter.
  query: MarketSnapshotsQuery,
}

impl From<MarketSnapshotsQuery> for GetArchiveMarketSnapshots {
  #[inline]
  fn from(query: MarketSnapshotsQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveMarketSnapshots {
  type Response = MarketSnapshotsResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.interval().granularity() == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "market_snapshots granularity must be greater than zero",
      )));
    }
    encode_archive_query(
      &ArchiveQuery::MarketSnapshots(self.query.clone()),
      RateLimitBucket::StandardIp,
      2,
      codec,
    )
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

/// Fetches historical NLP vault snapshots (`nlp_snapshots`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveNlpSnapshots {
  /// Snapshot interval and window bounds.
  query: ArchiveSnapshotsQuery,
}

impl From<ArchiveSnapshotsQuery> for GetArchiveNlpSnapshots {
  #[inline]
  fn from(query: ArchiveSnapshotsQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveNlpSnapshots {
  type Response = NlpSnapshotsResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.granularity() == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "nlp_snapshots granularity must be greater than zero",
      )));
    }
    encode_archive_query(
      &ArchiveQuery::NlpSnapshots(self.query),
      RateLimitBucket::StandardIp,
      2,
      codec,
    )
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

/// Fetches a subaccount portfolio summary (`portfolio`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchivePortfolio {
  /// Target 32-byte subaccount.
  query: ArchiveSubaccountQuery,
}

impl From<ArchiveSubaccountQuery> for GetArchivePortfolio {
  #[inline]
  fn from(query: ArchiveSubaccountQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchivePortfolio {
  type Response = PortfolioResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_archive_query(
      &ArchiveQuery::Portfolio(self.query),
      RateLimitBucket::StandardIp,
      5,
      codec,
    )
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

/// Fetches derived isolated subaccounts for a parent cross subaccount (`isolated_subaccounts`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetArchiveIsolatedSubaccounts {
  /// Parent cross-margin subaccount.
  query: ArchiveSubaccountQuery,
}

impl From<ArchiveSubaccountQuery> for GetArchiveIsolatedSubaccounts {
  #[inline]
  fn from(query: ArchiveSubaccountQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetArchiveIsolatedSubaccounts {
  type Response = IsolatedSubaccountsResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_archive_query(
      &ArchiveQuery::IsolatedSubaccounts(self.query),
      RateLimitBucket::StandardIp,
      2,
      codec,
    )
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

/// Fetches the USD reference price of the quote asset `USDT0` (`quote_price`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetArchiveQuotePrice;

impl HttpOperation for GetArchiveQuotePrice {
  type Response = QuotePrice;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_archive_query(
      &ArchiveQuery::QuotePrice(Empty),
      RateLimitBucket::EdgeIp,
      1,
      codec,
    )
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

/// Fetches on-chain settlement queue status (`sequencer_backlog`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetArchiveSequencerBacklog;

impl HttpOperation for GetArchiveSequencerBacklog {
  type Response = SequencerBacklog;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_archive_query(
      &ArchiveQuery::SequencerBacklog(Empty),
      RateLimitBucket::StandardIp,
      1,
      codec,
    )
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
