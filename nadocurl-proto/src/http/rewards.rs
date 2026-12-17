//! Transport-blind Nado Rewards Service v1 REST operations (`/rewards/v1`).

use nadocurl_types::{
  EvmAddress, ThinVec, Utf8Bytes,
  rewards::{PointsLeaderboardEntry, RewardsSummary, XStockMetadata},
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_rewards_response},
  network::EndpointService,
  rate_limit::RateLimitBucket,
};

fn encode_rewards_get(path_and_query: Utf8Bytes) -> EncodedRequest {
  EncodedRequest::new(
    EndpointService::RewardsV1,
    HttpMethod::Get,
    path_and_query,
    EncodedBody::Empty,
    AuthRequirement::Public,
    RateLimitBucket::StandardIp,
    1,
    true,
  )
}

/// Fetches wallet-level rewards and points summary (`GET /rewards/v1/summary?address=...`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetRewardsSummary {
  /// Target wallet EVM address.
  address: EvmAddress,
}

impl HttpOperation for GetRewardsSummary {
  type Response = RewardsSummary;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_display("address", self.address);
    Ok(encode_rewards_get(utf8_from_string(
      query.finish("/summary"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_rewards_response(status, body, codec)
  }
}

/// Fetches paginated points leaderboard entries (`GET /rewards/v1/leaderboard`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetPointsLeaderboard {
  /// Optional incentive epoch filter.
  #[view(option, default(value = None))]
  epoch: Option<u32>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
  /// Optional pagination offset.
  #[view(option, default(value = None))]
  offset: Option<u64>,
}

impl HttpOperation for GetPointsLeaderboard {
  type Response = ThinVec<PointsLeaderboardEntry>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.limit == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "leaderboard limit must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    if let Some(epoch) = self.epoch {
      query.push_u64("epoch", u64::from(epoch));
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    if let Some(offset) = self.offset {
      query.push_u64("offset", offset);
    }
    Ok(encode_rewards_get(utf8_from_string(
      query.finish("/leaderboard"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_rewards_response(status, body, codec)
  }
}

/// Fetches tokenized equity (`xStocks`) issuer and session metadata (`GET /rewards/v1/xstocks`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetXStocksMetadata;

impl HttpOperation for GetXStocksMetadata {
  type Response = ThinVec<XStockMetadata>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_rewards_get(Utf8Bytes::from_static("/xstocks")))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_rewards_response(status, body, codec)
  }
}
