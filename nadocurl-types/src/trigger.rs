//! Nado Trigger Service v1 models for conditional TP/SL, TWAP, and dependent orders
//! (`POST /trigger/v1/execute` and `POST /trigger/v1/query`).

use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  enums::TriggerOrderStatus,
  fixed::I128X18,
  gateway::execute::{
    CancelOrdersExecute, CancelProductOrdersExecute, Cancellation, CancellationProducts, Order,
  },
  ids::{OrderDigest, OrderNonce, ProductId, SignatureHex, Subaccount, TimestampMs, TimestampSec},
};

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

/// Conditional trigger activation rule (externally tagged JSON object).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum TriggerCriteria {
  /// Activate when oracle/reference price rises to or above threshold (`{"price_above": "..."}`).
  PriceAbove(I128X18),
  /// Activate when oracle/reference price falls to or below threshold (`{"price_below": "..."}`).
  PriceBelow(I128X18),
  /// Activate when last traded price rises to or above threshold (`{"last_price_above": "..."}`).
  LastPriceAbove(I128X18),
  /// Activate when last traded price falls to or below threshold (`{"last_price_below": "..."}`).
  LastPriceBelow(I128X18),
  /// Activate when book midpoint price rises to or above threshold (`{"mid_price_above": "..."}`).
  MidPriceAbove(I128X18),
  /// Activate when book midpoint price falls to or below threshold (`{"mid_price_below": "..."}`).
  MidPriceBelow(I128X18),
  /// Activate on a periodic TWAP schedule (`{"time_trigger": {...}}`).
  TimeTrigger(TimeTriggerCriteria),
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

/// Execute payload for `place_order` on `POST /trigger/v1/execute` (max 25 pending trigger orders
/// per product per subaccount; TWAP requires `OrderType::ImmediateOrCancel` and cross margin).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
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
  /// Optional parent-order dependency link.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  dependency: Option<TriggerDependency>,
}

/// Execute payload for cancelling specific trigger orders by digest (`cancel_trigger_orders`).
pub type CancelTriggerOrdersExecute = CancelOrdersExecute;

/// Execute payload for cancelling trigger orders on specified products
/// (`cancel_product_trigger_orders`).
pub type CancelProductTriggerOrdersExecute = CancelProductOrdersExecute;

/// EIP-712 signed `DependencyUpdate` transaction (`update_dependency`, ~10 s grace window).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DependencyUpdate {
  /// Subaccount owning the trigger order.
  sender: Subaccount,
  /// Digest of the trigger order being updated.
  digest: OrderDigest,
  /// New parent dependency (`None` detaches the dependency).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  dependency: Option<TriggerDependency>,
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
  /// Update or detach a trigger order's parent dependency (`{"update_dependency": ...}`).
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
    serde(default, skip_serializing_if = "Option::is_none")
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
  /// Signed EIP-712 [`Order`].
  order: Order,
  /// Trigger activation criteria.
  trigger: TriggerCriteria,
  /// 32-byte EIP-712 order digest.
  digest: OrderDigest,
  /// Stored EIP-712 signature hex.
  signature: SignatureHex,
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
  status: TriggerOrderStatus,
  /// Last status update timestamp in Unix seconds.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::ts_sec_as_int"))]
  updated_at: TimestampSec,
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
