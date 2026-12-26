//! Nado Rewards Service v1 wire models (`POST /rewards/v1` and `GET /rewards/v1/xstocks/markets`)
//! covering points, epoch incentives, trading competition leaderboards, and xStocks market
//! metadata.

use std::collections::BTreeMap;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  error::ParseEnumError,
  fixed::{Decimal, I128X18},
  ids::{EvmAddress, Subaccount, Symbol, TimestampSec},
};

/// Ranking metric for a Nado trading competition leaderboard track.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LeaderboardRankType {
  /// Absolute PnL value (`"pnl"`).
  #[view(str = "pnl")]
  Pnl,
  /// Percentage return on capital (`"roi"`).
  #[view(str = "roi")]
  Roi,
  /// Total notional volume traded (`"volume"`).
  #[view(str = "volume")]
  Volume,
  /// Liquidation count (`"liquidation"`).
  #[view(str = "liquidation")]
  Liquidation,
  /// Spot balance (`"balance"`).
  #[view(str = "balance")]
  Balance,
}

impl LeaderboardRankType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "pnl" => Ok(Self::Pnl),
      "roi" => Ok(Self::Roi),
      "volume" => Ok(Self::Volume),
      "liquidation" => Ok(Self::Liquidation),
      "balance" => Ok(Self::Balance),
      _ => Err(ParseEnumError::new("LeaderboardRankType")),
    }
  }
}

closed_str_enum_impls!(LeaderboardRankType, ParseEnumError);

/// Sort direction accepted by Rewards `leaderboard` (`"ASC"` or `"DESC"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum LeaderboardSortOrder {
  /// Ascending order (`"ASC"`).
  #[view(str = "ASC")]
  #[cfg_attr(feature = "serde", serde(rename = "ASC"))]
  Asc,
  /// Descending order (`"DESC"`).
  #[view(str = "DESC")]
  #[cfg_attr(feature = "serde", serde(rename = "DESC"))]
  Desc,
}

impl LeaderboardSortOrder {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "ASC" => Ok(Self::Asc),
      "DESC" => Ok(Self::Desc),
      _ => Err(ParseEnumError::new("LeaderboardSortOrder")),
    }
  }
}

closed_str_enum_impls!(LeaderboardSortOrder, ParseEnumError);

/// Competition track qualification status inside [`LeaderboardTrackPosition`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum QualificationStatus {
  /// Subaccount meets minimum track requirements (`"qualified"`).
  Qualified,
  /// Subaccount is below the track minimum account value (`"insufficient_account_value"`).
  InsufficientAccountValue,
  /// Unrecognized wire status (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

impl QualificationStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Qualified => "qualified",
      Self::InsufficientAccountValue => "insufficient_account_value",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "qualified" => Some(Self::Qualified),
      "insufficient_account_value" => Some(Self::InsufficientAccountValue),
      _ => None,
    }
  }
}

open_str_enum_impls!(
  QualificationStatus,
  "a Nado leaderboard qualification status string"
);

/// Query payload for Rewards `nado_points` (`POST /rewards/v1`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NadoPointsQuery {
  /// Target wallet EVM address.
  address: EvmAddress,
}

/// Query payload for Rewards `leaderboard` (`POST /rewards/v1`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PointsLeaderboardQuery {
  /// Numeric trading competition contest identifier.
  contest_id: u32,
  /// Optional track metric to sort by (`pnl`, `roi`, `volume`, `liquidation`, `balance`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rank_type: Option<LeaderboardRankType>,
  /// Optional 0-based pagination offset.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  start: Option<u64>,
  /// Optional maximum number of ranked positions to return (capped at `500`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Optional sort direction (`ASC` or `DESC`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order: Option<LeaderboardSortOrder>,
}

/// Externally tagged Rewards Service v1 POST query request (`POST /rewards/v1`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum RewardsQuery {
  /// Wallet points summary across epochs (`{"nado_points": {"address": ...}}`).
  NadoPoints(NadoPointsQuery),
  /// Paginated trading competition leaderboard (`{"leaderboard": {...}}`).
  Leaderboard(PointsLeaderboardQuery),
}

/// Single incentive epoch points breakdown inside [`RewardsSummary`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EpochRewards {
  /// Incentive epoch number.
  epoch: u32,
  /// Human-readable epoch description (for example, `"Private Alpha"`, `"Week 17"`).
  #[view(get(const = false))]
  description: Utf8Bytes,
  /// Epoch start timestamp in Unix seconds.
  start_time: TimestampSec,
  /// Epoch end timestamp in Unix seconds.
  end_time: TimestampSec,
  /// Total points distributed across all participants in this epoch (`x18`).
  total_points: I128X18,
  /// Points earned by this wallet in this epoch (`x18`).
  points: I128X18,
  /// Wallet rank in this epoch (`0` if unranked).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_num_or_str"))]
  rank: u64,
  /// Wallet points tier in this epoch.
  tier: u32,
}

/// Cumulative all-time points summary inside [`RewardsSummary`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AllTimePoints {
  /// Cumulative points across all epochs (`x18`).
  points: I128X18,
  /// All-time leaderboard rank (`0` if unranked).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_num_or_str"))]
  rank: u64,
  /// All-time points tier.
  tier: u32,
}

/// Wallet-level rewards and points summary returned by `POST /rewards/v1` (`nado_points`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RewardsSummary {
  /// Per-epoch points breakdown.
  #[view(get(const = false))]
  points_per_epoch: ThinVec<EpochRewards>,
  /// Cumulative all-time points summary.
  all_time_points: AllTimePoints,
}

/// Single track score and standing inside [`PointsLeaderboardEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LeaderboardTrackPosition {
  /// Track score value (for example, ROI fraction or USD volume).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  value: Decimal,
  /// 1-based rank on this track (`0` if unqualified).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  rank: u64,
  /// Whether this subaccount met the track's qualification requirements.
  qualification_status: QualificationStatus,
}

/// Connected social profile returned alongside a [`PointsLeaderboardEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LeaderboardSocialAccount {
  /// Social provider name (for example, `"twitter"`).
  #[view(get(const = false))]
  provider: Utf8Bytes,
  /// Optional provider-scoped account ID.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  provider_user_id: Option<Utf8Bytes>,
  /// Optional social handle.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  username: Option<Utf8Bytes>,
  /// Optional display name.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  display_name: Option<Utf8Bytes>,
  /// Optional profile avatar URL.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  profile_image_url: Option<Utf8Bytes>,
}

/// Single ranked subaccount row returned by `POST /rewards/v1` (`leaderboard`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PointsLeaderboardEntry {
  /// Ranked 32-byte subaccount identifier.
  subaccount: Subaccount,
  /// Contest identifier this position belongs to.
  contest_id: u32,
  /// Subaccount USD-equivalent account value at `update_time`.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  account_value: Decimal,
  /// Unix timestamp in seconds when this snapshot was last refreshed.
  update_time: TimestampSec,
  /// Per-track scores and rankings keyed by [`LeaderboardRankType`].
  tracks: BTreeMap<LeaderboardRankType, LeaderboardTrackPosition>,
  /// Connected social profiles for the subaccount's owner wallet.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  social_accounts: ThinVec<LeaderboardSocialAccount>,
}

/// Response payload for `POST /rewards/v1` (`leaderboard`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PointsLeaderboardResponse {
  /// Ordered leaderboard positions.
  #[view(get(const = false))]
  positions: ThinVec<PointsLeaderboardEntry>,
}

/// Token constituent metadata inside [`XStockMetadata`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct XStockToken {
  /// ERC-20 token contract address.
  address: EvmAddress,
  /// Token symbol (for example, `wQQQx`, `USDT0`).
  symbol: Symbol,
  /// ERC-20 decimal precision.
  decimals: u8,
  /// Whether this token is a tokenized equity (`xStock`) wrapper.
  is_xstock: bool,
}

/// Tokenized equity (`xStocks`) market metadata returned by `GET /rewards/v1/xstocks/markets`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct XStockMetadata {
  /// Nado market identifier string (for example, `"115"`).
  #[view(get(const = false))]
  market_id: Utf8Bytes,
  /// Optional market type label (`null` when omitted).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  market_type: Option<Utf8Bytes>,
  /// Deployment network identifier (for example, `"prod"` or `"test"`).
  #[view(get(const = false))]
  network: Utf8Bytes,
  /// Base and quote ERC-20 token descriptors for this market.
  #[view(get(const = false))]
  tokens: ThinVec<XStockToken>,
  /// ISO 8601 UTC creation timestamp.
  #[view(get(const = false))]
  created_at: Utf8Bytes,
}

/// Generic envelope for Rewards / Archive error responses (`{"error": "..."}` or `{"data": ...}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RewardsResponse<T> {
  /// Typed payload, when present.
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<T>,
  /// Optional error message returned by the service.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<Utf8Bytes>,
}
