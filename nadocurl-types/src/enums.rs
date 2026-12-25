//! Closed and open protocol enumerations for Nado REST and WebSocket APIs.

use core::time::Duration;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

pub use crate::error::ErrorCode;
use crate::error::ParseEnumError;

/// Product market class (`"spot"` or `"perp"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ProductType {
  /// Spot or quote collateral product (`"spot"`).
  #[view(str = "spot")]
  #[cfg_attr(feature = "serde", serde(rename = "spot"))]
  Spot,
  /// Perpetual futures contract (`"perp"`, or `"perpetual"` on v2 contracts).
  #[view(str = "perp")]
  #[cfg_attr(feature = "serde", serde(rename = "perp", alias = "perpetual"))]
  Perp,
}

impl ProductType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "spot" => Ok(Self::Spot),
      "perp" => Ok(Self::Perp),
      _ => Err(ParseEnumError::new("ProductType")),
    }
  }
}

closed_str_enum_impls!(ProductType, ParseEnumError);

/// Order time-in-force mode encoded in [`OrderAppendix`](crate::ids::OrderAppendix) bits `9..11`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderType {
  /// Good-til-cancelled / default resting limit order (bits `0`, wire `"default"`).
  #[default]
  #[view(str = "default")]
  #[cfg_attr(feature = "serde", serde(rename = "default"))]
  Default,
  /// Immediate-or-cancel (bits `1`, wire `"ioc"`).
  #[view(str = "ioc")]
  #[cfg_attr(feature = "serde", serde(rename = "ioc"))]
  ImmediateOrCancel,
  /// Fill-or-kill (bits `2`, wire `"fok"`).
  #[view(str = "fok")]
  #[cfg_attr(feature = "serde", serde(rename = "fok"))]
  FillOrKill,
  /// Post-only maker order (bits `3`, wire `"post_only"`).
  #[view(str = "post_only")]
  #[cfg_attr(feature = "serde", serde(rename = "post_only"))]
  PostOnly,
}

impl OrderType {
  /// Returns the 2-bit appendix representation (`0..=3`).
  #[inline]
  pub const fn appendix_bits(self) -> u8 {
    match self {
      Self::Default => 0,
      Self::ImmediateOrCancel => 1,
      Self::FillOrKill => 2,
      Self::PostOnly => 3,
    }
  }

  /// Decodes a 2-bit appendix integer (`0..=3`) into an [`OrderType`].
  #[inline]
  pub const fn from_appendix_bits(bits: u8) -> Option<Self> {
    match bits {
      0 => Some(Self::Default),
      1 => Some(Self::ImmediateOrCancel),
      2 => Some(Self::FillOrKill),
      3 => Some(Self::PostOnly),
      _ => None,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "default" => Ok(Self::Default),
      "ioc" => Ok(Self::ImmediateOrCancel),
      "fok" => Ok(Self::FillOrKill),
      "post_only" => Ok(Self::PostOnly),
      _ => Err(ParseEnumError::new("OrderType")),
    }
  }
}

closed_str_enum_impls!(OrderType, ParseEnumError);

/// Trigger or TWAP mode encoded in [`OrderAppendix`](crate::ids::OrderAppendix) bits `12..14`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TriggerKind {
  /// Standard non-triggered order (bits `0`, wire `"none"`).
  #[default]
  #[view(str = "none")]
  #[cfg_attr(feature = "serde", serde(rename = "none"))]
  None,
  /// Conditional price-triggered order (bits `1`, wire `"price"`).
  #[view(str = "price")]
  #[cfg_attr(feature = "serde", serde(rename = "price"))]
  Price,
  /// Deterministic TWAP order (bits `2`, wire `"twap"`).
  #[view(str = "twap")]
  #[cfg_attr(feature = "serde", serde(rename = "twap"))]
  Twap,
  /// Randomized-amount TWAP order (bits `3`, wire `"randomized_twap"`).
  #[view(str = "randomized_twap")]
  #[cfg_attr(feature = "serde", serde(rename = "randomized_twap"))]
  RandomizedTwap,
}

impl TriggerKind {
  /// Returns the 2-bit appendix representation (`0..=3`).
  #[inline]
  pub const fn appendix_bits(self) -> u8 {
    match self {
      Self::None => 0,
      Self::Price => 1,
      Self::Twap => 2,
      Self::RandomizedTwap => 3,
    }
  }

  /// Decodes a 2-bit appendix integer (`0..=3`) into a [`TriggerKind`].
  #[inline]
  pub const fn from_appendix_bits(bits: u8) -> Option<Self> {
    match bits {
      0 => Some(Self::None),
      1 => Some(Self::Price),
      2 => Some(Self::Twap),
      3 => Some(Self::RandomizedTwap),
      _ => None,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "none" => Ok(Self::None),
      "price" => Ok(Self::Price),
      "twap" => Ok(Self::Twap),
      "randomized_twap" => Ok(Self::RandomizedTwap),
      _ => Err(ParseEnumError::new("TriggerKind")),
    }
  }
}

closed_str_enum_impls!(TriggerKind, ParseEnumError);

/// Top-level status discriminator on Nado Gateway REST and WS responses (`"success"` or
/// `"failure"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ResponseStatus {
  /// Request succeeded (`"success"`).
  #[view(str = "success")]
  #[cfg_attr(feature = "serde", serde(rename = "success"))]
  Success,
  /// Request failed (`"failure"`).
  #[view(str = "failure")]
  #[cfg_attr(feature = "serde", serde(rename = "failure"))]
  Failure,
}

impl ResponseStatus {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "success" => Ok(Self::Success),
      "failure" => Ok(Self::Failure),
      _ => Err(ParseEnumError::new("ResponseStatus")),
    }
  }
}

closed_str_enum_impls!(ResponseStatus, ParseEnumError);

/// Trade direction used on v2 REST feeds (`"buy"` or `"sell"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderSide {
  /// Buy / bid side (`"buy"`).
  #[view(str = "buy")]
  #[cfg_attr(feature = "serde", serde(rename = "buy"))]
  Buy,
  /// Sell / ask side (`"sell"`).
  #[view(str = "sell")]
  #[cfg_attr(feature = "serde", serde(rename = "sell"))]
  Sell,
}

impl OrderSide {
  /// Returns the opposite trade direction (`Buy` <-> `Sell`).
  #[inline]
  pub const fn opposite(self) -> Self {
    match self {
      Self::Buy => Self::Sell,
      Self::Sell => Self::Buy,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "buy" => Ok(Self::Buy),
      "sell" => Ok(Self::Sell),
      _ => Err(ParseEnumError::new("OrderSide")),
    }
  }
}

closed_str_enum_impls!(OrderSide, ParseEnumError);

/// Position / max-order-size direction (`"long"` or `"short"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PositionDirection {
  /// Long / buy direction (`"long"`).
  #[view(str = "long")]
  #[cfg_attr(feature = "serde", serde(rename = "long"))]
  Long,
  /// Short / sell direction (`"short"`).
  #[view(str = "short")]
  #[cfg_attr(feature = "serde", serde(rename = "short"))]
  Short,
}

impl PositionDirection {
  /// Returns the opposite position direction (`Long` <-> `Short`).
  #[inline]
  pub const fn opposite(self) -> Self {
    match self {
      Self::Long => Self::Short,
      Self::Short => Self::Long,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "long" => Ok(Self::Long),
      "short" => Ok(Self::Short),
      _ => Err(ParseEnumError::new("PositionDirection")),
    }
  }
}

closed_str_enum_impls!(PositionDirection, ParseEnumError);

/// Positional index into `SubaccountInfo.healths` (`[initial, maintenance, unweighted]`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum HealthKind {
  /// Initial margin health (index `0`, `"initial"`).
  #[view(str = "initial")]
  #[cfg_attr(feature = "serde", serde(rename = "initial"))]
  Initial,
  /// Maintenance margin health (index `1`, `"maintenance"`).
  #[view(str = "maintenance")]
  #[cfg_attr(feature = "serde", serde(rename = "maintenance"))]
  Maintenance,
  /// Unweighted account equity / health (index `2`, `"unweighted"`).
  #[view(str = "unweighted")]
  #[cfg_attr(feature = "serde", serde(rename = "unweighted"))]
  Unweighted,
}

impl HealthKind {
  /// Returns the fixed slice index inside `SubaccountInfo.healths` (`0`, `1`, or `2`).
  #[inline]
  pub const fn index(self) -> usize {
    match self {
      Self::Initial => 0,
      Self::Maintenance => 1,
      Self::Unweighted => 2,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "initial" => Ok(Self::Initial),
      "maintenance" => Ok(Self::Maintenance),
      "unweighted" => Ok(Self::Unweighted),
      _ => Err(ParseEnumError::new("HealthKind")),
    }
  }
}

closed_str_enum_impls!(HealthKind, ParseEnumError);

/// Method name on Nado Subscriptions WebSocket (`/gateway/v1/subscribe`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsMethod {
  /// Subscribe to a stream (`"subscribe"`).
  #[view(str = "subscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "subscribe"))]
  Subscribe,
  /// Unsubscribe from a stream (`"unsubscribe"`).
  #[view(str = "unsubscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "unsubscribe"))]
  Unsubscribe,
  /// List currently active stream subscriptions (`"list"`).
  #[view(str = "list")]
  #[cfg_attr(feature = "serde", serde(rename = "list"))]
  List,
  /// Authenticate private subaccount streams with EIP-712 `StreamAuthentication` (`"authenticate"`).
  #[view(str = "authenticate")]
  #[cfg_attr(feature = "serde", serde(rename = "authenticate"))]
  Authenticate,
}

impl WsMethod {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "subscribe" => Ok(Self::Subscribe),
      "unsubscribe" => Ok(Self::Unsubscribe),
      "list" => Ok(Self::List),
      "authenticate" => Ok(Self::Authenticate),
      _ => Err(ParseEnumError::new("WsMethod")),
    }
  }
}

closed_str_enum_impls!(WsMethod, ParseEnumError);

/// Candlestick bucket duration in seconds accepted by Nado Archive & WebSocket candle feeds.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum CandlestickGranularity {
  /// 1-minute bar (`60` seconds).
  OneMinute,
  /// 5-minute bar (`300` seconds).
  FiveMinutes,
  /// 15-minute bar (`900` seconds).
  FifteenMinutes,
  /// 1-hour bar (`3600` seconds).
  OneHour,
  /// 2-hour bar (`7200` seconds).
  TwoHours,
  /// 4-hour bar (`14400` seconds).
  FourHours,
  /// 1-day bar (`86400` seconds).
  OneDay,
  /// 1-week bar (`604800` seconds).
  OneWeek,
  /// 4-week / 30-day bar (`2592000` seconds).
  FourWeeks,
}

impl CandlestickGranularity {
  /// Returns the bucket width in seconds.
  #[inline]
  pub const fn as_secs(self) -> u32 {
    match self {
      Self::OneMinute => 60,
      Self::FiveMinutes => 300,
      Self::FifteenMinutes => 900,
      Self::OneHour => 3_600,
      Self::TwoHours => 7_200,
      Self::FourHours => 14_400,
      Self::OneDay => 86_400,
      Self::OneWeek => 604_800,
      Self::FourWeeks => 2_592_000,
    }
  }

  /// Returns the fixed [`Duration`] for this granularity.
  #[inline]
  pub const fn as_duration(self) -> Duration {
    Duration::from_secs(self.as_secs() as u64)
  }

  /// Parses a granularity from its duration in seconds.
  #[inline]
  pub const fn from_secs(secs: u32) -> Option<Self> {
    match secs {
      60 => Some(Self::OneMinute),
      300 => Some(Self::FiveMinutes),
      900 => Some(Self::FifteenMinutes),
      3_600 => Some(Self::OneHour),
      7_200 => Some(Self::TwoHours),
      14_400 => Some(Self::FourHours),
      86_400 => Some(Self::OneDay),
      604_800 => Some(Self::OneWeek),
      2_592_000 => Some(Self::FourWeeks),
      _ => None,
    }
  }
}

impl TryFrom<u32> for CandlestickGranularity {
  type Error = ParseEnumError;

  #[inline]
  fn try_from(secs: u32) -> Result<Self, ParseEnumError> {
    Self::from_secs(secs).ok_or_else(|| ParseEnumError::new("CandlestickGranularity"))
  }
}

impl From<CandlestickGranularity> for u32 {
  #[inline]
  fn from(g: CandlestickGranularity) -> Self {
    g.as_secs()
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

  impl Serialize for CandlestickGranularity {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u32(self.as_secs())
    }
  }

  impl<'de> Deserialize<'de> for CandlestickGranularity {
    #[inline]
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      let secs = u32::deserialize(deserializer)?;
      Self::from_secs(secs)
        .ok_or_else(|| D::Error::custom(format_args!("invalid candlestick granularity `{secs}`")))
    }
  }
};

/// Market trading lifecycle status returned by `query?type=symbols`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TradingStatus {
  /// Fully active for trading (`"live"`).
  Live,
  /// Only position-reducing orders are accepted (`"reduce_only"`).
  ReduceOnly,
  /// Only position-reducing orders are accepted during off-hours or low activity
  /// (`"soft_reduce_only"`).
  SoftReduceOnly,
  /// Only maker post-only orders are accepted (`"post_only"`).
  PostOnly,
  /// Temporarily halted (`"paused"`).
  Paused,
  /// Market accepts no orders (`"not_tradable"`).
  NotTradable,
  /// Permanently delisted (`"delisted"`).
  Delisted,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TradingStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Live => "live",
      Self::ReduceOnly => "reduce_only",
      Self::SoftReduceOnly => "soft_reduce_only",
      Self::PostOnly => "post_only",
      Self::Paused => "paused",
      Self::NotTradable => "not_tradable",
      Self::Delisted => "delisted",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "live" => Some(Self::Live),
      "reduce_only" => Some(Self::ReduceOnly),
      "soft_reduce_only" => Some(Self::SoftReduceOnly),
      "post_only" => Some(Self::PostOnly),
      "paused" => Some(Self::Paused),
      "not_tradable" => Some(Self::NotTradable),
      "delisted" => Some(Self::Delisted),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TradingStatus, "a Nado trading status string");

/// Sequencer engine health status returned by `query?type=status`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum SequencerStatus {
  /// Sequencer is healthy and accepting traffic (`"active"`).
  Active,
  /// Sequencer is starting up (`"starting"`).
  Starting,
  /// Sequencer is shutting down (`"stopping"`).
  Stopping,
  /// Sequencer is in an unhealthy / failed state (`"failed"`).
  Failed,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl SequencerStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Active => "active",
      Self::Starting => "starting",
      Self::Stopping => "stopping",
      Self::Failed => "failed",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "active" => Some(Self::Active),
      "starting" => Some(Self::Starting),
      "stopping" => Some(Self::Stopping),
      "failed" => Some(Self::Failed),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(SequencerStatus, "a Nado sequencer status string");

/// Gateway or Trigger transaction / execute action tag.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TxType {
  /// Single order placement (`"place_order"`).
  PlaceOrder,
  /// Batch order placement (`"place_orders"`).
  PlaceOrders,
  /// Cancel orders by digest (`"cancel_orders"`).
  CancelOrders,
  /// Cancel all orders on specified products (`"cancel_product_orders"`).
  CancelProductOrders,
  /// Atomic cancel and place (`"cancel_and_place"`).
  CancelAndPlace,
  /// Collateral withdrawal v1 (`"withdraw_collateral"`).
  WithdrawCollateral,
  /// Collateral withdrawal v2 with dynamic fee (`"withdraw_collateral_v2"`).
  WithdrawCollateralV2,
  /// Quote transfer v1 (`"transfer_quote"`).
  TransferQuote,
  /// Quote transfer v2 (`"transfer_quote_v2"`).
  TransferQuoteV2,
  /// Liquidate an unhealthy subaccount (`"liquidate_subaccount"`).
  LiquidateSubaccount,
  /// Mint NLP vault shares (`"mint_nlp"`).
  MintNlp,
  /// Burn NLP vault shares (`"burn_nlp"`).
  BurnNlp,
  /// Link a full-execute delegated signer (`"link_signer"`).
  LinkSigner,
  /// Register a trade-only order signer (`"add_order_signer"`).
  AddOrderSigner,
  /// Revoke a trade-only order signer (`"delete_order_signer"`).
  DeleteOrderSigner,
  /// Place a conditional or TWAP trigger order (`"place_trigger_order"`).
  PlaceTriggerOrder,
  /// Cancel specific trigger orders (`"cancel_trigger_orders"`).
  CancelTriggerOrders,
  /// Cancel trigger orders for specific products (`"cancel_product_trigger_orders"`).
  CancelProductTriggerOrders,
  /// Update trigger dependency link (`"update_dependency"`).
  UpdateDependency,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TxType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::PlaceOrder => "place_order",
      Self::PlaceOrders => "place_orders",
      Self::CancelOrders => "cancel_orders",
      Self::CancelProductOrders => "cancel_product_orders",
      Self::CancelAndPlace => "cancel_and_place",
      Self::WithdrawCollateral => "withdraw_collateral",
      Self::WithdrawCollateralV2 => "withdraw_collateral_v2",
      Self::TransferQuote => "transfer_quote",
      Self::TransferQuoteV2 => "transfer_quote_v2",
      Self::LiquidateSubaccount => "liquidate_subaccount",
      Self::MintNlp => "mint_nlp",
      Self::BurnNlp => "burn_nlp",
      Self::LinkSigner => "link_signer",
      Self::AddOrderSigner => "add_order_signer",
      Self::DeleteOrderSigner => "delete_order_signer",
      Self::PlaceTriggerOrder => "place_trigger_order",
      Self::CancelTriggerOrders => "cancel_trigger_orders",
      Self::CancelProductTriggerOrders => "cancel_product_trigger_orders",
      Self::UpdateDependency => "update_dependency",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "place_order" => Some(Self::PlaceOrder),
      "place_orders" => Some(Self::PlaceOrders),
      "cancel_orders" => Some(Self::CancelOrders),
      "cancel_product_orders" => Some(Self::CancelProductOrders),
      "cancel_and_place" => Some(Self::CancelAndPlace),
      "withdraw_collateral" => Some(Self::WithdrawCollateral),
      "withdraw_collateral_v2" => Some(Self::WithdrawCollateralV2),
      "transfer_quote" => Some(Self::TransferQuote),
      "transfer_quote_v2" => Some(Self::TransferQuoteV2),
      "liquidate_subaccount" => Some(Self::LiquidateSubaccount),
      "mint_nlp" => Some(Self::MintNlp),
      "burn_nlp" => Some(Self::BurnNlp),
      "link_signer" => Some(Self::LinkSigner),
      "add_order_signer" => Some(Self::AddOrderSigner),
      "delete_order_signer" => Some(Self::DeleteOrderSigner),
      "place_trigger_order" => Some(Self::PlaceTriggerOrder),
      "cancel_trigger_orders" => Some(Self::CancelTriggerOrders),
      "cancel_product_trigger_orders" => Some(Self::CancelProductTriggerOrders),
      "update_dependency" => Some(Self::UpdateDependency),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TxType, "a Nado transaction type string");

/// Order lifecycle update reason emitted on private `order_update` WebSocket streams.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderUpdateReason {
  /// Order was accepted onto the book (`"placed"`).
  Placed,
  /// Order was partially or completely filled (`"filled"`).
  Filled,
  /// Order was cancelled (`"cancelled"`).
  Cancelled,
  /// Order expired (`"expired"`).
  Expired,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderUpdateReason {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Placed => "placed",
      Self::Filled => "filled",
      Self::Cancelled => "cancelled",
      Self::Expired => "expired",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "placed" => Some(Self::Placed),
      "filled" => Some(Self::Filled),
      "cancelled" => Some(Self::Cancelled),
      "expired" => Some(Self::Expired),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderUpdateReason, "a Nado order update reason string");

/// Trigger order lifecycle status returned by the Trigger service.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TriggerOrderStatus {
  /// Waiting for its price or time criteria to fire (`"waiting_price"`).
  WaitingPrice,
  /// Waiting for a linked parent order dependency (`"waiting_dependency"`).
  WaitingDependency,
  /// Criteria satisfied and forwarded to the sequencer (`"triggered"`).
  Triggered,
  /// Cancelled before execution (`"cancelled"`).
  Cancelled,
  /// Rejected or failed internally (`"internal_error"`).
  InternalError,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TriggerOrderStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::WaitingPrice => "waiting_price",
      Self::WaitingDependency => "waiting_dependency",
      Self::Triggered => "triggered",
      Self::Cancelled => "cancelled",
      Self::InternalError => "internal_error",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "waiting_price" => Some(Self::WaitingPrice),
      "waiting_dependency" => Some(Self::WaitingDependency),
      "triggered" => Some(Self::Triggered),
      "cancelled" => Some(Self::Cancelled),
      "internal_error" => Some(Self::InternalError),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TriggerOrderStatus, "a Nado trigger order status string");

/// Subscription stream discriminator on `/gateway/v1/subscribe`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsStreamType {
  /// Top-of-book best bid / ask stream (`"best_bid_offer"`).
  BestBidOffer,
  /// Incremental L2 book depth deltas (`"book_depth"`).
  BookDepth,
  /// Public executed trades (`"trade"`).
  Trade,
  /// Real-time OHLCV candlesticks (`"latest_candlestick"`).
  LatestCandlestick,
  /// Perpetual funding rate updates (`"funding_rate"`).
  FundingRate,
  /// Public liquidation feed (`"liquidation"`).
  Liquidation,
  /// Private subaccount fill stream (`"fill"`).
  Fill,
  /// Private subaccount order lifecycle stream (`"order_update"`).
  OrderUpdate,
  /// Private subaccount position change stream (`"position_change"`).
  PositionChange,
  /// Default connection stream placeholder returned by `method: "list"` (`"default"`).
  Default,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl WsStreamType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::BestBidOffer => "best_bid_offer",
      Self::BookDepth => "book_depth",
      Self::Trade => "trade",
      Self::LatestCandlestick => "latest_candlestick",
      Self::FundingRate => "funding_rate",
      Self::Liquidation => "liquidation",
      Self::Fill => "fill",
      Self::OrderUpdate => "order_update",
      Self::PositionChange => "position_change",
      Self::Default => "default",
      Self::Other(s) => s.as_str(),
    }
  }

  /// Returns `true` if subscribing to this stream requires prior `authenticate` on the socket.
  #[inline]
  pub const fn requires_auth(&self) -> bool {
    matches!(self, Self::Fill | Self::OrderUpdate | Self::PositionChange)
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "best_bid_offer" => Some(Self::BestBidOffer),
      "book_depth" => Some(Self::BookDepth),
      "trade" => Some(Self::Trade),
      "latest_candlestick" => Some(Self::LatestCandlestick),
      "funding_rate" => Some(Self::FundingRate),
      "liquidation" => Some(Self::Liquidation),
      "fill" => Some(Self::Fill),
      "order_update" => Some(Self::OrderUpdate),
      "position_change" => Some(Self::PositionChange),
      "default" => Some(Self::Default),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(WsStreamType, "a Nado WebSocket stream type string");
