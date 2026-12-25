//! Nado Gateway & Archive v2 human-readable `Decimal` REST models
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

/// Asset metadata returned by `GET /gateway/v2/assets`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2Asset {
  /// Numeric Nado product identifier.
  product_id: ProductId,
  /// Optional ticker identifier (present on tradable spot and perp pairs; `null` on `USDT0`).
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
  /// Product class (`spot` or `perp`; `null` on quote collateral `USDT0`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  market_type: Option<ProductType>,
  /// Taker fee rate as a decimal fraction (`null` on quote collateral `USDT0`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  taker_fee: Option<Decimal>,
  /// Maker fee rate as a decimal fraction (`null` on quote collateral `USDT0`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  maker_fee: Option<Decimal>,
  /// Whether withdrawals are currently enabled.
  can_withdraw: bool,
  /// Whether deposits are currently enabled.
  can_deposit: bool,
}

/// Human-readable L2 order book snapshot returned by `GET /gateway/v2/orderbook`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2OrderBook {
  /// Numeric Nado product identifier, when included by the server.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_id: Option<ProductId>,
  /// Market ticker identifier (for example, `BTC-PERP_USDT0`).
  ticker_id: Symbol,
  /// Bid levels as `[price, quantity]` decimal pairs.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_pair_vec")
  )]
  bids: ThinVec<[Decimal; 2]>,
  /// Ask levels as `[price, quantity]` decimal pairs.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_pair_vec")
  )]
  asks: ThinVec<[Decimal; 2]>,
  /// Snapshot timestamp in Unix milliseconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_ms_as_int"))]
  timestamp: TimestampMs,
}

/// 24-hour market ticker returned by `GET /archive/v2/tickers`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2Ticker {
  /// Numeric Nado product identifier, when included by the server.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_id: Option<ProductId>,
  /// Market ticker identifier.
  ticker_id: Symbol,
  /// Base asset symbol.
  base_currency: Symbol,
  /// Quote asset symbol.
  quote_currency: Symbol,
  /// Most recent traded price.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  last_price: Decimal,
  /// 24-hour volume in base units.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  base_volume: Decimal,
  /// 24-hour volume in quote units.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  quote_volume: Decimal,
  /// 24-hour relative price change percentage.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  price_change_percent_24h: Decimal,
  /// Optional current best bid price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  bid: Option<Decimal>,
  /// Optional current best ask price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  ask: Option<Decimal>,
  /// Optional 24-hour high price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  high: Option<Decimal>,
  /// Optional 24-hour low price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  low: Option<Decimal>,
}

/// Executed trade record returned by `GET /archive/v2/trades`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct V2Trade {
  /// Numeric Nado product identifier, when included by the server.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_id: Option<ProductId>,
  /// Market ticker identifier.
  ticker_id: Symbol,
  /// Exchange-assigned trade identifier.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_num_or_str"))]
  trade_id: u64,
  /// Executed trade price.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  price: Decimal,
  /// Filled base asset quantity.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  base_filled: Decimal,
  /// Filled quote asset notional.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  quote_filled: Decimal,
  /// Trade execution timestamp in Unix seconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_sec_as_int"))]
  timestamp: TimestampSec,
  /// Aggressive trade direction (`"buy"` or `"sell"`).
  trade_type: OrderSide,
}

/// Perpetual or spot contract specification returned by `GET /archive/v2/contracts`.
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
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  last_price: Decimal,
  /// 24-hour volume in base units.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  base_volume: Decimal,
  /// 24-hour volume in quote units.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  quote_volume: Decimal,
  /// Product class (`"perp"` / `"perpetual"` or `"spot"`).
  product_type: ProductType,
  /// Contract reference price.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  contract_price: Decimal,
  /// Currency unit of `contract_price`.
  contract_price_currency: Symbol,
  /// Open interest in base units.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  open_interest: Decimal,
  /// Open interest in USD notional.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  open_interest_usd: Decimal,
  /// Underlying index / oracle price.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  index_price: Decimal,
  /// Current mark price.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  mark_price: Decimal,
  /// Current hourly funding rate.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  funding_rate: Decimal,
  /// Next funding settlement timestamp in Unix seconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_sec_as_int"))]
  next_funding_rate_timestamp: TimestampSec,
  /// 24-hour relative price change percentage.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  price_change_percent_24h: Decimal,
  /// Funding settlement cadence in minutes (for example, `60.0`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  funding_interval_minutes: Option<Decimal>,
  /// Long-side open interest in base units.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  long_open_interest: Option<Decimal>,
  /// Long-side open interest in USD notional.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  long_open_interest_usd: Option<Decimal>,
  /// Short-side open interest in base units.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  short_open_interest: Option<Decimal>,
  /// Short-side open interest in USD notional.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  short_open_interest_usd: Option<Decimal>,
}
