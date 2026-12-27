//! Nado Trigger Service v1 models for conditional TP/SL, TWAP, and dependent orders
//! (`POST /trigger/v1/execute` and `POST /trigger/v1/query`).

use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  archive::RecordedOrder,
  enums::TriggerOrderStatus,
  fixed::I128X18,
  gateway::execute::{
    CancelOrdersExecute, CancelProductOrdersExecute, Cancellation, CancellationProducts, Order,
  },
  gateway::query::OpenOrder,
  ids::{OrderDigest, OrderNonce, ProductId, SignatureHex, Subaccount, TimestampMs, TimestampSec},
};

#[cfg(feature = "serde")]
mod optional_seconds {
  use super::TimestampSec;
  use serde::{Deserialize, Deserializer, Serializer};

  #[derive(Deserialize)]
  struct Wire(#[serde(with = "crate::utils::serde::ts_sec_as_int")] TimestampSec);

  pub(super) fn serialize<S: Serializer>(
    value: &Option<TimestampSec>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(value) => serializer.serialize_u64(value.as_secs()),
      None => serializer.serialize_none(),
    }
  }

  pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<TimestampSec>, D::Error> {
    Option::<Wire>::deserialize(deserializer).map(|value| value.map(|wire| wire.0))
  }
}

#[cfg(feature = "serde")]
mod optional_millis {
  use super::TimestampMs;
  use serde::{Deserialize, Deserializer, Serializer};

  #[derive(Deserialize)]
  struct Wire(#[serde(with = "crate::utils::serde::ts_ms_as_int")] TimestampMs);

  pub(super) fn serialize<S: Serializer>(
    value: &Option<TimestampMs>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(value) => serializer.serialize_u64(value.as_millis()),
      None => serializer.serialize_none(),
    }
  }

  pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<TimestampMs>, D::Error> {
    Option::<Wire>::deserialize(deserializer).map(|value| value.map(|wire| wire.0))
  }
}

/// Time-based TWAP trigger schedule inside [`TriggerCriteria::TimeTrigger`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TimeTriggerCriteria {
  /// Execution interval between TWAP slices in seconds.
  interval: u64,
  /// Optional explicit per-slice signed quantities (`x18`) for custom-amount TWAP.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  amounts: Option<ThinVec<I128X18>>,
}

/// Price source, direction, and signed `x18` threshold for a price trigger.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum PriceRequirement {
  /// Activate when the oracle price rises to or above the threshold.
  OraclePriceAbove(I128X18),
  /// Activate when the oracle price falls to or below the threshold.
  OraclePriceBelow(I128X18),
  /// Activate when last traded price rises to or above threshold (`{"last_price_above": "..."}`).
  LastPriceAbove(I128X18),
  /// Activate when last traded price falls to or below threshold (`{"last_price_below": "..."}`).
  LastPriceBelow(I128X18),
  /// Activate when book midpoint price rises to or above threshold (`{"mid_price_above": "..."}`).
  MidPriceAbove(I128X18),
  /// Activate when book midpoint price falls to or below threshold (`{"mid_price_below": "..."}`).
  MidPriceBelow(I128X18),
}

/// Optional parent-order dependency link attached to conditional trigger orders.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TriggerDependency {
  /// Digest of the prerequisite parent order.
  digest: OrderDigest,
  /// When `true`, activates on the parent order's first partial fill rather than full fill.
  on_partial_fill: bool,
}

/// Price requirement and optional parent-order dependency.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PriceTriggerCriteria {
  /// Price source, direction, and activation threshold.
  price_requirement: PriceRequirement,
  /// Parent order that must fill before the price condition can activate.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  dependency: Option<TriggerDependency>,
}

/// Conditional trigger activation rule (externally tagged JSON object).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum TriggerCriteria {
  /// Activate when a price requirement and optional dependency are met.
  PriceTrigger(PriceTriggerCriteria),
  /// Activate on a periodic TWAP schedule.
  TimeTrigger(TimeTriggerCriteria),
}

/// Historical flat price condition returned by the trigger-order list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum HistoricalPriceRequirement {
  /// Oracle price at or above the given `x18` threshold.
  PriceAbove(I128X18),
  /// Oracle price at or below the given `x18` threshold.
  PriceBelow(I128X18),
  /// Last traded price at or above the given `x18` threshold.
  LastPriceAbove(I128X18),
  /// Last traded price at or below the given `x18` threshold.
  LastPriceBelow(I128X18),
  /// Midpoint price at or above the given `x18` threshold.
  MidPriceAbove(I128X18),
  /// Midpoint price at or below the given `x18` threshold.
  MidPriceBelow(I128X18),
}

/// Trigger criteria as returned by history, retaining the reported wire shape.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
#[non_exhaustive]
pub enum TriggerHistoryCriteria {
  /// Current nested price or time-trigger criteria.
  Nested(TriggerCriteria),
  /// Historical flat price criteria.
  Flat(HistoricalPriceRequirement),
}

impl TriggerHistoryCriteria {
  /// Returns whether the recorded criteria are price-based.
  pub const fn is_price_trigger(&self) -> bool {
    matches!(
      self,
      Self::Flat(_) | Self::Nested(TriggerCriteria::PriceTrigger(_))
    )
  }
}

/// Status returned for a stored trigger order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum TriggerHistoryStatus {
  /// A textual status, including names not yet known to this crate.
  Named(Utf8Bytes),
  /// An OTC fill awaiting resolution, with the venue's opaque deal ID.
  OtcPendingResolution {
    /// Venue-supplied deal identifier.
    deal_id: Utf8Bytes,
  },
}

impl TriggerHistoryStatus {
  /// Returns the text of a string-valued status, if present.
  pub fn name(&self) -> Option<&str> {
    match self {
      Self::Named(name) => Some(name.as_str()),
      Self::OtcPendingResolution { .. } => None,
    }
  }

  /// Returns the opaque deal ID when an OTC fill is awaiting resolution.
  pub fn otc_deal_id(&self) -> Option<&str> {
    match self {
      Self::Named(_) => None,
      Self::OtcPendingResolution { deal_id } => Some(deal_id.as_str()),
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use serde::{
    Deserializer, Serializer,
    de::{Error, MapAccess, Visitor},
    ser::SerializeMap,
  };

  #[derive(Serialize, Deserialize)]
  #[serde(deny_unknown_fields)]
  struct OtcPending {
    deal_id: Utf8Bytes,
  }

  impl Serialize for TriggerHistoryStatus {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Named(name) => serializer.serialize_str(name.as_str()),
        Self::OtcPendingResolution { deal_id } => {
          let mut map = serializer.serialize_map(Some(1))?;
          map.serialize_entry(
            "otc_pending_resolution",
            &OtcPending {
              deal_id: deal_id.clone(),
            },
          )?;
          map.end()
        }
      }
    }
  }

  impl<'de> Deserialize<'de> for TriggerHistoryStatus {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct StatusVisitor;
      impl<'de> Visitor<'de> for StatusVisitor {
        type Value = TriggerHistoryStatus;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a trigger status string or an otc_pending_resolution object")
        }

        fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
          Ok(TriggerHistoryStatus::Named(Utf8Bytes::copy_from_str(value)))
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let Some(key) = map.next_key::<Utf8Bytes>()? else {
            return Err(A::Error::custom("empty trigger status object"));
          };
          if key.as_str() != "otc_pending_resolution" {
            return Err(A::Error::custom("unknown structured trigger status"));
          }
          let pending: OtcPending = map.next_value()?;
          if map.next_key::<Utf8Bytes>()?.is_some() {
            return Err(A::Error::custom("trigger status object has multiple keys"));
          }
          Ok(TriggerHistoryStatus::OtcPendingResolution {
            deal_id: pending.deal_id,
          })
        }
      }
      deserializer.deserialize_any(StatusVisitor)
    }
  }
};

/// Venue routing policy for a price-triggered order.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum TriggerRoutingMode {
  /// Execute on the central limit order book.
  ClobOnly,
  /// Execute through OTC liquidity only.
  OtcOnly,
  /// Route between OTC liquidity and the order book.
  SmartRouter,
}

/// Execute payload for `place_order` on `POST /trigger/v1/execute` (max 25 pending trigger orders
/// per product per subaccount; TWAP requires `OrderType::ImmediateOrCancel` and cross margin).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct PlaceTriggerOrderExecute {
  /// Target product ID.
  product_id: ProductId,
  /// Signed EIP-712 [`Order`] (with `appendix.trigger_kind()` set to `Price`, `Twap`, or
  /// `RandomizedTwap`).
  order: Order,
  /// Price or time trigger activation rule.
  trigger: TriggerCriteria,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Optional precomputed order digest.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  digest: Option<OrderDigest>,
  /// Optional spot leverage toggle.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_leverage: Option<bool>,
  /// Optional isolated borrow margin toggle.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  borrow_margin: Option<bool>,
  /// Optional client-assigned numeric ID.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
  /// Optional execution routing policy.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  routing_mode: Option<TriggerRoutingMode>,
}

/// Acknowledgement of a registered trigger order.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct PlaceTriggerOrderResponse {
  digest: OrderDigest,
  id: Option<u64>,
}

impl PlaceTriggerOrderResponse {
  /// Creates a trigger placement acknowledgement.
  pub const fn new(digest: OrderDigest, id: Option<u64>) -> Self {
    Self { digest, id }
  }

  /// Returns the registered order's digest.
  pub const fn digest(self) -> OrderDigest {
    self.digest
  }

  /// Returns the client ID echoed by the venue, if present.
  pub const fn id(self) -> Option<u64> {
    self.id
  }
}

/// Optional cancellation details returned by the trigger service.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TriggerCancelResponse {
  /// Orders cancelled by the sequencer, if included in the acknowledgement.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cancelled_orders: Option<ThinVec<OpenOrder>>,
}

/// Execute payload for cancelling specific trigger orders by digest (`cancel_trigger_orders`).
pub type CancelTriggerOrdersExecute = CancelOrdersExecute;

/// Execute payload for cancelling trigger orders on specified products
/// (`cancel_product_trigger_orders`).
pub type CancelProductTriggerOrdersExecute = CancelProductOrdersExecute;

/// EIP-712 signed `DependencyUpdate` transaction (`update_dependency`, ~10 s grace window).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DependencyUpdate {
  /// Subaccount owning the trigger order.
  sender: Subaccount,
  /// Digest of the existing parent order.
  old_digest: OrderDigest,
  /// Digest of the replacement parent order.
  new_digest: OrderDigest,
  /// Order nonce preventing replay.
  nonce: OrderNonce,
}

/// Execute payload for `update_dependency`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateDependencyExecute {
  /// Signed dependency update transaction.
  tx: DependencyUpdate,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
}

/// Externally tagged Trigger Service execute envelope (`POST /trigger/v1/execute`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum TriggerExecute {
  /// Place a conditional or TWAP trigger order (`{"place_order": ...}`).
  PlaceOrder(Box<PlaceTriggerOrderExecute>),
  /// Cancel trigger orders by digest (`{"cancel_orders": ...}`).
  CancelOrders(CancelTriggerOrdersExecute),
  /// Cancel trigger orders for specific products (`{"cancel_product_orders": ...}`).
  CancelProductOrders(CancelProductTriggerOrdersExecute),
  /// Update a trigger order's parent dependency (`{"update_dependency": ...}`).
  UpdateDependency(UpdateDependencyExecute),
}

/// Helper constructor aliases re-exporting cancellation tx types for Trigger Service callers.
pub type TriggerCancellation = Cancellation;

/// Helper constructor aliases re-exporting product cancellation tx types for Trigger Service.
pub type TriggerCancellationProducts = CancellationProducts;

/// EIP-712 signed `ListTriggerOrders` authentication payload.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ListTriggerOrdersTx {
  /// Subaccount whose trigger orders are queried.
  sender: Subaccount,
  /// Validity window timestamp in Unix milliseconds (`recvTime`).
  recv_time: TimestampMs,
}

/// Authenticated query request for `list_trigger_orders` (`POST /trigger/v1/query`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ListTriggerOrdersQuery {
  /// Signed EIP-712 `ListTriggerOrders` payload.
  tx: ListTriggerOrdersTx,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Optional product ID filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_ids: Option<ThinVec<ProductId>>,
  /// Optional trigger kind filter strings.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_types: Option<ThinVec<Utf8Bytes>>,
  /// Optional trigger status filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status_types: Option<ThinVec<TriggerOrderStatus>>,
  /// Optional upper update-time cursor (Unix seconds).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "optional_seconds"
    )
  )]
  max_update_time: Option<TimestampSec>,
  /// Optional digest cursor for pagination.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_digest: Option<OrderDigest>,
  /// Optional explicit digest filter list.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  digests: Option<ThinVec<OrderDigest>>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Optional reduce-only filter.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reduce_only: Option<bool>,
}

/// Stored trigger order record inside [`TriggerOrderInfo`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TriggerOrder {
  /// Target product identifier.
  product_id: ProductId,
  /// Underlying order as reported by the Trigger service.
  order: RecordedOrder,
  /// Trigger activation criteria in the reported historical shape.
  trigger: TriggerHistoryCriteria,
  /// 32-byte EIP-712 order digest.
  digest: OrderDigest,
  /// Stored EIP-712 signature hex.
  signature: SignatureHex,
  /// Whether spot leverage was enabled, when reported.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_leverage: Option<bool>,
  /// Optional parent-order dependency.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  dependency: Option<TriggerDependency>,
}

/// Trigger order paired with its lifecycle status and update timestamp.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TriggerOrderInfo {
  /// Trigger order specification.
  order: TriggerOrder,
  /// Current trigger lifecycle status.
  status: TriggerHistoryStatus,
  /// Placement timestamp in Unix milliseconds, when reported.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "optional_millis"
    )
  )]
  placed_at: Option<TimestampMs>,
  /// Last status update timestamp in Unix milliseconds, when reported.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "optional_millis"
    )
  )]
  updated_at: Option<TimestampMs>,
}

/// Response payload for `list_trigger_orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ListTriggerOrdersResponse {
  /// Matching trigger orders.
  #[view(get(const = false))]
  orders: ThinVec<TriggerOrderInfo>,
}

/// Query request for `list_twap_executions`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ListTwapExecutionsQuery {
  /// Digest of the parent TWAP trigger order.
  digest: OrderDigest,
}

/// Individual slice execution record inside [`ListTwapExecutionsResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TwapExecution {
  /// Sequential slice execution index.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_num_or_str"))]
  execution_id: u64,
  /// Digest of the parent TWAP order.
  digest: OrderDigest,
  /// Slice execution timestamp in Unix seconds.
  executed_time: TimestampSec,
  /// Outcome status of this slice.
  status: TriggerOrderStatus,
  /// Optional filled base quantity (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  filled_amount: Option<I128X18>,
  /// Optional failure message if this slice failed.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<Utf8Bytes>,
}

/// Response payload for `list_twap_executions`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ListTwapExecutionsResponse {
  /// Individual TWAP slice executions.
  #[view(get(const = false))]
  executions: ThinVec<TwapExecution>,
}
