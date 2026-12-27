//! Nado Gateway v1 signed execute actions and EIP-712 transaction payloads (`POST /v1/execute`
//! and Gateway WebSocket `/v1/ws` / `/ws/v2`).
//!
//! Inner EIP-712 transaction structs use Solidity ABI camelCase wire keys (`priceX18`,
//! `productIds`, `productId`, `quoteAmount`, `nlpAmount`, `isEncodedSpread`), while outer execute
//! action wrappers use snake_case keys (`place_order`, `cancel_tx`, `spot_leverage`).

use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  fixed::{I128X18, U128X18},
  gateway::query::OpenOrder,
  ids::{
    EvmAddress, OrderAppendix, OrderDigest, OrderNonce, ProductId, SignatureHex, Subaccount,
    TimestampSec,
  },
};

/// EIP-712 signed `Order` payload (`verifyingContract = product_id.verifying_contract()`).
///
/// `amount` is signed `x18`: positive (`> 0`) for buy/bid orders and negative (`< 0`) for
/// sell/ask orders.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Order {
  /// 32-byte subaccount placing the order.
  sender: Subaccount,
  /// Limit or worst-acceptable execution price in `x18` (`priceX18`).
  #[cfg_attr(feature = "serde", serde(rename = "priceX18"))]
  price_x18: I128X18,
  /// Signed base quantity in `x18` (`> 0` buy, `< 0` sell).
  amount: I128X18,
  /// Order expiration timestamp in Unix seconds.
  expiration: TimestampSec,
  /// 64-bit packed order nonce (`(recv_time_ms << 20) | random_20bit`).
  nonce: OrderNonce,
  /// 128-bit bit-packed order appendix (version, margin mode, TIF, reduce-only, trigger, builder).
  appendix: OrderAppendix,
}

/// Execute payload for `place_order` (weight 1 with spot leverage, 20 without).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PlaceOrderExecute {
  /// Target product ID.
  product_id: ProductId,
  /// Signed EIP-712 [`Order`] struct.
  order: Order,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Optional precomputed order digest.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  digest: Option<OrderDigest>,
  /// Optional client-assigned numeric request ID.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
  /// Whether spot margin borrowing is permitted (`Some(false)` incurs weight 20).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_leverage: Option<bool>,
  /// Whether isolated margin may borrow quote collateral when opening.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  borrow_margin: Option<bool>,
}

/// Batch order placement payload for `place_orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PlaceOrdersExecute {
  /// Orders to submit in sequence.
  #[view(get(const = false))]
  orders: ThinVec<PlaceOrderExecute>,
  /// Optional flag halting batch execution on the first error.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_on_failure: Option<bool>,
}

/// Response data returned on successful `place_order` / `cancel_and_place`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PlaceOrderResponse {
  /// EIP-712 order digest assigned to the accepted order.
  digest: OrderDigest,
}

/// Interpretation of one position in a batch placement response.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum PlaceOrderOutcome {
  /// The response reported a digest and no error.
  Accepted,
  /// The response reported an error and no digest.
  Rejected,
  /// The response was missing, empty, or contained both a digest and an error.
  Unknown,
}

/// One positional result in a batch placement response.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PlaceOrdersItemResponse {
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  digest: Option<OrderDigest>,
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<Utf8Bytes>,
  #[cfg_attr(feature = "serde", serde(skip))]
  missing: bool,
}

impl PlaceOrdersItemResponse {
  /// Returns the reported order digest, including when an error is also present.
  pub const fn digest(&self) -> Option<OrderDigest> {
    self.digest
  }

  /// Returns the reported error, including when a digest is also present.
  pub fn error(&self) -> Option<&str> {
    self.error.as_ref().map(Utf8Bytes::as_str)
  }

  /// Returns true when this position was absent from the response.
  pub const fn is_missing(&self) -> bool {
    self.missing
  }

  /// Classifies the reported fields without discarding contradictory data.
  pub fn outcome(&self) -> PlaceOrderOutcome {
    match (self.digest, self.error.as_ref()) {
      (Some(_), None) => PlaceOrderOutcome::Accepted,
      (None, Some(_)) => PlaceOrderOutcome::Rejected,
      _ => PlaceOrderOutcome::Unknown,
    }
  }
}

/// Response data for `place_orders`, in request order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PlaceOrdersResponse {
  place_orders: ThinVec<PlaceOrdersItemResponse>,
}

impl PlaceOrdersResponse {
  /// Returns every reported or reconciled position, including excess results.
  pub fn place_orders(&self) -> &[PlaceOrdersItemResponse] {
    self.place_orders.as_slice()
  }

  /// Adds unknown positions for requests not covered by the response.
  pub fn reconcile(&mut self, expected: usize) {
    if self.place_orders.len() < expected {
      let mut positions = self.place_orders.as_slice().to_vec();
      positions.resize_with(expected, || PlaceOrdersItemResponse {
        digest: None,
        error: None,
        missing: true,
      });
      self.place_orders = ThinVec::from(positions);
    }
  }
}

/// EIP-712 signed `Cancellation` payload (`verifyingContract = endpoint_addr`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Cancellation {
  /// Subaccount owning the orders to cancel.
  sender: Subaccount,
  /// Product IDs corresponding positionally to `digests`.
  #[view(get(const = false))]
  product_ids: ThinVec<ProductId>,
  /// Order digests to cancel.
  #[view(get(const = false))]
  digests: ThinVec<OrderDigest>,
  /// Nonce preventing replay.
  nonce: OrderNonce,
}

/// Execute payload for `cancel_orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOrdersExecute {
  /// Signed cancellation payload.
  tx: Cancellation,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Require the order's absolute unfilled quantity to match this signed `x18` value.
  ///
  /// This guard applies only to a cancellation with exactly one digest.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  required_unfilled_amount: Option<I128X18>,
  /// Optional client-assigned numeric request ID echoed on Gateway WS responses.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
}

/// Response data returned on `cancel_orders` and `cancel_product_orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOrdersResponse {
  /// Resting orders cancelled by the sequencer.
  #[view(get(const = false))]
  cancelled_orders: ThinVec<OpenOrder>,
}

/// EIP-712 signed `CancellationProducts` payload for bulk product cancellation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancellationProducts {
  /// Subaccount owning the orders.
  sender: Subaccount,
  /// Product IDs to cancel (empty cancels all products, weight 50).
  #[view(get(const = false))]
  product_ids: ThinVec<ProductId>,
  /// Nonce preventing replay.
  nonce: OrderNonce,
}

/// Execute payload for `cancel_product_orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelProductOrdersExecute {
  /// Signed bulk product cancellation payload.
  tx: CancellationProducts,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Optional precomputed transaction digest.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  digest: Option<OrderDigest>,
  /// Optional client-assigned numeric request ID echoed on Gateway WS responses.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
}

/// Atomic cancel-and-replace execute payload (`cancel_and_place`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelAndPlaceExecute {
  /// Signed cancellation payload executed first.
  cancel_tx: Cancellation,
  /// EIP-712 signature authorizing `cancel_tx`.
  cancel_signature: SignatureHex,
  /// Replacement order placed atomically in the same sequencer step.
  place_order: PlaceOrderExecute,
  /// Require the cancelled order's absolute unfilled quantity to match this signed `x18` value.
  ///
  /// This guard applies only to a cancellation with exactly one digest.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  required_unfilled_amount: Option<I128X18>,
  /// Abort placement if a cancellation failed or a cancelled order was partially filled.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  place_requires_unfilled: Option<bool>,
}

/// A withdrawal amount in the underlying ERC-20 token's smallest units.
///
/// The token's decimals depend on the product. For example, one USDT0 (product 0) is
/// `1_000_000` raw units, while one wETH (product 3) is `1_000_000_000_000_000_000`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct TokenAmount(u128);

impl TokenAmount {
  /// Creates an amount from raw ERC-20 base units.
  #[inline]
  pub const fn from_raw(raw: u128) -> Self {
    Self(raw)
  }

  /// Returns the number of raw ERC-20 base units.
  #[inline]
  pub const fn raw(self) -> u128 {
    self.0
  }

  /// Returns whether the amount is zero.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

#[cfg(feature = "serde")]
impl Serialize for TokenAmount {
  fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    crate::utils::serde::serialize_u128_str(self.0, serializer)
  }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for TokenAmount {
  fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    crate::utils::serde::deserialize_u128_str(deserializer).map(Self)
  }
}

/// EIP-712 signed `WithdrawCollateral` (v1) payload.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawCollateral {
  /// Subaccount withdrawing collateral.
  sender: Subaccount,
  /// Spot product ID to withdraw (`0` for `USDT0`).
  product_id: ProductId,
  /// Withdrawal quantity in the product's raw ERC-20 token units.
  amount: TokenAmount,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
}

/// Execute payload for `withdraw_collateral`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawCollateralExecute {
  /// Signed withdrawal transaction.
  tx: WithdrawCollateral,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Whether borrowing collateral to fund the withdrawal is permitted.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_leverage: Option<bool>,
  /// Optional sequencer risk pre-check toggle.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  sequencer_risk_check: Option<bool>,
}

/// EIP-712 signed `WithdrawCollateralV2` payload, including the destination address.
///
/// The fee ceiling belongs on [`WithdrawCollateralV2Execute`]. A nonzero destination
/// requires the subaccount owner's signature.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", deny_unknown_fields)
)]
pub struct WithdrawCollateralV2 {
  /// Subaccount withdrawing collateral.
  sender: Subaccount,
  /// Spot product ID to withdraw.
  product_id: ProductId,
  /// Withdrawal quantity in the product's raw ERC-20 token units.
  amount: TokenAmount,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
  /// Address receiving the tokens. [`EvmAddress::ZERO`] sends them to the subaccount owner.
  send_to: EvmAddress,
  /// Reserved `uint128` field. Nado requires a signed value of zero.
  #[view(new(init(value = 0)), skip(with))]
  #[cfg_attr(feature = "serde", serde(with = "withdrawal_appendix"))]
  appendix: u128,
}

#[cfg(feature = "serde")]
mod withdrawal_appendix {
  use serde::{Deserializer, Serializer, de::Error};

  pub(super) fn serialize<S: Serializer>(value: &u128, serializer: S) -> Result<S::Ok, S::Error> {
    crate::utils::serde::serialize_u128_str(*value, serializer)
  }

  pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u128, D::Error> {
    match crate::utils::serde::deserialize_u128_str(deserializer)? {
      0 => Ok(0),
      _ => Err(D::Error::custom(
        "withdraw_collateral_v2 appendix must be zero",
      )),
    }
  }
}

/// Execute payload for `withdraw_collateral_v2`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct WithdrawCollateralV2Execute {
  /// Signed v2 withdrawal transaction.
  tx: WithdrawCollateralV2,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Whether borrowing collateral is permitted.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_leverage: Option<bool>,
  /// Unsigned fee ceiling in the product's `x18` units. Zero permits only a free withdrawal.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      deserialize_with = "withdrawal_fee"
    )
  )]
  max_fee_x18: Option<U128X18>,
}

#[cfg(feature = "serde")]
fn withdrawal_fee<'de, D: serde::Deserializer<'de>>(
  deserializer: D,
) -> Result<Option<U128X18>, D::Error> {
  U128X18::deserialize(deserializer).map(Some)
}

/// EIP-712 signed `TransferQuote` payload shared by both quote transfer versions.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", deny_unknown_fields)
)]
pub struct TransferQuote {
  /// Sending subaccount.
  sender: Subaccount,
  /// Receiving subaccount.
  recipient: Subaccount,
  /// Unsigned `x18` quote amount to transfer.
  amount: U128X18,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
}

/// Execute payload for `transfer_quote`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferQuoteExecute {
  /// Signed quote transfer transaction.
  tx: TransferQuote,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
}

/// The V2 execute signs the same [`TransferQuote`] transaction as V1.
pub type TransferQuoteV2 = TransferQuote;

/// Execute payload for `transfer_quote_v2`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct TransferQuoteV2Execute {
  /// Signed quote transfer transaction.
  tx: TransferQuote,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Required unsigned fee ceiling in USDT0 `x18`. Zero permits only a free transfer.
  max_fee_x18: U128X18,
}

/// EIP-712 signed `LiquidateSubaccount` payload.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LiquidateSubaccount {
  /// Liquidator subaccount.
  sender: Subaccount,
  /// Unhealthy subaccount being liquidated.
  liquidatee: Subaccount,
  /// Product ID (or encoded spread product pair) to liquidate.
  product_id: ProductId,
  /// `true` when `product_id` encodes a correlated spot/perp spread liquidation.
  is_encoded_spread: bool,
  /// Signed liquidation quantity in `x18`.
  amount: I128X18,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
}

/// Execute payload for `liquidate_subaccount`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LiquidateSubaccountExecute {
  /// Signed liquidation transaction.
  tx: LiquidateSubaccount,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
}

/// EIP-712 signed `MintNlp` payload for depositing quote collateral into the NLP vault.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MintNlp {
  /// Subaccount minting NLP shares.
  sender: Subaccount,
  /// Unsigned `x18` quote (`USDT0`) amount to deposit.
  quote_amount: U128X18,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
}

/// Execute payload for `mint_nlp`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MintNlpExecute {
  /// Signed NLP mint transaction.
  tx: MintNlp,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Whether spot margin borrowing may fund the NLP mint.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_leverage: Option<bool>,
}

/// EIP-712 signed `BurnNlp` payload for redeeming NLP vault shares back to quote collateral.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BurnNlp {
  /// Subaccount burning NLP shares.
  sender: Subaccount,
  /// Unsigned `x18` NLP share amount to redeem.
  nlp_amount: U128X18,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
}

/// Execute payload for `burn_nlp`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BurnNlpExecute {
  /// Signed NLP burn transaction.
  tx: BurnNlp,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
}

/// EIP-712 signed `LinkSigner` payload authorizing or revoking a full-execute delegated signer.
///
/// Passing the zero subaccount revokes the currently linked signer.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LinkSigner {
  /// Subaccount granting delegation.
  sender: Subaccount,
  /// 32-byte encoded delegated signer (`20B signer address || 12 zero bytes`).
  signer: Subaccount,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
}

/// Execute payload for `link_signer`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LinkSignerExecute {
  /// Signed link-signer transaction.
  tx: LinkSigner,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
}

const fn order_signer_bytes32(address: EvmAddress) -> Subaccount {
  Subaccount::from_owner_and_name_bytes(address, [0; 12])
}

/// EIP-712 signed `AddOrderSigner` payload authorizing a trade-only order signer.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AddOrderSigner {
  /// Subaccount authorizing the order signer.
  sender: Subaccount,
  /// Signed `bytes32` field with the trade-only signer address in the first 20 bytes.
  #[view(new(type = EvmAddress, fn = order_signer_bytes32))]
  signer: Subaccount,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
}

/// Execute payload for `add_order_signer`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AddOrderSignerExecute {
  /// Signed add-order-signer transaction.
  tx: AddOrderSigner,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
}

/// EIP-712 signed `DeleteOrderSigner` payload revoking a trade-only order signer.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DeleteOrderSigner {
  /// Subaccount revoking the order signer.
  sender: Subaccount,
  /// Signed `bytes32` field with the trade-only signer address in the first 20 bytes.
  #[view(new(type = EvmAddress, fn = order_signer_bytes32))]
  signer: Subaccount,
  /// Sequential transaction nonce (`tx_nonce`, stringified `u64`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_as_str"))]
  nonce: u64,
}

/// Execute payload for `delete_order_signer`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DeleteOrderSignerExecute {
  /// Signed delete-order-signer transaction.
  tx: DeleteOrderSigner,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
}

/// Order signer management execute action (`add_order_signer` or `delete_order_signer`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum OrderSignerExecute {
  /// Add a trade-only delegated order signer (`"add_order_signer"`).
  AddOrderSigner(AddOrderSignerExecute),
  /// Revoke a trade-only delegated order signer (`"delete_order_signer"`).
  DeleteOrderSigner(DeleteOrderSignerExecute),
}

/// Externally tagged Nado Gateway execute request envelope (`POST /v1/execute` & WS `/v1/ws`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum GatewayExecute {
  /// Submit a single order (`{"place_order": ...}`).
  PlaceOrder(Box<PlaceOrderExecute>),
  /// Submit a batch of orders (`{"place_orders": ...}`).
  PlaceOrders(PlaceOrdersExecute),
  /// Cancel orders by digest (`{"cancel_orders": ...}`).
  CancelOrders(CancelOrdersExecute),
  /// Cancel all orders on specified products (`{"cancel_product_orders": ...}`).
  CancelProductOrders(CancelProductOrdersExecute),
  /// Atomically cancel orders and place a replacement (`{"cancel_and_place": ...}`).
  CancelAndPlace(Box<CancelAndPlaceExecute>),
  /// Withdraw collateral v1 (`{"withdraw_collateral": ...}`).
  WithdrawCollateral(WithdrawCollateralExecute),
  /// Withdraw collateral v2 with dynamic fee (`{"withdraw_collateral_v2": ...}`).
  WithdrawCollateralV2(WithdrawCollateralV2Execute),
  /// Transfer quote v1 (`{"transfer_quote": ...}`).
  TransferQuote(TransferQuoteExecute),
  /// Transfer quote v2 (`{"transfer_quote_v2": ...}`).
  TransferQuoteV2(TransferQuoteV2Execute),
  /// Liquidate an unhealthy subaccount (`{"liquidate_subaccount": ...}`).
  LiquidateSubaccount(Box<LiquidateSubaccountExecute>),
  /// Mint NLP vault shares (`{"mint_nlp": ...}`).
  MintNlp(MintNlpExecute),
  /// Burn NLP vault shares (`{"burn_nlp": ...}`).
  BurnNlp(BurnNlpExecute),
  /// Link or revoke a delegated signer (`{"link_signer": ...}`).
  LinkSigner(LinkSignerExecute),
  /// Register a trade-only order signer (`{"add_order_signer": ...}`).
  AddOrderSigner(AddOrderSignerExecute),
  /// Revoke a trade-only order signer (`{"delete_order_signer": ...}`).
  DeleteOrderSigner(DeleteOrderSignerExecute),
}
