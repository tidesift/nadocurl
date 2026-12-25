//! Transport-blind Nado Rewards Service v1 REST operations (`POST /rewards/v1` and
//! `GET /rewards/v1/xstocks/markets`).

use nadocurl_types::{
  EvmAddress, ThinVec, Utf8Bytes,
  rewards::{
    NadoPointsQuery, PointsLeaderboardQuery, PointsLeaderboardResponse, RewardsQuery,
    RewardsSummary, XStockMetadata,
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

fn encode_rewards_post<C: JsonCodec>(
  query: &RewardsQuery,
  weight: u32,
  codec: &C,
) -> Result<EncodedRequest, EncodeError> {
  let bytes = codec.encode_vec(query)?;
  Ok(EncodedRequest::new(
    EndpointService::RewardsV1,
    HttpMethod::Post,
    Utf8Bytes::from_static(""),
    EncodedBody::Json(bytes),
    AuthRequirement::Public,
    RateLimitBucket::StandardIp,
    weight,
    true,
  ))
}

fn encode_rewards_get(path_and_query: Utf8Bytes, weight: u32) -> EncodedRequest {
  EncodedRequest::new(
    EndpointService::RewardsV1,
    HttpMethod::Get,
    path_and_query,
    EncodedBody::Empty,
    AuthRequirement::Public,
    RateLimitBucket::StandardIp,
    weight,
    true,
  )
}

/// Fetches wallet-level rewards and points summary across epochs
/// (`POST /rewards/v1`, `{"nado_points": {"address": ...}}`, IP weight `2`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetRewardsSummary {
  /// Target wallet EVM address.
  address: EvmAddress,
}

impl HttpOperation for GetRewardsSummary {
  type Response = RewardsSummary;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_rewards_post(
      &RewardsQuery::NadoPoints(NadoPointsQuery::new(self.address)),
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

/// Fetches paginated trading competition leaderboard standings
/// (`POST /rewards/v1`, `{"leaderboard": {...}}`, IP weight `10`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPointsLeaderboard {
  /// Competition leaderboard query parameters.
  query: PointsLeaderboardQuery,
}

impl From<PointsLeaderboardQuery> for GetPointsLeaderboard {
  #[inline]
  fn from(query: PointsLeaderboardQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetPointsLeaderboard {
  type Response = PointsLeaderboardResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.limit() == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "leaderboard limit must be greater than zero",
      )));
    }
    encode_rewards_post(&RewardsQuery::Leaderboard(self.query), 10, codec)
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

/// Fetches tokenized equity (`xStocks`) market metadata (`GET /rewards/v1/xstocks/markets`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetXStocksMetadata;

impl HttpOperation for GetXStocksMetadata {
  type Response = ThinVec<XStockMetadata>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_rewards_get(
      Utf8Bytes::from_static("/xstocks/markets"),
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
