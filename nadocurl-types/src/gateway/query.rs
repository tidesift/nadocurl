//! Nado Gateway v1 query requests and response wire models (`GET`/`POST /v1/query` and
//! `/v1/edge/*`).

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::{boxed::Box, collections::BTreeMap};

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  enums::{HealthKind, OrderType, ProductType, TradingStatus},
  error::ParseEnumError,
  fixed::I128X18,
  ids::{
    ChainId, EvmAddress, OrderAppendix, OrderDigest, OrderNonce, ProductId, Subaccount, Symbol,
    TimestampNs, TimestampSec,
  },
};

#[cfg(feature = "serde")]
mod query_bool {
  use core::fmt;
  use serde::{
    Deserialize, Deserializer, Serializer,
    de::{Error, Visitor},
  };

  pub(super) fn serialize<S: Serializer>(
    value: &Option<bool>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(true) => serializer.serialize_some("true"),
      Some(false) => serializer.serialize_some("false"),
      None => serializer.serialize_none(),
    }
  }

  pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<bool>, D::Error> {
    struct Bool(bool);
    impl<'de> Deserialize<'de> for Bool {
      fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct BoolVisitor;
        impl Visitor<'_> for BoolVisitor {
          type Value = Bool;
          fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a boolean or the string true or false")
          }
          fn visit_bool<E: Error>(self, value: bool) -> Result<Bool, E> {
            Ok(Bool(value))
          }
          fn visit_str<E: Error>(self, value: &str) -> Result<Bool, E> {
            match value {
              "true" => Ok(Bool(true)),
              "false" => Ok(Bool(false)),
              _ => Err(E::custom("expected true or false")),
            }
          }
        }
        deserializer.deserialize_any(BoolVisitor)
      }
    }
    Option::<Bool>::deserialize(deserializer).map(|value| value.map(|value| value.0))
  }
}

#[cfg(feature = "serde")]
mod simulation_txns {
  use packvec::{ThinVec, Utf8Bytes};
  use serde::{Deserialize, Deserializer, Serializer, de::Error as _, ser::Error as _};
  use serde_json::value::RawValue;
  use std::{string::String, vec::Vec};

  pub(super) fn serialize<S: Serializer>(
    value: &Option<ThinVec<Utf8Bytes>>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    let Some(txns) = value else {
      return serializer.serialize_none();
    };
    let mut encoded = String::from("[");
    for (index, txn) in txns.iter().enumerate() {
      let raw: &RawValue = serde_json::from_str(txn.as_str()).map_err(S::Error::custom)?;
      if !raw.get().starts_with('{') {
        return Err(S::Error::custom(
          "simulation transaction must be a JSON object",
        ));
      }
      if index != 0 {
        encoded.push(',');
      }
      encoded.push_str(raw.get());
    }
    encoded.push(']');
    serializer.serialize_some(&encoded)
  }

  pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<ThinVec<Utf8Bytes>>, D::Error> {
    let Some(encoded) = Option::<String>::deserialize(deserializer)? else {
      return Ok(None);
    };
    let raw: Vec<&RawValue> = serde_json::from_str(&encoded).map_err(D::Error::custom)?;
    let mut txns = Vec::with_capacity(raw.len());
    for txn in raw {
      if !txn.get().starts_with('{') {
        return Err(D::Error::custom(
          "simulation transaction must be a JSON object",
        ));
      }
      txns.push(Utf8Bytes::copy_from_str(txn.get()));
    }
    Ok(Some(ThinVec::from_slice(&txns)))
  }
}

/// Chain and Endpoint contract metadata returned by `query?type=contracts`.
///
/// Live-verified wire quirk: `chain_id` is serialized as a quoted JSON string (`"57073"` on Ink
/// Mainnet, `"763373"` on Ink Sepolia Testnet).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Contracts {
  /// Ink L2 chain ID (quoted string on the wire).
  chain_id: ChainId,
  /// Core Endpoint contract address (used as EIP-712 `verifyingContract` for non-order executes).
  endpoint_addr: EvmAddress,
}

/// Active `tx_nonce` and `order_nonce` returned by `query?type=nonces`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Nonces {
  /// Sequential transaction nonce for non-order executes (stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  tx_nonce: u64,
  /// Latest order nonce for the address (stringified `u64`).
  order_nonce: OrderNonce,
}

/// Trading rule, fee, weight, and lifecycle metadata for a single symbol in `query?type=symbols`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SymbolInfo {
  /// Product class (`"spot"` or `"perp"`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  product_type: ProductType,
  /// Numeric product identifier.
  product_id: ProductId,
  /// Canonical product symbol (for example, `BTC-PERP`, `WETH`, `USDJPY-PERP`).
  symbol: Symbol,
  /// Minimum price tick increment in `x18`.
  price_increment_x18: I128X18,
  /// Quantity lot increment in `x18`.
  size_increment: I128X18,
  /// Minimum allowed order size in `x18`.
  min_size: I128X18,
  /// Base maker fee rate in `x18`.
  maker_fee_rate_x18: I128X18,
  /// Base taker fee rate in `x18`.
  taker_fee_rate_x18: I128X18,
  /// Initial margin weight for long positions / spot collateral in `x18`.
  long_weight_initial_x18: I128X18,
  /// Maintenance margin weight for long positions / spot collateral in `x18`.
  long_weight_maintenance_x18: I128X18,
  /// Optional initial margin weight for short positions in `x18`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  short_weight_initial_x18: Option<I128X18>,
  /// Optional maintenance margin weight for short positions in `x18`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  short_weight_maintenance_x18: Option<I128X18>,
  /// Maximum open interest cap in `x18` (present on perpetual markets).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_open_interest_x18: Option<I128X18>,
  /// Current trading lifecycle status (`"live"`, `"reduce_only"`, etc.).
  trading_status: TradingStatus,
  /// Whether this market restricts positions exclusively to isolated margin.
  #[cfg_attr(feature = "serde", serde(default))]
  isolated_only: bool,
  /// Optional delisted indicator flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  delisted: Option<bool>,
}

/// Deterministic symbol metadata map keyed by [`Symbol`].
pub type SymbolsMap = BTreeMap<Symbol, SymbolInfo>;

/// Response payload returned by `query?type=symbols`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SymbolsData {
  /// Map from product symbol to [`SymbolInfo`].
  symbols: SymbolsMap,
}

/// Margin risk weights for a spot or perpetual product.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RiskParams {
  /// Long initial margin weight (`x18`).
  long_weight_initial_x18: I128X18,
  /// Short initial margin weight (`x18`).
  short_weight_initial_x18: I128X18,
  /// Long maintenance margin weight (`x18`).
  long_weight_maintenance_x18: I128X18,
  /// Short maintenance margin weight (`x18`).
  short_weight_maintenance_x18: I128X18,
  /// Large position penalty factor (`x18`), when configured.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  large_position_penalty_x18: Option<I128X18>,
  /// Optional risk engine reference price (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price_x18: Option<I128X18>,
}

/// Order book tick, lot, and fee parameters embedded in [`SpotProduct`] and [`PerpProduct`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BookInfo {
  /// Minimum order size increment (`x18`).
  size_increment: I128X18,
  /// Minimum price tick increment (`x18`).
  price_increment_x18: I128X18,
  /// Minimum allowed order size (`x18`).
  min_size: I128X18,
  /// Cumulative sequencer fees collected on this book (`x18`).
  collected_fees: I128X18,
  /// Optional LP spread parameter (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  lp_spread_x18: Option<I128X18>,
}

/// Spot money-market interest rate curve and token configuration.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotProductConfig {
  /// Underlying ERC-20 token contract address on Ink L2.
  token: EvmAddress,
  /// Interest utilization kink point (`x18`).
  interest_inflection_util_x18: I128X18,
  /// Minimum annual borrow rate floor (`x18`).
  interest_floor_x18: I128X18,
  /// Borrow rate slope below the utilization kink (`x18`).
  interest_small_cap_x18: I128X18,
  /// Borrow rate slope above the utilization kink (`x18`).
  interest_large_cap_x18: I128X18,
  /// Optional withdrawal fee (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  withdraw_fee_x18: Option<I128X18>,
  /// Optional minimum deposit interest rate (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  min_deposit_rate_x18: Option<I128X18>,
}

/// Dynamic money-market state for a [`SpotProduct`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotProductState {
  /// Cumulative deposit interest multiplier (`x18`).
  cumulative_deposits_multiplier_x18: I128X18,
  /// Cumulative borrow interest multiplier (`x18`).
  cumulative_borrows_multiplier_x18: I128X18,
  /// Total normalized deposits across all subaccounts (`x18`).
  total_deposits_normalized: I128X18,
  /// Total normalized borrows across all subaccounts (`x18`).
  total_borrows_normalized: I128X18,
}

/// Full spot product specification and money-market state.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotProduct {
  /// Numeric product identifier (`0` = `USDT0` quote collateral).
  product_id: ProductId,
  /// Current oracle price in quote units (`x18`).
  oracle_price_x18: I128X18,
  /// Margin risk weights.
  risk: RiskParams,
  /// Token address and money-market interest curve configuration.
  config: SpotProductConfig,
  /// Live cumulative multipliers and normalized deposit/borrow totals.
  state: SpotProductState,
  /// Order book sizing, tick, and fee parameters.
  book_info: BookInfo,
}

/// Dynamic funding and open-interest state for a [`PerpProduct`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PerpProductState {
  /// Cumulative funding index for long positions (`x18`).
  cumulative_funding_long_x18: I128X18,
  /// Cumulative funding index for short positions (`x18`).
  cumulative_funding_short_x18: I128X18,
  /// Available quote amount eligible for PnL settlement (`x18`).
  available_settle: I128X18,
  /// Aggregate perpetual open interest (`x18`).
  open_interest: I128X18,
}

/// Full perpetual product specification and live funding/OI state.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PerpProduct {
  /// Numeric product identifier (for example, `2` = `BTC-PERP`).
  product_id: ProductId,
  /// Current oracle price (`x18`).
  oracle_price_x18: I128X18,
  /// Margin risk weights.
  risk: RiskParams,
  /// Live funding indices, settlement pool, and open interest.
  state: PerpProductState,
  /// Order book sizing, tick, and fee parameters.
  book_info: BookInfo,
}

/// Response payload for `query?type=all_products` (16 spot + 84 perp on Ink Mainnet).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AllProducts {
  /// Spot and quote collateral products.
  #[view(get(const = false))]
  spot_products: ThinVec<SpotProduct>,
  /// Perpetual futures products.
  #[view(get(const = false))]
  perp_products: ThinVec<PerpProduct>,
}

/// Cross-chain product snapshot returned by `query?type=edge_all_products`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EdgeAllProducts {
  /// Map from chain ID to that chain's [`AllProducts`] catalog.
  edge_all_products: BTreeMap<ChainId, AllProducts>,
}

/// L2 order book snapshot returned by `query?type=market_liquidity`.
///
/// Each level is a `[price_x18, qty_x18]` pair; `timestamp` is quoted Unix nanoseconds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderBook {
  /// Resting bid levels `[price_x18, size_x18]` sorted from best bid downward.
  #[view(get(const = false))]
  bids: ThinVec<[I128X18; 2]>,
  /// Resting ask levels `[price_x18, size_x18]` sorted from best ask upward.
  #[view(get(const = false))]
  asks: ThinVec<[I128X18; 2]>,
  /// Optional product ID echoed by the gateway.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_id: Option<ProductId>,
  /// Snapshot timestamp in Unix nanoseconds (quoted string).
  timestamp: TimestampNs,
}

/// Top-of-book best bid and ask returned by `query?type=market_price` and inside [`MarketPrices`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketPrice {
  /// Target product identifier.
  product_id: ProductId,
  /// Current best bid price (`x18`).
  bid_x18: I128X18,
  /// Current best ask price (`x18`).
  ask_x18: I128X18,
}

/// Batch BBO response returned by `query?type=market_prices`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketPrices {
  /// BBO quotes per requested product.
  #[view(get(const = false))]
  market_prices: ThinVec<MarketPrice>,
}

/// Resting open order returned by `query?type=order`, `query?type=orders`, and cancel responses.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenOrder {
  /// Product ID of the resting order.
  product_id: ProductId,
  /// Owning 32-byte subaccount.
  sender: Subaccount,
  /// Limit price (`x18`).
  price_x18: I128X18,
  /// Original signed order quantity (`x18`, `> 0` buy, `< 0` sell).
  amount: I128X18,
  /// Order expiration timestamp in Unix seconds.
  expiration: TimestampSec,
  /// Packed 64-bit order nonce.
  nonce: OrderNonce,
  /// Remaining unfilled signed quantity (`x18`).
  unfilled_amount: I128X18,
  /// 32-byte EIP-712 order digest.
  digest: OrderDigest,
  /// Placement timestamp in Unix seconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_sec_as_int"))]
  placed_at: TimestampSec,
  /// Optional 128-bit bit-packed order appendix.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  appendix: Option<OrderAppendix>,
  /// Optional parsed time-in-force mode.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_type: Option<OrderType>,
  /// Optional client-assigned numeric order ID.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
}

/// Per-product open order group inside [`SubaccountOrders`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ProductOrderList {
  /// Target product ID.
  product_id: ProductId,
  /// Currently open orders on `product_id`.
  #[view(get(const = false))]
  orders: ThinVec<OpenOrder>,
}

/// Open orders for a subaccount across one or more products (`query?type=orders`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountOrders {
  /// Owning subaccount.
  sender: Subaccount,
  /// Open orders grouped by product ID.
  #[view(get(const = false))]
  product_orders: ThinVec<ProductOrderList>,
}

/// Open orders scoped to a single `(sender, product_id)` pair.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ProductOrders {
  /// Owning subaccount.
  sender: Subaccount,
  /// Target product ID.
  product_id: ProductId,
  /// Currently open orders on `product_id`.
  #[view(get(const = false))]
  orders: ThinVec<OpenOrder>,
}

/// Single margin health bucket (`assets`, `liabilities`, `health` in `x18`).
///
/// Inside [`SubaccountInfo`], `healths` holds the 3-element array
/// `[initial, maintenance, unweighted]`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct HealthSnapshot {
  /// Risk-weighted or unweighted asset valuation (`x18`).
  assets: I128X18,
  /// Risk-weighted or unweighted liability valuation (`x18`).
  liabilities: I128X18,
  /// Net solvency (`assets - liabilities` in `x18`).
  health: I128X18,
}

/// Inner balance wrapper on [`SpotBalance`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotBalanceAmount {
  /// Signed spot balance (`> 0` deposit/holding, `< 0` money-market borrow, in `x18`).
  amount: I128X18,
  /// Optional last cumulative funding snapshot (`x18`, present on some NLP balance payloads).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  last_cumulative_funding_x18: Option<I128X18>,
}

/// Subaccount spot balance entry inside [`SubaccountInfo`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotBalance {
  /// Spot product identifier (`0` = `USDT0`).
  product_id: ProductId,
  /// Signed balance wrapper.
  balance: SpotBalanceAmount,
}

/// Inner position wrapper on [`PerpBalance`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PerpBalanceAmount {
  /// Signed base position size (`> 0` long, `< 0` short, in `x18`).
  amount: I128X18,
  /// Virtual quote balance tracking entry notional and unsettled PnL (`x18`).
  v_quote_balance: I128X18,
  /// Cumulative funding index snapshot at the last position update (`x18`).
  last_cumulative_funding_x18: I128X18,
}

/// Subaccount perpetual position entry inside [`SubaccountInfo`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PerpBalance {
  /// Perpetual product identifier.
  product_id: ProductId,
  /// Position size, virtual quote balance, and cumulative funding snapshot.
  balance: PerpBalanceAmount,
}

/// Subaccount state before the transactions in a simulation were applied.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountPreState {
  /// Health snapshots before simulation, in venue order.
  #[view(get(const = false))]
  healths: ThinVec<HealthSnapshot>,
  /// Per-health-group contributions before simulation.
  #[view(get(const = false))]
  health_contributions: ThinVec<[I128X18; 3]>,
  /// Spot balances before simulation.
  #[view(get(const = false))]
  spot_balances: ThinVec<SpotBalance>,
  /// Perpetual balances before simulation.
  #[view(get(const = false))]
  perp_balances: ThinVec<PerpBalance>,
}

/// Complete unified cross-margin subaccount snapshot returned by `query?type=subaccount_info` and
/// embedded inside [`NlpPool`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountInfo {
  /// 32-byte subaccount identifier.
  subaccount: Subaccount,
  /// Whether this subaccount has been initialized on the sequencer.
  exists: bool,
  /// 3-element unified cross-margin health vector `[initial, maintenance, unweighted]`.
  healths: [HealthSnapshot; 3],
  /// Per-health-group `[initial, maintenance, unweighted]` contributions (`x18`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  health_contributions: ThinVec<[I128X18; 3]>,
  /// Number of spot balances returned.
  spot_count: u32,
  /// Number of perpetual balances returned.
  perp_count: u32,
  /// Spot deposits, borrows, and NLP share balances.
  #[view(get(const = false))]
  spot_balances: ThinVec<SpotBalance>,
  /// Open perpetual positions.
  #[view(get(const = false))]
  perp_balances: ThinVec<PerpBalance>,
  /// Spot product snapshots used in the health calculation.
  #[view(get(const = false))]
  spot_products: ThinVec<SpotProduct>,
  /// Perpetual product snapshots used in the health calculation.
  #[view(get(const = false))]
  perp_products: ThinVec<PerpProduct>,
  /// State before simulation, when requested and returned.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pre_state: Option<SubaccountPreState>,
}

impl SubaccountInfo {
  /// Returns the initial margin [`HealthSnapshot`] (`healths[0]`).
  #[inline]
  pub const fn initial_health(&self) -> &HealthSnapshot {
    &self.healths[0]
  }

  /// Returns the maintenance margin [`HealthSnapshot`] (`healths[1]`).
  #[inline]
  pub const fn maintenance_health(&self) -> &HealthSnapshot {
    &self.healths[1]
  }

  /// Returns the unweighted equity [`HealthSnapshot`] (`healths[2]`).
  #[inline]
  pub const fn unweighted_health(&self) -> &HealthSnapshot {
    &self.healths[2]
  }

  /// Returns the [`HealthSnapshot`] selected by `kind`.
  #[inline]
  pub const fn health(&self, kind: HealthKind) -> &HealthSnapshot {
    &self.healths[kind.index()]
  }
}

/// Active isolated-margin position living in a derived isolated subaccount
/// (`query?type=isolated_positions`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IsolatedPosition {
  /// Derived 32-byte isolated subaccount identifier.
  subaccount: Subaccount,
  /// Isolated quote collateral balance (`USDT0`).
  quote_balance: SpotBalance,
  /// Isolated perpetual position balance.
  base_balance: PerpBalance,
  /// Quote product snapshot.
  quote_product: SpotProduct,
  /// Base perpetual product snapshot.
  base_product: PerpProduct,
  /// Optional quote health contributions `[initial, maintenance, unweighted]`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote_healths: Option<[I128X18; 3]>,
  /// Optional base position health contributions `[initial, maintenance, unweighted]`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base_healths: Option<[I128X18; 3]>,
  /// Optional aggregated isolated `[initial, maintenance, unweighted]` health vector.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  healths: Option<[HealthSnapshot; 3]>,
}

/// Response payload for `query?type=isolated_positions`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IsolatedPositions {
  /// Active isolated margin positions linked to the queried cross subaccount.
  #[view(get(const = false))]
  isolated_positions: ThinVec<IsolatedPosition>,
}

/// Response payload for `query?type=max_order_size`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxOrderSize {
  /// Maximum order quantity in `x18` respecting current leverage and margin health.
  max_order_size: I128X18,
}

/// Response payload for `query?type=max_withdrawable`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxWithdrawable {
  /// Maximum withdrawable spot quantity in `x18`.
  max_withdrawable: I128X18,
  /// Dynamic fee reserved in `x18`, when returned.
  #[view(new(init(value = None)))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_x18: Option<I128X18>,
}

/// Response payload for `query?type=max_nlp_mintable` and `query?type=max_nlp_burnable`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxNlpAmount {
  /// Maximum mintable quote collateral amount (`x18`, present on `max_nlp_mintable`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_quote_amount: Option<I128X18>,
  /// Maximum burnable NLP share amount (`x18`, present on `max_nlp_burnable`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_nlp_amount: Option<I128X18>,
}

/// Single NLP (Nado Liquidity Provider) vault pool entry inside [`NlpPoolInfo`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NlpPool {
  /// Numeric NLP pool identifier.
  pool_id: u64,
  /// Pool subaccount identifier (for example, `0x0000...0002` for pool 0).
  subaccount: Subaccount,
  /// Pool owner / controller EVM address.
  owner: EvmAddress,
  /// Relative liquidity balance weight (`x18`).
  balance_weight_x18: I128X18,
  /// Full embedded cross-margin state of the pool subaccount.
  subaccount_info: Box<SubaccountInfo>,
  /// Currently resting open orders held by this NLP vault pool.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  open_orders: ThinVec<OpenOrder>,
}

/// Response payload for `query?type=nlp_pool_info`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NlpPoolInfo {
  /// Active NLP vault pools.
  #[view(get(const = false))]
  nlp_pools: ThinVec<NlpPool>,
}

/// Individual time-locked NLP vault share lot inside [`NlpLockedBalances`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NlpLockedBalance {
  /// Locked NLP share spot balance.
  balance: SpotBalance,
  /// Unlock timestamp in Unix seconds.
  unlocked_at: TimestampSec,
}

/// Response payload for `query?type=nlp_locked_balances`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NlpLockedBalances {
  /// Total locked NLP share spot balance.
  balance_locked: SpotBalance,
  /// Total unlocked NLP share spot balance eligible for immediate burn.
  balance_unlocked: SpotBalance,
  /// Individual lockup entries with unlock timestamps.
  #[view(get(const = false))]
  locked_balances: ThinVec<NlpLockedBalance>,
}

/// Per-product fee schedule and sequencer fees returned by `query?type=fee_rates`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FeeRates {
  /// Per-product taker fee rates indexed by product ID (`x18`).
  #[view(get(const = false))]
  taker_fee_rates_x18: ThinVec<I128X18>,
  /// Per-product maker fee rates indexed by product ID (`x18`).
  #[view(get(const = false))]
  maker_fee_rates_x18: ThinVec<I128X18>,
  /// Sequencer fee charged on liquidations (`x18`).
  liquidation_sequencer_fee: I128X18,
  /// Sequencer fee charged on health checks (`x18`).
  health_check_sequencer_fee: I128X18,
  /// Fixed taker sequencer fee per match (`x18`).
  taker_sequencer_fee: I128X18,
  /// Per-product withdrawal sequencer fees (`x18`).
  #[view(get(const = false))]
  withdraw_sequencer_fees: ThinVec<I128X18>,
  /// Optional account fee tier level.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_tier: Option<u32>,
}

/// Operation kind priced by `query?type=dynamic_fee_quote` (`"withdrawal"` or `"transfer_quote"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum DynamicFeeQuoteKind {
  /// Dynamic sequencer fee quote for `withdraw_collateral_v2` (`"withdrawal"`).
  #[view(str = "withdrawal")]
  #[cfg_attr(feature = "serde", serde(rename = "withdrawal"))]
  Withdrawal,
  /// Dynamic sequencer fee quote for `transfer_quote_v2` (`"transfer_quote"`).
  #[view(str = "transfer_quote")]
  #[cfg_attr(feature = "serde", serde(rename = "transfer_quote"))]
  TransferQuote,
}

impl DynamicFeeQuoteKind {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "withdrawal" => Ok(Self::Withdrawal),
      "transfer_quote" => Ok(Self::TransferQuote),
      _ => Err(ParseEnumError::new("DynamicFeeQuoteKind")),
    }
  }
}

closed_str_enum_impls!(DynamicFeeQuoteKind, ParseEnumError);

/// Dynamic sequencer fee quote returned by `query?type=dynamic_fee_quote`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DynamicFeeQuote {
  /// Fee the request would be charged right now (`x18`, never above `fee_cap_x18`).
  required_fee_x18: I128X18,
  /// Flat V1 fee cap for this withdrawal or transfer (`x18`).
  fee_cap_x18: I128X18,
  /// Current V2 demand pressure (`0` to `1e18`, `x18`).
  pressure_x18: I128X18,
}

/// Correlated `[spot_product_id, perp_product_id]` health offset pair inside [`HealthGroups`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct HealthGroup {
  /// Spot product identifier in the health group.
  spot_product_id: ProductId,
  /// Correlated perpetual product identifier in the health group.
  perp_product_id: ProductId,
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserializer, Serializer};

  impl Serialize for HealthGroup {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      [self.spot_product_id, self.perp_product_id].serialize(serializer)
    }
  }

  impl<'de> Deserialize<'de> for HealthGroup {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      let [spot_product_id, perp_product_id] = <[ProductId; 2]>::deserialize(deserializer)?;
      Ok(Self {
        spot_product_id,
        perp_product_id,
      })
    }
  }
};

/// Response payload for `query?type=health_groups`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct HealthGroups {
  /// Correlated spot/perp health offset pairs.
  #[view(get(const = false))]
  health_groups: ThinVec<HealthGroup>,
}

/// Response payload for `query?type=linked_signer`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LinkedSigner {
  /// Currently authorized full-execute linked signer address (`EvmAddress::ZERO` if none).
  linked_signer: EvmAddress,
}

/// Response payload for `query?type=order_signers`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderSigners {
  /// Delegated trade-only order signer EVM addresses for the subaccount.
  #[view(get(const = false))]
  order_signers: ThinVec<EvmAddress>,
}

/// Insurance fund balance returned by `query?type=insurance`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Insurance {
  /// Current insurance fund balance (`x18`).
  insurance: I128X18,
}

// ---------------------------------------------------------------------------
// Gateway v1 Query Request Structs & Tagged Request Enum
// ---------------------------------------------------------------------------

/// Query parameters for `type = "nonces"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NoncesQuery {
  /// EVM wallet address whose nonces are requested.
  address: EvmAddress,
}

/// Query parameters for `type = "symbols"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SymbolsQuery {
  /// Optional filter by product class (`spot` or `perp`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_type: Option<ProductType>,
  /// Optional list of product IDs to return.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_ids: Option<ThinVec<ProductId>>,
}

/// Query parameters for `type = "market_liquidity"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketLiquidityQuery {
  /// Target product ID.
  product_id: ProductId,
  /// Maximum number of bid/ask levels to return per side.
  depth: u32,
}

/// Query parameters for `type = "market_price"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketPriceQuery {
  /// Target product ID.
  product_id: ProductId,
}

/// Query parameters for `type = "market_prices"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketPricesQuery {
  /// Product IDs to fetch BBO quotes for.
  #[view(get(const = false))]
  product_ids: ThinVec<ProductId>,
}

/// Query parameters for `type = "order"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderQuery {
  /// Product ID of the order.
  product_id: ProductId,
  /// 32-byte EIP-712 order digest.
  digest: OrderDigest,
}

/// Query parameters for `type = "orders"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrdersQuery {
  /// Subaccount whose open orders are requested.
  sender: Subaccount,
  /// Product IDs to retrieve open orders for.
  #[view(default(value = ThinVec::empty()), get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  product_ids: ThinVec<ProductId>,
}

/// Query parameters for `type = "subaccount_info"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountInfoQuery {
  /// Subaccount to inspect.
  subaccount: Subaccount,
  /// Optional dry-run simulation JSON payloads (`txns`).
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "simulation_txns"
    )
  )]
  txns: Option<ThinVec<Utf8Bytes>>,
  /// Request the state before the simulated transactions are applied.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "query_bool")
  )]
  pre_state: Option<bool>,
}

impl SubaccountInfoQuery {
  /// Returns whether every supplied simulation transaction is a complete JSON object.
  pub fn txns_are_valid(&self) -> bool {
    self.txns.as_ref().is_none_or(|txns| {
      txns.iter().all(|txn| {
        serde_json::from_str::<&serde_json::value::RawValue>(txn.as_str())
          .is_ok_and(|raw| raw.get().starts_with('{'))
      })
    })
  }
}

/// Query parameters for `type = "isolated_positions"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IsolatedPositionsQuery {
  /// Parent cross-margin subaccount.
  subaccount: Subaccount,
}

/// Query parameters for `type = "max_order_size"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxOrderSizeQuery {
  /// Subaccount placing the hypothetical order.
  sender: Subaccount,
  /// Target product ID.
  product_id: ProductId,
  /// Limit price (`x18`).
  price_x18: I128X18,
  /// Direction string (`"long"` or `"short"`).
  direction: crate::enums::PositionDirection,
  /// Optional spot leverage toggle.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "query_bool")
  )]
  spot_leverage: Option<bool>,
  /// Optional reduce-only constraint.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "query_bool")
  )]
  reduce_only: Option<bool>,
  /// Optional isolated margin toggle.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "query_bool")
  )]
  isolated: Option<bool>,
  /// Optional average execution price for a scale order (`x18`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  avg_price_x18: Option<I128X18>,
}

/// Query parameters for `type = "max_withdrawable"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxWithdrawableQuery {
  /// Subaccount querying withdrawable collateral.
  sender: Subaccount,
  /// Target spot product ID.
  product_id: ProductId,
  /// Optional spot margin borrow toggle.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "query_bool")
  )]
  spot_leverage: Option<bool>,
  /// Request a dynamic fee estimate instead of the flat withdrawal fee.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "query_bool")
  )]
  dynamic_fee: Option<bool>,
  /// Recipient for a quote transfer estimate; valid only for product `0`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  recipient: Option<Subaccount>,
}

/// Query parameters for `type = "max_nlp_mintable"` and `type = "max_nlp_burnable"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxNlpQuery {
  /// Target subaccount.
  sender: Subaccount,
  /// Optional spot leverage toggle (used by `max_nlp_mintable`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "query_bool")
  )]
  spot_leverage: Option<bool>,
}

/// Query parameters for `type = "nlp_locked_balances"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NlpLockedBalancesQuery {
  /// Subaccount whose NLP lockups are requested.
  subaccount: Subaccount,
}

/// Query parameters for `type = "fee_rates"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FeeRatesQuery {
  /// Subaccount whose fee rates are requested.
  sender: Subaccount,
}

/// Query parameters for `type = "dynamic_fee_quote"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DynamicFeeQuoteQuery {
  /// Target V2 operation class (`"withdrawal"` or `"transfer_quote"`).
  kind: DynamicFeeQuoteKind,
  /// 32-byte sender subaccount.
  sender: Subaccount,
  /// Spot product ID to withdraw (required when `kind == DynamicFeeQuoteKind::Withdrawal`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_id: Option<ProductId>,
  /// 32-byte recipient subaccount (required when `kind == DynamicFeeQuoteKind::TransferQuote`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  recipient: Option<Subaccount>,
}

impl DynamicFeeQuoteQuery {
  /// Creates a `dynamic_fee_quote` query for a V2 collateral withdrawal.
  #[inline]
  pub const fn withdrawal(sender: Subaccount, product_id: ProductId) -> Self {
    Self {
      kind: DynamicFeeQuoteKind::Withdrawal,
      sender,
      product_id: Some(product_id),
      recipient: None,
    }
  }

  /// Creates a `dynamic_fee_quote` query for a V2 quote transfer.
  #[inline]
  pub const fn transfer_quote(sender: Subaccount, recipient: Subaccount) -> Self {
    Self {
      kind: DynamicFeeQuoteKind::TransferQuote,
      sender,
      product_id: None,
      recipient: Some(recipient),
    }
  }
}

/// Query parameters for `type = "linked_signer"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LinkedSignerQuery {
  /// Subaccount whose linked signer is requested.
  subaccount: Subaccount,
}

/// Query parameters for `type = "order_signers"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderSignersQuery {
  /// Subaccount whose trade-only order signers are requested.
  subaccount: Subaccount,
}

/// Internally tagged (`"type"`) Nado Gateway v1 query request (`POST /v1/query`).
///
/// Uses empty struct variants on the internal serde wire representation so `strict-serde`
/// `deny_unknown_fields` rejects unexpected fields on parameterless queries (`status`, `contracts`,
/// `all_products`, `edge_all_products`, `nlp_pool_info`, `health_groups`, `insurance`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum GatewayQuery {
  /// Sequencer status check (`{"type": "status"}`).
  Status,
  /// Chain ID and Endpoint address (`{"type": "contracts"}`).
  Contracts,
  /// Address transaction & order nonces (`{"type": "nonces", ...}`).
  Nonces(NoncesQuery),
  /// Symbol specifications (`{"type": "symbols", ...}`).
  Symbols(SymbolsQuery),
  /// All spot and perpetual products (`{"type": "all_products"}`).
  AllProducts,
  /// Cross-chain product snapshot (`{"type": "edge_all_products"}`).
  EdgeAllProducts,
  /// L2 order book snapshot (`{"type": "market_liquidity", ...}`).
  MarketLiquidity(MarketLiquidityQuery),
  /// Single product BBO (`{"type": "market_price", ...}`).
  MarketPrice(MarketPriceQuery),
  /// Multi-product BBO (`{"type": "market_prices", ...}`).
  MarketPrices(MarketPricesQuery),
  /// Single resting order lookup (`{"type": "order", ...}`).
  Order(OrderQuery),
  /// Open orders for a subaccount (`{"type": "orders", ...}`).
  Orders(OrdersQuery),
  /// Unified cross-margin subaccount state (`{"type": "subaccount_info", ...}`).
  SubaccountInfo(SubaccountInfoQuery),
  /// Active isolated margin positions (`{"type": "isolated_positions", ...}`).
  IsolatedPositions(IsolatedPositionsQuery),
  /// Max order size query (`{"type": "max_order_size", ...}`).
  MaxOrderSize(MaxOrderSizeQuery),
  /// Max withdrawable spot quantity (`{"type": "max_withdrawable", ...}`).
  MaxWithdrawable(MaxWithdrawableQuery),
  /// Max NLP mintable quote amount (`{"type": "max_nlp_mintable", ...}`).
  MaxNlpMintable(MaxNlpQuery),
  /// Max NLP burnable share amount (`{"type": "max_nlp_burnable", ...}`).
  MaxNlpBurnable(MaxNlpQuery),
  /// NLP vault pool info (`{"type": "nlp_pool_info"}`).
  NlpPoolInfo,
  /// Locked/unlocked NLP vault balances (`{"type": "nlp_locked_balances", ...}`).
  NlpLockedBalances(NlpLockedBalancesQuery),
  /// Account fee schedule (`{"type": "fee_rates", ...}`).
  FeeRates(FeeRatesQuery),
  /// Dynamic sequencer fee quote (`{"type": "dynamic_fee_quote", ...}`).
  DynamicFeeQuote(DynamicFeeQuoteQuery),
  /// Correlated spot/perp health groups (`{"type": "health_groups"}`).
  HealthGroups,
  /// Active linked signer (`{"type": "linked_signer", ...}`).
  LinkedSigner(LinkedSignerQuery),
  /// Active trade-only order signers (`{"type": "order_signers", ...}`).
  OrderSigners(OrderSignersQuery),
  /// Insurance fund balance (`{"type": "insurance"}`).
  Insurance,
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserializer, Serializer};

  #[derive(Serialize)]
  #[serde(tag = "type", rename_all = "snake_case")]
  enum GatewayQueryRef<'a> {
    Status {},
    Contracts {},
    Nonces(&'a NoncesQuery),
    Symbols(&'a SymbolsQuery),
    AllProducts {},
    EdgeAllProducts {},
    MarketLiquidity(&'a MarketLiquidityQuery),
    MarketPrice(&'a MarketPriceQuery),
    MarketPrices(&'a MarketPricesQuery),
    Order(&'a OrderQuery),
    Orders(&'a OrdersQuery),
    SubaccountInfo(&'a SubaccountInfoQuery),
    IsolatedPositions(&'a IsolatedPositionsQuery),
    MaxOrderSize(&'a MaxOrderSizeQuery),
    MaxWithdrawable(&'a MaxWithdrawableQuery),
    MaxNlpMintable(&'a MaxNlpQuery),
    MaxNlpBurnable(&'a MaxNlpQuery),
    NlpPoolInfo {},
    NlpLockedBalances(&'a NlpLockedBalancesQuery),
    FeeRates(&'a FeeRatesQuery),
    DynamicFeeQuote(&'a DynamicFeeQuoteQuery),
    HealthGroups {},
    LinkedSigner(&'a LinkedSignerQuery),
    OrderSigners(&'a OrderSignersQuery),
    Insurance {},
  }

  #[derive(Deserialize)]
  #[serde(tag = "type", rename_all = "snake_case")]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  enum GatewayQueryWire {
    Status {},
    Contracts {},
    Nonces(NoncesQuery),
    Symbols(SymbolsQuery),
    AllProducts {},
    EdgeAllProducts {},
    MarketLiquidity(MarketLiquidityQuery),
    MarketPrice(MarketPriceQuery),
    MarketPrices(MarketPricesQuery),
    Order(OrderQuery),
    Orders(OrdersQuery),
    SubaccountInfo(SubaccountInfoQuery),
    IsolatedPositions(IsolatedPositionsQuery),
    MaxOrderSize(MaxOrderSizeQuery),
    MaxWithdrawable(MaxWithdrawableQuery),
    MaxNlpMintable(MaxNlpQuery),
    MaxNlpBurnable(MaxNlpQuery),
    NlpPoolInfo {},
    NlpLockedBalances(NlpLockedBalancesQuery),
    FeeRates(FeeRatesQuery),
    DynamicFeeQuote(DynamicFeeQuoteQuery),
    HealthGroups {},
    LinkedSigner(LinkedSignerQuery),
    OrderSigners(OrderSignersQuery),
    Insurance {},
  }

  impl Serialize for GatewayQuery {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let wire = match self {
        Self::Status => GatewayQueryRef::Status {},
        Self::Contracts => GatewayQueryRef::Contracts {},
        Self::Nonces(v) => GatewayQueryRef::Nonces(v),
        Self::Symbols(v) => GatewayQueryRef::Symbols(v),
        Self::AllProducts => GatewayQueryRef::AllProducts {},
        Self::EdgeAllProducts => GatewayQueryRef::EdgeAllProducts {},
        Self::MarketLiquidity(v) => GatewayQueryRef::MarketLiquidity(v),
        Self::MarketPrice(v) => GatewayQueryRef::MarketPrice(v),
        Self::MarketPrices(v) => GatewayQueryRef::MarketPrices(v),
        Self::Order(v) => GatewayQueryRef::Order(v),
        Self::Orders(v) => GatewayQueryRef::Orders(v),
        Self::SubaccountInfo(v) => GatewayQueryRef::SubaccountInfo(v),
        Self::IsolatedPositions(v) => GatewayQueryRef::IsolatedPositions(v),
        Self::MaxOrderSize(v) => GatewayQueryRef::MaxOrderSize(v),
        Self::MaxWithdrawable(v) => GatewayQueryRef::MaxWithdrawable(v),
        Self::MaxNlpMintable(v) => GatewayQueryRef::MaxNlpMintable(v),
        Self::MaxNlpBurnable(v) => GatewayQueryRef::MaxNlpBurnable(v),
        Self::NlpPoolInfo => GatewayQueryRef::NlpPoolInfo {},
        Self::NlpLockedBalances(v) => GatewayQueryRef::NlpLockedBalances(v),
        Self::FeeRates(v) => GatewayQueryRef::FeeRates(v),
        Self::DynamicFeeQuote(v) => GatewayQueryRef::DynamicFeeQuote(v),
        Self::HealthGroups => GatewayQueryRef::HealthGroups {},
        Self::LinkedSigner(v) => GatewayQueryRef::LinkedSigner(v),
        Self::OrderSigners(v) => GatewayQueryRef::OrderSigners(v),
        Self::Insurance => GatewayQueryRef::Insurance {},
      };
      wire.serialize(serializer)
    }
  }

  impl<'de> Deserialize<'de> for GatewayQuery {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      match GatewayQueryWire::deserialize(deserializer)? {
        GatewayQueryWire::Status {} => Ok(Self::Status),
        GatewayQueryWire::Contracts {} => Ok(Self::Contracts),
        GatewayQueryWire::Nonces(v) => Ok(Self::Nonces(v)),
        GatewayQueryWire::Symbols(v) => Ok(Self::Symbols(v)),
        GatewayQueryWire::AllProducts {} => Ok(Self::AllProducts),
        GatewayQueryWire::EdgeAllProducts {} => Ok(Self::EdgeAllProducts),
        GatewayQueryWire::MarketLiquidity(v) => Ok(Self::MarketLiquidity(v)),
        GatewayQueryWire::MarketPrice(v) => Ok(Self::MarketPrice(v)),
        GatewayQueryWire::MarketPrices(v) => Ok(Self::MarketPrices(v)),
        GatewayQueryWire::Order(v) => Ok(Self::Order(v)),
        GatewayQueryWire::Orders(v) => Ok(Self::Orders(v)),
        GatewayQueryWire::SubaccountInfo(v) => Ok(Self::SubaccountInfo(v)),
        GatewayQueryWire::IsolatedPositions(v) => Ok(Self::IsolatedPositions(v)),
        GatewayQueryWire::MaxOrderSize(v) => Ok(Self::MaxOrderSize(v)),
        GatewayQueryWire::MaxWithdrawable(v) => Ok(Self::MaxWithdrawable(v)),
        GatewayQueryWire::MaxNlpMintable(v) => Ok(Self::MaxNlpMintable(v)),
        GatewayQueryWire::MaxNlpBurnable(v) => Ok(Self::MaxNlpBurnable(v)),
        GatewayQueryWire::NlpPoolInfo {} => Ok(Self::NlpPoolInfo),
        GatewayQueryWire::NlpLockedBalances(v) => Ok(Self::NlpLockedBalances(v)),
        GatewayQueryWire::FeeRates(v) => Ok(Self::FeeRates(v)),
        GatewayQueryWire::DynamicFeeQuote(v) => Ok(Self::DynamicFeeQuote(v)),
        GatewayQueryWire::HealthGroups {} => Ok(Self::HealthGroups),
        GatewayQueryWire::LinkedSigner(v) => Ok(Self::LinkedSigner(v)),
        GatewayQueryWire::OrderSigners(v) => Ok(Self::OrderSigners(v)),
        GatewayQueryWire::Insurance {} => Ok(Self::Insurance),
      }
    }
  }
};
