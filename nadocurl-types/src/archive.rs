//! Nado Archive (Indexer) v1 query requests and historical market/account response models
//! (`POST /archive/v1`).

use std::{boxed::Box, collections::BTreeMap};

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  enums::{CandlestickGranularity, TxType},
  fixed::{Decimal, I128X18},
  gateway::query::{PerpBalance, PerpProduct, SpotBalance, SpotProduct},
  ids::{
    EvmAddress, OrderAppendix, OrderDigest, OrderNonce, ProductId, SignatureHex, Subaccount,
    TimestampSec, TxHash,
  },
};

/// Tagged spot or perpetual balance snapshot embedded in Archive orders, matches, and events.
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
pub enum ArchiveBalance {
  /// Spot product balance (`{"spot": ...}`).
  Spot(SpotBalance),
  /// Perpetual product balance (`{"perp": ...}`).
  Perp(PerpBalance),
}

/// Base and optional quote balance snapshot pair embedded in Archive orders and matches.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ArchiveBalancePair {
  /// Base product balance (spot or perp).
  base: ArchiveBalance,
  /// Optional quote collateral balance (present when populated on isolated/spot records).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote: Option<ArchiveBalance>,
}

/// Tagged spot or perpetual product snapshot embedded in Archive [`SubaccountEvent`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum ArchiveProduct {
  /// Spot product snapshot (`{"spot": ...}`).
  Spot(Box<SpotProduct>),
  /// Perpetual product snapshot (`{"perp": ...}`).
  Perp(Box<PerpProduct>),
}

/// Externally tagged sequencer transaction tag extracted from `IndexedTx.tx`
/// (for example, `{"match_orders": {...}}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct IndexedTxPayload {
  /// Top-level sequencer transaction variant name (for example, `"match_orders"`, `"settle_pnl"`).
  #[view(new(into), get(const = false))]
  tx_type: Utf8Bytes,
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;

  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, IgnoredAny, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for IndexedTxPayload {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(1))?;
      map.serialize_entry(self.tx_type.as_str(), &crate::error::Empty)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for IndexedTxPayload {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct IndexedTxPayloadVisitor;

      impl<'de> Visitor<'de> for IndexedTxPayloadVisitor {
        type Value = IndexedTxPayload;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("an externally tagged sequencer transaction JSON object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let Some(tx_type) = map.next_key::<Utf8Bytes>()? else {
            return Err(A::Error::custom(
              "sequencer tx object must contain a transaction variant key",
            ));
          };
          let _: IgnoredAny = map.next_value()?;
          if let Some(extra) = map.next_key::<Utf8Bytes>()? {
            return Err(A::Error::custom(format_args!(
              "unexpected second key `{}` in externally tagged sequencer tx",
              extra.as_str()
            )));
          }
          Ok(IndexedTxPayload { tx_type })
        }
      }

      deserializer.deserialize_map(IndexedTxPayloadVisitor)
    }
  }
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
  /// Externally tagged raw sequencer transaction descriptor (`{"match_orders": {...}}`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tx: Option<IndexedTxPayload>,
}

/// Order data reported by the Archive or Trigger services.
///
/// Historical records may omit the appendix, so this is distinct from a signable order.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RecordedOrder {
  /// Subaccount that placed the order.
  sender: Subaccount,
  /// Limit price in `x18`.
  #[cfg_attr(feature = "serde", serde(rename = "priceX18"))]
  price_x18: I128X18,
  /// Signed order quantity in `x18`.
  amount: I128X18,
  /// Order expiration in Unix seconds.
  expiration: TimestampSec,
  /// Packed order nonce.
  nonce: OrderNonce,
  /// Encoded order appendix, when supplied by the service.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  appendix: Option<OrderAppendix>,
}

/// Executed trade match returned by Archive `matches`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MatchEvent {
  /// EIP-712 order digest of the matched order.
  digest: OrderDigest,
  /// Original order as reported by the Archive.
  order: RecordedOrder,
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
  /// Subaccount balance snapshot before this match.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pre_balance: Option<ArchiveBalancePair>,
  /// Subaccount balance snapshot after this match.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  post_balance: Option<ArchiveBalancePair>,
  /// Unrealized net entry notional (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_entry_unrealized: Option<I128X18>,
  /// Cumulative net entry notional (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_entry_cumulative: Option<I128X18>,
  /// Whether this subaccount was the aggressive taker.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_taker: Option<bool>,
  /// Closed position quantity attributed to this match (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  closed_amount: Option<I128X18>,
  /// Realized entry quote value of the closed quantity (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  closed_net_entry: Option<I128X18>,
  /// Isolated margin allocated to the closed portion (`x18`; `null` for cross margin).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  margin: Option<I128X18>,
  /// Whether this fill was executed as an OTC match.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_otc: Option<bool>,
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
  /// Submission index of the last fill on this order (stringified `u64`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_as_str"
    )
  )]
  last_fill_submission_idx: Option<u64>,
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
  /// Closed position quantity across fills on this order (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  closed_amount: Option<I128X18>,
  /// Builder fee accrued on this order (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee: Option<I128X18>,
  /// Realized entry quote value of the closed quantity (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  closed_net_entry: Option<I128X18>,
  /// Isolated margin closed by this order (`x18`; `null` for cross margin).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  closed_margin: Option<I128X18>,
  /// Timestamp of the first fill on this order in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  first_fill_timestamp: Option<TimestampSec>,
  /// Timestamp of the most recent fill on this order in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  last_fill_timestamp: Option<TimestampSec>,
  /// Subaccount balance snapshot before the first fill.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pre_balance: Option<ArchiveBalancePair>,
  /// Subaccount balance snapshot after the latest fill.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  post_balance: Option<ArchiveBalancePair>,
  /// Whether this order was executed as an OTC fill.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_otc: Option<bool>,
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

/// Pagination limit mode accepted by Archive `events` (`{"raw": n}` or `{"txs": n}`).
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
pub enum EventsLimit {
  /// Maximum number of raw event records to return (`{"raw": n}`).
  Raw(u32),
  /// Maximum number of distinct transactions to return (`{"txs": n}`).
  Txs(u32),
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
  /// Optional isolated product identifier (`null` for cross-margin events).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  isolated_product_id: Option<ProductId>,
  /// Subaccount balance snapshot before this event.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pre_balance: Option<ArchiveBalance>,
  /// Subaccount balance snapshot after this event.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  post_balance: Option<ArchiveBalance>,
  /// Product snapshot at the time of this event.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product: Option<ArchiveProduct>,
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
  /// Unrealized net entry notional (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_entry_unrealized: Option<I128X18>,
  /// Cumulative net entry notional (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_entry_cumulative: Option<I128X18>,
  /// Cumulative quote volume attributed to this subaccount on this product (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote_volume_cumulative: Option<I128X18>,
  /// Cumulative trade count attributed to this subaccount on this product.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_as_str"
    )
  )]
  cumulative_trade_count: Option<u64>,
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
  /// Optional page size limit (`{"raw": n}` or `{"txs": n}`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<EventsLimit>,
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
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingRate {
  /// Target perpetual product ID.
  product_id: ProductId,
  /// 24-hour / periodic funding rate (`x18`).
  funding_rate_x18: I128X18,
  /// Timestamp of this funding rate snapshot in Unix seconds.
  update_time: TimestampSec,
  /// Optional time-weighted mark/index premium (`x18`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  premium_x18: Option<I128X18>,
}

/// Multi-product funding rate map response (`funding_rates`), serialized as a top-level map
/// keyed by [`ProductId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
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

/// Response payload for Archive `oracle_price` (`{"prices": [...]}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OraclePricesResponse {
  /// Latest oracle price observations.
  #[view(get(const = false))]
  prices: ThinVec<OraclePrice>,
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

/// Response payload for Archive `perp_prices`, serialized as a top-level map keyed by
/// [`ProductId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct PerpPricesResponse {
  /// Latest perpetual mark/index prices keyed by [`ProductId`].
  perp_prices: BTreeMap<ProductId, PerpPrice>,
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
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_sec_as_int"))]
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
  /// Spot money-market borrow rates per spot product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  borrow_rates: BTreeMap<ProductId, I128X18>,
  /// Spot money-market deposit rates per spot product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  deposit_rates: BTreeMap<ProductId, I128X18>,
  /// Cumulative inflows per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_inflows: BTreeMap<ProductId, I128X18>,
  /// Cumulative outflows per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_outflows: BTreeMap<ProductId, I128X18>,
  /// Cumulative liquidation notional per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_liquidation_amounts: BTreeMap<ProductId, I128X18>,
  /// Cumulative maker fees per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_maker_fees: BTreeMap<ProductId, I128X18>,
  /// Cumulative taker fees per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_taker_fees: BTreeMap<ProductId, I128X18>,
  /// Cumulative sequencer fees per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_sequencer_fees: BTreeMap<ProductId, I128X18>,
  /// Cumulative base trade sizes per product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_trade_sizes: BTreeMap<ProductId, I128X18>,
  /// Cumulative trade count per product.
  #[cfg_attr(feature = "serde", serde(default))]
  cumulative_trades: BTreeMap<ProductId, u64>,
  /// Total spot borrows per spot product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  total_borrows: BTreeMap<ProductId, I128X18>,
  /// Total spot deposits per spot product (`x18`).
  #[cfg_attr(feature = "serde", serde(default))]
  total_deposits: BTreeMap<ProductId, I128X18>,
}

/// Response payload for Archive `market_snapshots` (`{"snapshots": [...]}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketSnapshotsResponse {
  /// Exchange-wide market snapshots ordered by descending timestamp.
  #[view(get(const = false))]
  snapshots: ThinVec<MarketSnapshot>,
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

/// Portfolio history timeframe key returned by Archive `portfolio`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum PortfolioPeriod {
  /// 24-hour cross + perp window (`"day"`).
  Day,
  /// 7-day cross + perp window (`"week"`).
  Week,
  /// 30-day cross + perp window (`"month"`).
  Month,
  /// All-time cross + perp window (`"allTime"`).
  AllTime,
  /// 24-hour perpetual-only window (`"perpDay"`).
  PerpDay,
  /// 7-day perpetual-only window (`"perpWeek"`).
  PerpWeek,
  /// 30-day perpetual-only window (`"perpMonth"`).
  PerpMonth,
  /// All-time perpetual-only window (`"perpAllTime"`).
  PerpAllTime,
  /// Unrecognized wire period key (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

impl PortfolioPeriod {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Day => "day",
      Self::Week => "week",
      Self::Month => "month",
      Self::AllTime => "allTime",
      Self::PerpDay => "perpDay",
      Self::PerpWeek => "perpWeek",
      Self::PerpMonth => "perpMonth",
      Self::PerpAllTime => "perpAllTime",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "day" => Some(Self::Day),
      "week" => Some(Self::Week),
      "month" => Some(Self::Month),
      "allTime" => Some(Self::AllTime),
      "perpDay" => Some(Self::PerpDay),
      "perpWeek" => Some(Self::PerpWeek),
      "perpMonth" => Some(Self::PerpMonth),
      "perpAllTime" => Some(Self::PerpAllTime),
      _ => None,
    }
  }
}

open_str_enum_impls!(PortfolioPeriod, "a Nado portfolio timeframe string");

/// `[timestamp, value]` decimal series point inside [`PortfolioTimeframe`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PortfolioPoint {
  /// Bucket timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Observed decimal value (account equity, PnL, volume, or trade size).
  value: Decimal,
}

/// `[timestamp, count]` integer series point inside [`PortfolioTimeframe`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PortfolioCountPoint {
  /// Bucket timestamp in Unix seconds.
  timestamp: TimestampSec,
  /// Number of traded markets in the bucket.
  count: u64,
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserializer, Serializer, ser::SerializeTuple};

  #[derive(Deserialize)]
  #[repr(transparent)]
  struct WireDecimal(#[serde(with = "crate::utils::serde::decimal_str_or_num")] Decimal);

  #[derive(Deserialize)]
  #[repr(transparent)]
  struct WireU64(#[serde(with = "crate::utils::serde::u64_str_or_num")] u64);

  impl Serialize for PortfolioPoint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut tup = serializer.serialize_tuple(2)?;
      tup.serialize_element(&self.timestamp)?;
      tup.serialize_element(&self.value)?;
      tup.end()
    }
  }

  impl<'de> Deserialize<'de> for PortfolioPoint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      let (timestamp, value): (TimestampSec, WireDecimal) = Deserialize::deserialize(deserializer)?;
      Ok(Self {
        timestamp,
        value: value.0,
      })
    }
  }

  impl Serialize for PortfolioCountPoint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut tup = serializer.serialize_tuple(2)?;
      tup.serialize_element(&self.timestamp)?;
      tup.serialize_element(&crate::utf8_from_string(std::format!("{}", self.count)))?;
      tup.end()
    }
  }

  impl<'de> Deserialize<'de> for PortfolioCountPoint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      let (timestamp, count): (TimestampSec, WireU64) = Deserialize::deserialize(deserializer)?;
      Ok(Self {
        timestamp,
        count: count.0,
      })
    }
  }
};

/// Time-series metrics bundle for one timeframe returned by Archive `portfolio`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PortfolioTimeframe {
  /// Account equity time series (`accountValueHistory`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  account_value_history: ThinVec<PortfolioPoint>,
  /// Cumulative PnL time series (`pnlHistory`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  pnl_history: ThinVec<PortfolioPoint>,
  /// Cumulative volume time series (`volumeHistory`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  volume_history: ThinVec<PortfolioPoint>,
  /// Trade size time series (`tradeSizeHistory`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  trade_size_history: ThinVec<PortfolioPoint>,
  /// Active market count time series (`marketCountHistory`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  market_count_history: ThinVec<PortfolioCountPoint>,
}

/// `[period, timeframe]` tuple entry inside [`PortfolioResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PortfolioPeriodEntry {
  /// Timeframe window identifier (for example, `"day"`, `"allTime"`, `"perpMonth"`).
  period: PortfolioPeriod,
  /// Historical metric series for `period`.
  timeframe: PortfolioTimeframe,
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserializer, Serializer, ser::SerializeTuple};

  impl Serialize for PortfolioPeriodEntry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut tup = serializer.serialize_tuple(2)?;
      tup.serialize_element(&self.period)?;
      tup.serialize_element(&self.timeframe)?;
      tup.end()
    }
  }

  impl<'de> Deserialize<'de> for PortfolioPeriodEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      let (period, timeframe) = Deserialize::deserialize(deserializer)?;
      Ok(Self { period, timeframe })
    }
  }
};

/// Response payload for Archive `portfolio` (array of `[period, timeframe]` entries).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct PortfolioResponse {
  /// Per-window historical portfolio metrics (`day`, `week`, `month`, `allTime`, `perp*`).
  #[view(get(const = false))]
  periods: ThinVec<PortfolioPeriodEntry>,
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
  cumulative_mint_quote: I128X18,
  /// Cumulative quote redeemed via `burn_nlp` (`x18`).
  cumulative_burn_quote: I128X18,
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

/// Response payload for Archive `isolated_subaccounts` (`{"isolated_subaccounts": [...]}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IsolatedSubaccountsResponse {
  /// Derived isolated subaccounts belonging to the queried parent cross subaccount.
  #[view(get(const = false))]
  isolated_subaccounts: ThinVec<IsolatedSubaccountInfo>,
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

/// On-chain batch settlement queue status returned by Archive `backlog`.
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
  /// Estimated time to drain the backlog in seconds, when available.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  backlog_eta_in_seconds: Option<Decimal>,
  /// Observed transaction throughput (transactions per second), when available.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  txs_per_second: Option<Decimal>,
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

/// Time-window query payload for Archive `nlp_snapshots` and `market_snapshots.interval`.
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

/// Query payload for Archive `market_snapshots` (`{"interval": ..., "product_ids"?: ...}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketSnapshotsQuery {
  /// Snapshot granularity, count, and optional `max_time` cursor.
  interval: ArchiveSnapshotsQuery,
  /// Optional product IDs to include in each snapshot.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_ids: Option<ThinVec<ProductId>>,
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
  /// Historical exchange market snapshots (`{"market_snapshots": {"interval": ...}}`).
  MarketSnapshots(MarketSnapshotsQuery),
  /// Historical NLP vault snapshots (`{"nlp_snapshots": ...}`).
  NlpSnapshots(ArchiveSnapshotsQuery),
  /// Subaccount portfolio history (`{"portfolio": ...}`).
  Portfolio(ArchiveSubaccountQuery),
  /// Derived isolated subaccounts (`{"isolated_subaccounts": ...}`).
  IsolatedSubaccounts(ArchiveSubaccountQuery),
  /// Quote asset USD price (`{"quote_price": {}}`).
  QuotePrice(crate::error::Empty),
  /// Sequencer settlement backlog (`{"backlog": {}}`).
  #[cfg_attr(feature = "serde", serde(rename = "backlog"))]
  SequencerBacklog(crate::error::Empty),
}
