//! Nado Rewards Service v1 wire models (`https://api.{prod|test}.nado.xyz/rewards/v1`) covering
//! points, epoch incentives, leaderboards, and xStocks market metadata.

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  fixed::Decimal,
  ids::{EvmAddress, ProductId, Symbol, TimestampSec},
};

/// Single incentive epoch points and volume breakdown inside [`RewardsSummary`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EpochRewards {
  /// Incentive epoch number.
  epoch: u32,
  /// Epoch start timestamp in Unix seconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_sec_as_int"))]
  start_time: TimestampSec,
  /// Epoch end timestamp in Unix seconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_sec_as_int"))]
  end_time: TimestampSec,
  /// Total points earned in this epoch.
  points: Decimal,
  /// Aggregate trading volume credited in this epoch.
  trading_volume: Decimal,
  /// Maker trading volume in this epoch.
  maker_volume: Decimal,
  /// Taker trading volume in this epoch.
  taker_volume: Decimal,
  /// Optional NLP vault liquidity points earned in this epoch.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  nlp_points: Option<Decimal>,
}

/// Wallet-level rewards and points summary returned by the Rewards service.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RewardsSummary {
  /// Wallet EVM address.
  address: EvmAddress,
  /// Cumulative points across all epochs.
  total_points: Decimal,
  /// Optional global leaderboard rank.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rank: Option<u64>,
  /// Per-epoch points and volume breakdown.
  #[view(get(const = false))]
  epochs: ThinVec<EpochRewards>,
}

/// Single ranked row on the Nado points leaderboard.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PointsLeaderboardEntry {
  /// 1-based leaderboard rank.
  rank: u64,
  /// Ranked wallet EVM address.
  address: EvmAddress,
  /// Total accumulated points.
  points: Decimal,
  /// Total attributed trading volume.
  volume: Decimal,
}

/// Tokenized equity (`xStocks`) session and issuer metadata returned by the Rewards service.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct XStockMetadata {
  /// Nado product identifier.
  product_id: ProductId,
  /// Nado market symbol (for example, `NVDA-PERP` or `AAPL-PERP`).
  symbol: Symbol,
  /// Underlying equity ticker symbol.
  #[view(get(const = false))]
  underlying_ticker: Utf8Bytes,
  /// Issuer / oracle provider name.
  #[view(get(const = false))]
  issuer: Utf8Bytes,
  /// Whether the underlying equity reference session is currently open.
  market_open: bool,
  /// Optional next session open timestamp in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_session_open: Option<TimestampSec>,
  /// Optional next session close timestamp in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_session_close: Option<TimestampSec>,
}

/// Generic response envelope returned by Rewards Service endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RewardsResponse<T> {
  /// Typed rewards payload, when present.
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<T>,
  /// Optional error message returned by the Rewards service.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<Utf8Bytes>,
}
