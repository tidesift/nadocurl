//! Nado Gateway & Archive v2 human-readable [`Decimal`](crate::Decimal) REST models
//! (`/v2/assets`, `/v2/orderbook`, `/v2/tickers`, `/v2/trades`, `/v2/contracts`).

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  enums::{OrderSide, ProductType},
  fixed::Decimal,
  ids::{ProductId, Symbol, TimestampMs, TimestampSec},
};

/// Asset metadata returned by `GET /v2/assets`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2Asset {
  /// Numeric Nado product identifier.
  product_id: ProductId,
  /// Optional ticker identifier (present on tradable spot pairs).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ticker_id: Option<Symbol>,
  /// Asset symbol (for example, `USDT0`, `WETH`, `WBTC`).
  symbol: Symbol,
  /// Display name of the asset.
  #[view(get(const = false))]
  name: Utf8Bytes,
  /// Product class (`spot` or `perp`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  market_type: Option<ProductType>,
  /// Taker fee rate as a decimal fraction.
  taker_fee: Decimal,
  /// Maker fee rate as a decimal fraction.
  maker_fee: Decimal,
  /// Whether withdrawals are currently enabled.
  can_withdraw: bool,
  /// Whether deposits are currently enabled.
  can_deposit: bool,
}

/// Human-readable L2 order book snapshot returned by `GET /v2/orderbook`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2OrderBook {
  /// Market ticker identifier (for example, `BTC-PERP_USDT0`).
  ticker_id: Symbol,
  /// Bid levels as `[price, quantity]` decimal pairs.
  #[view(get(const = false))]
  bids: ThinVec<[Decimal; 2]>,
  /// Ask levels as `[price, quantity]` decimal pairs.
  #[view(get(const = false))]
  asks: ThinVec<[Decimal; 2]>,
  /// Snapshot timestamp in Unix milliseconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_ms_as_int"))]
  timestamp: TimestampMs,
}

/// 24-hour market ticker returned by `GET /v2/tickers`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2Ticker {
  /// Market ticker identifier.
  ticker_id: Symbol,
  /// Base asset symbol.
  base_currency: Symbol,
  /// Quote asset symbol.
  quote_currency: Symbol,
  /// Most recent traded price.
  last_price: Decimal,
  /// 24-hour volume in base units.
  base_volume: Decimal,
  /// 24-hour volume in quote units.
  quote_volume: Decimal,
  /// 24-hour relative price change percentage.
  price_change_percent_24h: Decimal,
  /// Optional current best bid price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  bid: Option<Decimal>,
  /// Optional current best ask price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ask: Option<Decimal>,
  /// Optional 24-hour high price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  high: Option<Decimal>,
  /// Optional 24-hour low price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  low: Option<Decimal>,
}

/// Executed trade record returned by `GET /v2/trades`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2Trade {
  /// Market ticker identifier.
  ticker_id: Symbol,
  /// Exchange-assigned trade identifier.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_num_or_str"))]
  trade_id: u64,
  /// Executed trade price.
  price: Decimal,
  /// Filled base asset quantity.
  base_filled: Decimal,
  /// Filled quote asset notional.
  quote_filled: Decimal,
  /// Trade execution timestamp in Unix milliseconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_ms_as_int"))]
  timestamp: TimestampMs,
  /// Aggressive trade direction (`"buy"` or `"sell"`).
  trade_type: OrderSide,
}

/// Perpetual or spot contract specification returned by `GET /v2/contracts`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2Contract {
  /// Market ticker identifier.
  ticker_id: Symbol,
  /// Base asset symbol.
  base_currency: Symbol,
  /// Quote asset symbol.
  quote_currency: Symbol,
  /// Numeric Nado product identifier.
  product_id: ProductId,
  /// Most recent traded price.
  last_price: Decimal,
  /// 24-hour volume in base units.
  base_volume: Decimal,
  /// 24-hour volume in quote units.
  quote_volume: Decimal,
  /// Product class (`"perp"` or `"spot"`).
  product_type: ProductType,
  /// Contract reference price.
  contract_price: Decimal,
  /// Currency unit of `contract_price`.
  contract_price_currency: Symbol,
  /// Open interest in base units.
  open_interest: Decimal,
  /// Open interest in USD notional.
  open_interest_usd: Decimal,
  /// Underlying index / oracle price.
  index_price: Decimal,
  /// Current mark price.
  mark_price: Decimal,
  /// Current hourly funding rate.
  funding_rate: Decimal,
  /// Next funding settlement timestamp in Unix seconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_sec_as_int"))]
  next_funding_rate_timestamp: TimestampSec,
  /// 24-hour relative price change percentage.
  price_change_percent_24h: Decimal,
}
