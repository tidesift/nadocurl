//! Nado Archive (Indexer) v1 query requests and historical market/account response models
//! (`POST /archive/v1`).

use std::collections::BTreeMap;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  enums::{CandlestickGranularity, TxType},
  fixed::I128X18,
  gateway::execute::Order,
  ids::{
    EvmAddress, OrderAppendix, OrderDigest, OrderNonce, ProductId, SignatureHex, Subaccount,
    TimestampSec, TxHash,
  },
};

/// OHLCV candlestick bar returned by Archive `candlesticks` and `edge_candlesticks`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Candlestick {
  /// Target product identifier.
  product_id: ProductId,
  /// Bucket duration in seconds (`60`, `300`, `900`, `3600`, ..., `2592000`).
  granularity: CandlestickGranularity,
  /// Latest sequencer submission index included in this candle (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Candle open timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Open price (`x18`).
  open_x18: I128X18,
  /// High price (`x18`).
  high_x18: I128X18,
  /// Low price (`x18`).
  low_x18: I128X18,
  /// Close price (`x18`).
  close_x18: I128X18,
  /// Base asset volume (`x18`).
  volume: I128X18,
}

/// Query parameters for Archive `candlesticks` and `edge_candlesticks`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CandlesticksQuery {
  /// Target product identifier.
  product_id: ProductId,
  /// Candle granularity in seconds.
  granularity: CandlestickGranularity,
  /// Optional maximum number of bars to return.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Optional exclusive upper timestamp bound in Unix seconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_time: Option<TimestampSec>,
}

/// Response payload for Archive `candlesticks` and `edge_candlesticks`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CandlesticksResponse {
  /// Historical OHLCV candlestick bars.
  #[view(get(const = false))]
  candlesticks: ThinVec<Candlestick>,
}

/// Indexed sequencer transaction metadata accompanying Archive `matches` and `events`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IndexedTx {
  /// Monotonic sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Transaction execution timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Optional decoded transaction action tag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tx_type: Option<TxType>,
}

/// Executed trade match returned by Archive `matches`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MatchEvent {
  /// EIP-712 order digest of the matched order.
  digest: OrderDigest,
  /// Original signed EIP-712 [`Order`].
  order: Order,
  /// Signed base quantity filled in this match (`x18`).
  base_filled: I128X18,
  /// Signed quote quantity filled in this match (`x18`).
  quote_filled: I128X18,
  /// Protocol trading fee paid (`x18`).
  fee: I128X18,
  /// Sequencer fee paid (`x18`).
  sequencer_fee: I128X18,
  /// Cumulative fee accrued by this order (`x18`).
  cumulative_fee: I128X18,
  /// Cumulative base quantity filled by this order (`x18`).
  cumulative_base_filled: I128X18,
  /// Cumulative quote quantity filled by this order (`x18`).
  cumulative_quote_filled: I128X18,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Realized PnL attributed to this fill (`x18`), when present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  realized_pnl: Option<I128X18>,
  /// Builder fee credited on this fill (`x18`), when present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee: Option<I128X18>,
  /// Whether this match belonged to an isolated margin position.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  isolated: Option<bool>,
  /// Optional execution timestamp in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  timestamp: Option<TimestampSec>,
}

/// Query parameters for Archive `matches`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MatchesQuery {
  /// Optional subaccount filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  subaccounts: Option<ThinVec<Subaccount>>,
  /// Optional product ID filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_ids: Option<ThinVec<ProductId>>,
  /// Optional filter for isolated-margin matches only.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  isolated: Option<bool>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Optional exclusive upper timestamp cursor (Unix seconds).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_time: Option<TimestampSec>,
  /// Optional exclusive upper submission index cursor (stringified `u64`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_as_str"
    )
  )]
  idx: Option<u64>,
}

/// Response payload for Archive `matches`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MatchesResponse {
  /// Matched trade records.
  #[view(get(const = false))]
  matches: ThinVec<MatchEvent>,
  /// Associated sequencer transaction timestamps/indices.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  txs: ThinVec<IndexedTx>,
}

/// Historical order record returned by Archive `orders`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct HistoricalOrder {
  /// 32-byte EIP-712 order digest.
  digest: OrderDigest,
  /// Owning subaccount.
  subaccount: Subaccount,
  /// Target product identifier.
  product_id: ProductId,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Signed original order amount (`x18`).
  amount: I128X18,
  /// Order limit price (`x18`).
  price_x18: I128X18,
  /// Total filled base quantity (`x18`).
  base_filled: I128X18,
  /// Total filled quote notional (`x18`).
  quote_filled: I128X18,
  /// Total protocol fee paid (`x18`).
  fee: I128X18,
  /// Realized PnL from fills on this order (`x18`).
  realized_pnl: I128X18,
  /// Order expiration timestamp in Unix seconds.
  expiration: TimestampSec,
  /// Packed 64-bit order nonce.
  nonce: OrderNonce,
  /// Optional 128-bit bit-packed order appendix.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  appendix: Option<OrderAppendix>,
  /// Whether this order targeted an isolated position.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  isolated: Option<bool>,
  /// Optional placement/update timestamp in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  timestamp: Option<TimestampSec>,
}

/// Query parameters for Archive `orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct HistoricalOrdersQuery {
  /// Optional subaccount filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  subaccounts: Option<ThinVec<Subaccount>>,
  /// Optional product ID filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_ids: Option<ThinVec<ProductId>>,
  /// Optional specific order digest filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  digests: Option<ThinVec<OrderDigest>>,
  /// Optional isolated-margin filter.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  isolated: Option<bool>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Optional exclusive upper timestamp cursor (Unix seconds).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_time: Option<TimestampSec>,
  /// Optional exclusive upper submission index cursor (stringified `u64`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_as_str"
    )
  )]
  idx: Option<u64>,
}

/// Response payload for Archive `orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct HistoricalOrdersResponse {
  /// Historical order records.
  #[view(get(const = false))]
  orders: ThinVec<HistoricalOrder>,
}

/// Historical balance/state event returned by Archive `events` and inside [`SubaccountSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountEvent {
  /// Target subaccount.
  subaccount: Subaccount,
  /// Affected product identifier.
  product_id: ProductId,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Event kind name (for example, `"match_orders"`, `"deposit_collateral"`, `"settle_pnl"`).
  #[view(get(const = false))]
  event_type: Utf8Bytes,
  /// Optional isolated position indicator.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  isolated: Option<bool>,
  /// Unrealized cumulative funding balance (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_funding_unrealized: Option<I128X18>,
  /// Realized cumulative funding balance (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_funding_cumulative: Option<I128X18>,
  /// Unrealized cumulative spot interest (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_interest_unrealized: Option<I128X18>,
  /// Realized cumulative spot interest (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_interest_cumulative: Option<I128X18>,
  /// Optional event timestamp in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  timestamp: Option<TimestampSec>,
}

/// Query parameters for Archive `events`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EventsQuery {
  /// Optional subaccount filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  subaccounts: Option<ThinVec<Subaccount>>,
  /// Optional product ID filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_ids: Option<ThinVec<ProductId>>,
  /// Optional event type filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  event_types: Option<ThinVec<Utf8Bytes>>,
  /// Optional isolated-margin filter.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  isolated: Option<bool>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Optional exclusive upper timestamp cursor (Unix seconds).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_time: Option<TimestampSec>,
  /// Optional exclusive upper submission index cursor (stringified `u64`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_as_str"
    )
  )]
  idx: Option<u64>,
}

/// Response payload for Archive `events`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EventsResponse {
  /// Subaccount event entries.
  #[view(get(const = false))]
  events: ThinVec<SubaccountEvent>,
  /// Associated sequencer transaction metadata.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  txs: ThinVec<IndexedTx>,
}

/// Single perpetual funding rate observation returned by Archive `funding_rate` / `funding_rates`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingRate {
  /// Target perpetual product ID.
  product_id: ProductId,
  /// 24-hour / periodic funding rate (`x18`).
  funding_rate_x18: I128X18,
  /// Timestamp of this funding rate snapshot in Unix seconds.
  update_time: TimestampSec,
}

/// Multi-product funding rate map / history response (`funding_rates`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingRateHistory {
  /// Funding rate observations keyed by [`ProductId`].
  funding_rates: BTreeMap<ProductId, FundingRate>,
}

/// Historical interest and funding payment accrual (`interest_and_funding`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InterestAndFunding {
  /// Target product identifier.
  product_id: ProductId,
  /// Spot money-market interest payment (`x18`).
  interest_payment_x18: I128X18,
  /// Perpetual funding payment (`x18`).
  funding_payment_x18: I128X18,
  /// Payment timestamp in Unix seconds.
  timestamp: TimestampSec,
}

/// Oracle price observation (`oracle_price`, `cached_oracle_prices`, `oracle_snapshots`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OraclePrice {
  /// Product identifier.
  product_id: ProductId,
  /// Oracle price (`x18`).
  oracle_price_x18: I128X18,
  /// Update timestamp in Unix seconds.
  update_time: TimestampSec,
}

/// Perpetual index and mark price observation (`perp_prices`, `cached_perp_prices`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PerpPrice {
  /// Perpetual product identifier.
  product_id: ProductId,
  /// Index price (`x18`).
  index_price_x18: I128X18,
  /// Mark price (`x18`).
  mark_price_x18: I128X18,
  /// Update timestamp in Unix seconds.
  update_time: TimestampSec,
}

/// Historical product state snapshot (`product_snapshots`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ProductSnapshot {
  /// Product identifier.
  product_id: ProductId,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Oracle price at snapshot time (`x18`).
  oracle_price_x18: I128X18,
  /// Optional open interest (`x18`, perpetual products).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  open_interest: Option<I128X18>,
  /// Optional long cumulative funding index (`x18`, perpetual products).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cumulative_funding_long_x18: Option<I128X18>,
  /// Optional short cumulative funding index (`x18`, perpetual products).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cumulative_funding_short_x18: Option<I128X18>,
  /// Optional normalized spot deposits (`x18`, spot products).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_deposits_normalized: Option<I128X18>,
  /// Optional normalized spot borrows (`x18`, spot products).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_borrows_normalized: Option<I128X18>,
}

/// Aggregate exchange market snapshot (`market_snapshots`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketSnapshot {
  /// Snapshot timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Cumulative unique subaccounts.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  cumulative_users: u64,
  /// Daily active subaccounts.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  daily_active_users: u64,
  /// Total value locked across spot collateral (`x18`).
  tvl: I128X18,
  /// Cumulative volume per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_volumes: BTreeMap<ProductId, I128X18>,
  /// Open interest per perpetual product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  open_interests: BTreeMap<ProductId, I128X18>,
  /// Snapshot funding rates per perpetual product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  funding_rates: BTreeMap<ProductId, I128X18>,
  /// Snapshot oracle prices per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  oracle_prices: BTreeMap<ProductId, I128X18>,
}

/// Net trading fees collected for a product (`market_net_fees`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketNetFees {
  /// Product identifier.
  product_id: ProductId,
  /// Net fees collected (`x18`).
  net_fees_x18: I128X18,
  /// Observation timestamp in Unix seconds.
  timestamp: TimestampSec,
}

/// Subaccount portfolio summary returned by Archive `portfolio`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PortfolioSummary {
  /// Target subaccount.
  subaccount: Subaccount,
  /// Total account equity (`x18`).
  total_equity_x18: I128X18,
  /// Unrealized PnL across open positions (`x18`).
  unrealized_pnl_x18: I128X18,
  /// Cumulative realized PnL (`x18`).
  realized_pnl_x18: I128X18,
  /// Cumulative trading volume (`x18`).
  cumulative_volume_x18: I128X18,
  /// Cumulative trading fees paid (`x18`).
  cumulative_fees_x18: I128X18,
  /// Snapshot timestamp in Unix seconds.
  timestamp: TimestampSec,
}

/// Historical time-series point returned by Archive `portfolio_history`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PortfolioHistoryPoint {
  /// Bucket timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Account equity (`x18`).
  equity_x18: I128X18,
  /// Cumulative or period PnL (`x18`).
  pnl_x18: I128X18,
  /// Cumulative or period trading volume (`x18`).
  volume_x18: I128X18,
}

/// Historical subaccount event snapshot returned by Archive `account_snapshots`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountSnapshot {
  /// Target subaccount.
  subaccount: Subaccount,
  /// Snapshot timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Latest balance events at or before `timestamp`.
  #[view(get(const = false))]
  events: ThinVec<SubaccountEvent>,
}

/// Historical NLP (Nado Liquidity Provider) vault snapshot returned by Archive `nlp_snapshots`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NlpSnapshot {
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Snapshot timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Cumulative volume traded by the NLP vault (`x18`).
  cumulative_volume: I128X18,
  /// Cumulative trade count executed by the NLP vault.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  cumulative_trades: u64,
  /// Cumulative quote deposited via `mint_nlp` (`x18`).
  cumulative_mint_usdc: I128X18,
  /// Cumulative quote redeemed via `burn_nlp` (`x18`).
  cumulative_burn_usdc: I128X18,
  /// Cumulative vault PnL (`x18`).
  cumulative_pnl: I128X18,
  /// Total value locked in the NLP vault (`x18`).
  tvl: I128X18,
  /// NLP share oracle price (`x18`).
  oracle_price_x18: I128X18,
  /// Number of active NLP vault depositors.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  depositors: u64,
}

/// Response payload for Archive `nlp_snapshots`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NlpSnapshotsResponse {
  /// Historical NLP vault snapshots.
  #[view(get(const = false))]
  snapshots: ThinVec<NlpSnapshot>,
}

/// Historical NLP funding or interest payment entry (`nlp_funding_payments` /
/// `nlp_interest_payments`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NlpPayment {
  /// Target product identifier.
  product_id: ProductId,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Payment timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Signed payment amount (`x18`).
  payment_amount_x18: I128X18,
}

/// Historical linked-signer delegation event (`linked_signers`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LinkedSignerEvent {
  /// Subaccount whose linked signer changed.
  subaccount: Subaccount,
  /// Newly linked signer address (`EvmAddress::ZERO` on revocation).
  signer: EvmAddress,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Event timestamp in Unix seconds.
  timestamp: TimestampSec,
}

/// Historical order-signer add/delete event (`order_signer_events`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderSignerEvent {
  /// Subaccount whose order signer changed.
  subaccount: Subaccount,
  /// Added or removed trade-only order signer address.
  signer: EvmAddress,
  /// `true` when added (`add_order_signer`), `false` when deleted (`delete_order_signer`).
  added: bool,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Event timestamp in Unix seconds.
  timestamp: TimestampSec,
}

/// Derived isolated subaccount mapping returned by Archive `isolated_subaccounts`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IsolatedSubaccountInfo {
  /// Derived isolated subaccount identifier.
  subaccount: Subaccount,
  /// Parent cross-margin subaccount identifier.
  parent_subaccount: Subaccount,
  /// Perpetual product associated with this isolated subaccount.
  product_id: ProductId,
  /// Creation timestamp in Unix seconds.
  created_at: TimestampSec,
}

/// Public liquidation feed entry returned by Archive `liquidation_feed`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LiquidationFeedEntry {
  /// Liquidated subaccount.
  liquidatee: Subaccount,
  /// Liquidator subaccount.
  liquidator: Subaccount,
  /// Liquidated product ID.
  product_id: ProductId,
  /// Signed liquidated size (`x18`).
  amount: I128X18,
  /// Liquidation execution price (`x18`).
  price_x18: I128X18,
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Liquidation timestamp in Unix seconds.
  timestamp: TimestampSec,
}

/// On-chain batch settlement queue status returned by Archive `sequencer_backlog`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SequencerBacklog {
  /// Total sequenced transactions.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_num_or_str"))]
  total_txs: u64,
  /// Total settled on-chain submissions.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_num_or_str"))]
  total_submissions: u64,
  /// Unsettled backlog transaction count.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_num_or_str"))]
  backlog_size: u64,
  /// Last update timestamp in Unix seconds.
  updated_at: TimestampSec,
}

/// Direct L2 deposit address returned by Archive `direct_deposit_address`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DirectDepositAddress {
  /// Deterministic v1 direct deposit address on Ink L2.
  v1_address: EvmAddress,
}

/// USD reference price of the quote asset (`USDT0`) returned by Archive `quote_price`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct QuotePrice {
  /// Quote asset price in USD (`x18`).
  price_x18: I128X18,
}

/// Stored EIP-712 signature record returned by Archive `signatures` / `tx_hashes`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TxSignatureRecord {
  /// Sequencer submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  submission_idx: u64,
  /// Transaction or order digest.
  digest: OrderDigest,
  /// Stored EIP-712 signature hex.
  signature: SignatureHex,
  /// Optional L2 settlement transaction hash.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tx_hash: Option<TxHash>,
}

/// Multi-sig attestation payload returned by Archive `fast_withdrawal_signature`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FastWithdrawalSignature {
  /// Withdrawal submission index (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  idx: u64,
  /// Serialized transaction description.
  #[view(get(const = false))]
  tx: Utf8Bytes,
  /// ABI-encoded withdrawal calldata bytes (`0x...`).
  #[view(get(const = false))]
  tx_bytes: Utf8Bytes,
  /// Validator signatures authorizing fast withdrawal on chain.
  #[view(get(const = false))]
  signatures: ThinVec<SignatureHex>,
}

/// Simple product-ID query payload shared by Archive single-product endpoints.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ArchiveProductQuery {
  /// Target product identifier.
  product_id: ProductId,
}

/// Multi-product query payload shared by Archive batch price/funding endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ArchiveProductsQuery {
  /// Target product identifiers.
  #[view(get(const = false))]
  product_ids: ThinVec<ProductId>,
}

/// Time-window query payload for Archive `nlp_snapshots` and `market_snapshots`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ArchiveSnapshotsQuery {
  /// Interval between snapshots in seconds.
  granularity: u64,
  /// Maximum number of snapshots to return.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  count: Option<u32>,
  /// Optional exclusive upper timestamp bound in Unix seconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_time: Option<TimestampSec>,
}

/// Subaccount-scoped query payload for Archive `portfolio` / `isolated_subaccounts`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ArchiveSubaccountQuery {
  /// Target 32-byte subaccount.
  subaccount: Subaccount,
}

/// Externally tagged Nado Archive v1 query request (`POST /archive/v1`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum ArchiveQuery {
  /// Historical OHLCV candles (`{"candlesticks": ...}`).
  Candlesticks(CandlesticksQuery),
  /// Cross-chain / edge OHLCV candles (`{"edge_candlesticks": ...}`).
  EdgeCandlesticks(CandlesticksQuery),
  /// Historical order records (`{"orders": ...}`).
  Orders(HistoricalOrdersQuery),
  /// Executed trade matches (`{"matches": ...}`).
  Matches(MatchesQuery),
  /// Subaccount balance/funding events (`{"events": ...}`).
  Events(EventsQuery),
  /// Latest funding rate for one product (`{"funding_rate": ...}`).
  FundingRate(ArchiveProductQuery),
  /// Latest funding rates for multiple products (`{"funding_rates": ...}`).
  FundingRates(ArchiveProductsQuery),
  /// Latest oracle prices (`{"oracle_price": ...}`).
  OraclePrice(ArchiveProductsQuery),
  /// Latest perpetual mark/index prices (`{"perp_prices": ...}`).
  PerpPrices(ArchiveProductsQuery),
  /// Historical exchange market snapshots (`{"market_snapshots": ...}`).
  MarketSnapshots(ArchiveSnapshotsQuery),
  /// Historical NLP vault snapshots (`{"nlp_snapshots": ...}`).
  NlpSnapshots(ArchiveSnapshotsQuery),
  /// Subaccount portfolio summary (`{"portfolio": ...}`).
  Portfolio(ArchiveSubaccountQuery),
  /// Derived isolated subaccounts (`{"isolated_subaccounts": ...}`).
  IsolatedSubaccounts(ArchiveSubaccountQuery),
  /// Quote asset USD price (`{"quote_price": {}}`).
  QuotePrice(crate::error::Empty),
  /// Sequencer settlement backlog (`{"sequencer_backlog": {}}`).
  SequencerBacklog(crate::error::Empty),
}
