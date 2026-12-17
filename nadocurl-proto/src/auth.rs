//! Zero-crypto Nado EIP-712 signing domain, per-product vs. endpoint `verifyingContract`
//! derivation, signer roles, and signable payload seams.
//!
//! No cryptographic primitives or key material live in `nadocurl-proto` Layer 1A. Callers supply
//! an implementation of [`NadoSigner`] to sign validated [`NadoSignRequest`] payloads.

use std::boxed::Box;

use nadocurl_types::{
  ChainId, EvmAddress, InvalidSignatureHexError, ProductId, SignatureHex, Utf8Bytes,
  gateway::execute::{
    AddOrderSigner, AddOrderSignerExecute, BurnNlp, BurnNlpExecute, CancelOrdersExecute,
    CancelProductOrdersExecute, Cancellation, CancellationProducts, DeleteOrderSigner,
    DeleteOrderSignerExecute, LinkSigner, LinkSignerExecute, LiquidateSubaccount,
    LiquidateSubaccountExecute, MintNlp, MintNlpExecute, Order, PlaceOrderExecute, TransferQuote,
    TransferQuoteExecute, TransferQuoteV2, TransferQuoteV2Execute, WithdrawCollateral,
    WithdrawCollateralExecute, WithdrawCollateralV2, WithdrawCollateralV2Execute,
  },
  trigger::{
    DependencyUpdate, ListTriggerOrdersQuery, ListTriggerOrdersTx, UpdateDependencyExecute,
  },
  ws::{StreamAuthenticationTx, WsAuthRequest},
};
use vitrina::View;

use crate::{
  error::SigningError,
  network::{EIP712_DOMAIN_NAME, EIP712_DOMAIN_VERSION, Environment},
};

/// Delegated signing identity class supported by Nado's sequencer.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum SignerRole {
  /// Primary EOA / smart-wallet owner of the subaccount (full authority).
  #[view(str = "main_wallet")]
  MainWallet,
  /// Full-execute delegated signer registered via `link_signer`.
  #[view(str = "linked_signer")]
  LinkedSigner,
  /// Trade-only delegated signer registered via `add_order_signer` (orders & cancellations only).
  #[view(str = "order_signer")]
  OrderSigner,
}

impl SignerRole {
  /// Returns `true` if this signing role may sign orders, cancellations, and stream auth.
  #[inline]
  pub const fn can_trade(self) -> bool {
    true
  }

  /// Returns `true` if this signing role may sign collateral withdrawals, quote transfers, and
  /// NLP vault mint/burn executes.
  #[inline]
  pub const fn can_manage_collateral(self) -> bool {
    matches!(self, Self::MainWallet | Self::LinkedSigner)
  }

  /// Returns `true` if this signing role may link/unlink signers or add/delete order signers.
  #[inline]
  pub const fn can_manage_signers(self) -> bool {
    matches!(self, Self::MainWallet)
  }
}

impl core::fmt::Display for SignerRole {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Canonical EIP-712 primary type name for Nado signed actions.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum Eip712PrimaryType {
  /// `Order` (uses per-product `verifyingContract = product_id.verifying_contract()`).
  #[view(str = "Order")]
  Order,
  /// `Cancellation` (uses `endpoint_addr`).
  #[view(str = "Cancellation")]
  Cancellation,
  /// `CancellationProducts` (uses `endpoint_addr`).
  #[view(str = "CancellationProducts")]
  CancellationProducts,
  /// `WithdrawCollateral` (uses `endpoint_addr`).
  #[view(str = "WithdrawCollateral")]
  WithdrawCollateral,
  /// `WithdrawCollateralV2` (uses `endpoint_addr`).
  #[view(str = "WithdrawCollateralV2")]
  WithdrawCollateralV2,
  /// `TransferQuote` (uses `endpoint_addr`).
  #[view(str = "TransferQuote")]
  TransferQuote,
  /// `TransferQuoteV2` (uses `endpoint_addr`).
  #[view(str = "TransferQuoteV2")]
  TransferQuoteV2,
  /// `LiquidateSubaccount` (uses `endpoint_addr`).
  #[view(str = "LiquidateSubaccount")]
  LiquidateSubaccount,
  /// `MintNlp` (uses `endpoint_addr`).
  #[view(str = "MintNlp")]
  MintNlp,
  /// `BurnNlp` (uses `endpoint_addr`).
  #[view(str = "BurnNlp")]
  BurnNlp,
  /// `LinkSigner` (uses `endpoint_addr`).
  #[view(str = "LinkSigner")]
  LinkSigner,
  /// `AddOrderSigner` (uses `endpoint_addr`).
  #[view(str = "AddOrderSigner")]
  AddOrderSigner,
  /// `DeleteOrderSigner` (uses `endpoint_addr`).
  #[view(str = "DeleteOrderSigner")]
  DeleteOrderSigner,
  /// `ListTriggerOrders` (uses `endpoint_addr`).
  #[view(str = "ListTriggerOrders")]
  ListTriggerOrders,
  /// `DependencyUpdate` (uses `endpoint_addr`).
  #[view(str = "DependencyUpdate")]
  DependencyUpdate,
  /// `StreamAuthentication` (uses `endpoint_addr`).
  #[view(str = "StreamAuthentication")]
  StreamAuthentication,
  /// `NadoAuthentication` (uses `endpoint_addr`).
  #[view(str = "NadoAuthentication")]
  NadoAuthentication,
}

impl Eip712PrimaryType {
  /// Returns `true` if this primary type derives `verifyingContract` from `ProductId`
  /// (`[0u8; 16] || product_id.to_be_bytes()`) rather than the Endpoint contract address.
  #[inline]
  pub const fn uses_product_verifying_contract(self) -> bool {
    matches!(self, Self::Order)
  }
}

impl core::fmt::Display for Eip712PrimaryType {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// EIP-712 domain separator parameters for Nado Ink L2 signing.
///
/// Nado uses `("Nado", "0.0.1", chain_id, verifying_contract)` where:
/// - `Order` signatures bind `verifying_contract = product_id.verifying_contract()` (big-endian
///   20-byte `product_id`, for example `0x0000000000000000000000000000000000000002` for BTC-PERP).
/// - All non-order executes, Trigger queries, and `StreamAuthentication` bind
///   `verifying_contract = endpoint_addr`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct Eip712Domain {
  /// EIP-712 domain `name` (`"Nado"`).
  #[view(get(const = false))]
  name: Utf8Bytes,
  /// EIP-712 domain `version` (`"0.0.1"`).
  #[view(get(const = false))]
  version: Utf8Bytes,
  /// Target Ink L2 [`ChainId`] (`57073` mainnet / `763373` Sepolia testnet).
  chain_id: ChainId,
  /// EIP-712 `verifyingContract` address (product-derived for `Order`, Endpoint for everything
  /// else).
  verifying_contract: EvmAddress,
}

impl Eip712Domain {
  /// Constructs the canonical EIP-712 domain for signing an `Order` on `(chain_id, product_id)`.
  #[inline]
  pub const fn for_order(chain_id: ChainId, product_id: ProductId) -> Self {
    Self {
      name: Utf8Bytes::from_static(EIP712_DOMAIN_NAME),
      version: Utf8Bytes::from_static(EIP712_DOMAIN_VERSION),
      chain_id,
      verifying_contract: product_id.verifying_contract(),
    }
  }

  /// Constructs the canonical EIP-712 domain for non-order executes, `ListTriggerOrders`, and
  /// `StreamAuthentication` using `(chain_id, endpoint_addr)`.
  #[inline]
  pub const fn for_endpoint(chain_id: ChainId, endpoint_addr: EvmAddress) -> Self {
    Self {
      name: Utf8Bytes::from_static(EIP712_DOMAIN_NAME),
      version: Utf8Bytes::from_static(EIP712_DOMAIN_VERSION),
      chain_id,
      verifying_contract: endpoint_addr,
    }
  }

  /// Constructs the canonical `Order` domain for `(environment, product_id)`.
  #[inline]
  pub const fn for_environment_order(environment: Environment, product_id: ProductId) -> Self {
    Self::for_order(environment.chain_id(), product_id)
  }

  /// Constructs the canonical non-order Endpoint domain for `environment`.
  #[inline]
  pub const fn for_environment_endpoint(environment: Environment) -> Self {
    Self::for_endpoint(environment.chain_id(), environment.endpoint_addr())
  }
}

/// Signable `Order` payload pairing the target `ProductId` with the EIP-712 [`Order`] struct.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct OrderSignPayload {
  /// Target product ID used to derive the per-product `verifyingContract`.
  product_id: ProductId,
  /// EIP-712 `Order` struct to sign.
  order: Order,
}

/// Discriminated typed payload accepted by [`NadoSigner::sign`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum NadoSignPayload {
  /// Single order placement or trigger order (`Order`).
  Order(Box<OrderSignPayload>),
  /// Cancel orders by digest (`Cancellation`).
  Cancellation(Box<Cancellation>),
  /// Cancel all orders on specified products (`CancellationProducts`).
  CancellationProducts(Box<CancellationProducts>),
  /// Collateral withdrawal v1 (`WithdrawCollateral`).
  WithdrawCollateral(Box<WithdrawCollateral>),
  /// Collateral withdrawal v2 (`WithdrawCollateralV2`).
  WithdrawCollateralV2(Box<WithdrawCollateralV2>),
  /// Quote transfer v1 (`TransferQuote`).
  TransferQuote(Box<TransferQuote>),
  /// Quote transfer v2 (`TransferQuoteV2`).
  TransferQuoteV2(Box<TransferQuoteV2>),
  /// Subaccount liquidation (`LiquidateSubaccount`).
  LiquidateSubaccount(Box<LiquidateSubaccount>),
  /// NLP vault mint (`MintNlp`).
  MintNlp(Box<MintNlp>),
  /// NLP vault burn (`BurnNlp`).
  BurnNlp(Box<BurnNlp>),
  /// Full-execute linked signer delegation (`LinkSigner`).
  LinkSigner(Box<LinkSigner>),
  /// Add trade-only order signer (`AddOrderSigner`).
  AddOrderSigner(Box<AddOrderSigner>),
  /// Revoke trade-only order signer (`DeleteOrderSigner`).
  DeleteOrderSigner(Box<DeleteOrderSigner>),
  /// Authenticated Trigger order listing (`ListTriggerOrders`).
  ListTriggerOrders(ListTriggerOrdersTx),
  /// Update conditional trigger dependency (`DependencyUpdate`).
  DependencyUpdate(Box<DependencyUpdate>),
  /// Private WebSocket stream authentication (`StreamAuthentication`).
  StreamAuthentication(StreamAuthenticationTx),
}

impl NadoSignPayload {
  /// Returns the canonical [`Eip712PrimaryType`] for this payload.
  #[inline]
  pub const fn primary_type(&self) -> Eip712PrimaryType {
    match self {
      Self::Order(_) => Eip712PrimaryType::Order,
      Self::Cancellation(_) => Eip712PrimaryType::Cancellation,
      Self::CancellationProducts(_) => Eip712PrimaryType::CancellationProducts,
      Self::WithdrawCollateral(_) => Eip712PrimaryType::WithdrawCollateral,
      Self::WithdrawCollateralV2(_) => Eip712PrimaryType::WithdrawCollateralV2,
      Self::TransferQuote(_) => Eip712PrimaryType::TransferQuote,
      Self::TransferQuoteV2(_) => Eip712PrimaryType::TransferQuoteV2,
      Self::LiquidateSubaccount(_) => Eip712PrimaryType::LiquidateSubaccount,
      Self::MintNlp(_) => Eip712PrimaryType::MintNlp,
      Self::BurnNlp(_) => Eip712PrimaryType::BurnNlp,
      Self::LinkSigner(_) => Eip712PrimaryType::LinkSigner,
      Self::AddOrderSigner(_) => Eip712PrimaryType::AddOrderSigner,
      Self::DeleteOrderSigner(_) => Eip712PrimaryType::DeleteOrderSigner,
      Self::ListTriggerOrders(_) => Eip712PrimaryType::ListTriggerOrders,
      Self::DependencyUpdate(_) => Eip712PrimaryType::DependencyUpdate,
      Self::StreamAuthentication(_) => Eip712PrimaryType::StreamAuthentication,
    }
  }
}

/// Complete, validated EIP-712 signing request passed across the [`NadoSigner`] boundary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct NadoSignRequest {
  /// Derived EIP-712 domain separator parameters.
  domain: Eip712Domain,
  /// Typed Nado action payload.
  payload: NadoSignPayload,
}

impl NadoSignRequest {
  /// Returns the [`Eip712PrimaryType`] of the inner payload.
  #[inline]
  pub const fn primary_type(&self) -> Eip712PrimaryType {
    self.payload.primary_type()
  }

  /// Validates and constructs an `Order` signing request using the per-product
  /// `verifyingContract` derived from `product_id`.
  pub fn for_order(
    chain_id: ChainId,
    product_id: ProductId,
    order: Order,
  ) -> Result<Self, SigningError> {
    validate_order(&order)?;
    Ok(Self {
      domain: Eip712Domain::for_order(chain_id, product_id),
      payload: NadoSignPayload::Order(Box::new(OrderSignPayload::new(product_id, order))),
    })
  }

  /// Validates and constructs a `Cancellation` signing request against `endpoint_addr`.
  pub fn for_cancellation(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: Cancellation,
  ) -> Result<Self, SigningError> {
    validate_cancellation(&tx)?;
    Ok(Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::Cancellation(Box::new(tx)),
    })
  }

  /// Constructs a `CancellationProducts` signing request against `endpoint_addr`.
  #[inline]
  pub fn for_cancellation_products(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: CancellationProducts,
  ) -> Self {
    Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::CancellationProducts(Box::new(tx)),
    }
  }

  /// Validates and constructs a `WithdrawCollateral` signing request against `endpoint_addr`.
  pub fn for_withdraw_collateral(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: WithdrawCollateral,
  ) -> Result<Self, SigningError> {
    if tx.amount().is_zero() {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "withdraw_collateral amount must be non-zero",
      )));
    }
    Ok(Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::WithdrawCollateral(Box::new(tx)),
    })
  }

  /// Validates and constructs a `WithdrawCollateralV2` signing request against `endpoint_addr`.
  pub fn for_withdraw_collateral_v2(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: WithdrawCollateralV2,
  ) -> Result<Self, SigningError> {
    if tx.amount().is_zero() {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "withdraw_collateral_v2 amount must be non-zero",
      )));
    }
    Ok(Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::WithdrawCollateralV2(Box::new(tx)),
    })
  }

  /// Validates and constructs a `TransferQuote` signing request against `endpoint_addr`.
  pub fn for_transfer_quote(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: TransferQuote,
  ) -> Result<Self, SigningError> {
    if tx.amount().is_zero() {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "transfer_quote amount must be non-zero",
      )));
    }
    Ok(Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::TransferQuote(Box::new(tx)),
    })
  }

  /// Validates and constructs a `TransferQuoteV2` signing request against `endpoint_addr`.
  pub fn for_transfer_quote_v2(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: TransferQuoteV2,
  ) -> Result<Self, SigningError> {
    if tx.amount().is_zero() {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "transfer_quote_v2 amount must be non-zero",
      )));
    }
    Ok(Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::TransferQuoteV2(Box::new(tx)),
    })
  }

  /// Validates and constructs a `LiquidateSubaccount` signing request against `endpoint_addr`.
  pub fn for_liquidate_subaccount(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: LiquidateSubaccount,
  ) -> Result<Self, SigningError> {
    if tx.amount().is_zero() {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "liquidate_subaccount amount must be non-zero",
      )));
    }
    Ok(Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::LiquidateSubaccount(Box::new(tx)),
    })
  }

  /// Validates and constructs a `MintNlp` signing request against `endpoint_addr`.
  pub fn for_mint_nlp(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: MintNlp,
  ) -> Result<Self, SigningError> {
    if tx.quote_amount().is_zero() {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "mint_nlp quote_amount must be non-zero",
      )));
    }
    Ok(Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::MintNlp(Box::new(tx)),
    })
  }

  /// Validates and constructs a `BurnNlp` signing request against `endpoint_addr`.
  pub fn for_burn_nlp(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: BurnNlp,
  ) -> Result<Self, SigningError> {
    if tx.nlp_amount().is_zero() {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "burn_nlp nlp_amount must be non-zero",
      )));
    }
    Ok(Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::BurnNlp(Box::new(tx)),
    })
  }

  /// Constructs a `LinkSigner` signing request against `endpoint_addr`.
  #[inline]
  pub fn for_link_signer(chain_id: ChainId, endpoint_addr: EvmAddress, tx: LinkSigner) -> Self {
    Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::LinkSigner(Box::new(tx)),
    }
  }

  /// Constructs an `AddOrderSigner` signing request against `endpoint_addr`.
  #[inline]
  pub fn for_add_order_signer(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: AddOrderSigner,
  ) -> Self {
    Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::AddOrderSigner(Box::new(tx)),
    }
  }

  /// Constructs a `DeleteOrderSigner` signing request against `endpoint_addr`.
  #[inline]
  pub fn for_delete_order_signer(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: DeleteOrderSigner,
  ) -> Self {
    Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::DeleteOrderSigner(Box::new(tx)),
    }
  }

  /// Constructs a `ListTriggerOrders` signing request against `endpoint_addr`.
  #[inline]
  pub const fn for_list_trigger_orders(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: ListTriggerOrdersTx,
  ) -> Self {
    Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::ListTriggerOrders(tx),
    }
  }

  /// Constructs a `DependencyUpdate` signing request against `endpoint_addr`.
  #[inline]
  pub fn for_dependency_update(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: DependencyUpdate,
  ) -> Self {
    Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::DependencyUpdate(Box::new(tx)),
    }
  }

  /// Constructs a `StreamAuthentication` signing request against `endpoint_addr`.
  #[inline]
  pub const fn for_stream_authentication(
    chain_id: ChainId,
    endpoint_addr: EvmAddress,
    tx: StreamAuthenticationTx,
  ) -> Self {
    Self {
      domain: Eip712Domain::for_endpoint(chain_id, endpoint_addr),
      payload: NadoSignPayload::StreamAuthentication(tx),
    }
  }
}

/// Zero-crypto external EIP-712 signer boundary for Nado Exchange.
///
/// Implementations live in higher layers or external wallet adapters (for example, hardware
/// wallets, KMS signers, or the authority-audited EIP-712 signing module).
pub trait NadoSigner {
  /// Returns the signing EVM address (main wallet, linked signer, or order signer).
  fn signer_address(&self) -> EvmAddress;

  /// Returns the [`SignerRole`] held by this signer.
  #[inline]
  fn role(&self) -> SignerRole {
    SignerRole::MainWallet
  }

  /// Produces a `0x`-prefixed EIP-712 [`SignatureHex`] for `request`.
  fn sign(&self, request: &NadoSignRequest) -> Result<SignatureHex, SigningError>;
}

pub(crate) fn validate_order(order: &Order) -> Result<(), SigningError> {
  order.appendix().validate()?;
  if !order.price_x18().is_positive() {
    return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
      "order price_x18 must be positive",
    )));
  }
  if order.amount().is_zero() {
    return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
      "order amount must be non-zero",
    )));
  }
  Ok(())
}

pub(crate) fn validate_cancellation(tx: &Cancellation) -> Result<(), SigningError> {
  if tx.digests().is_empty() {
    return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
      "cancellation digests must not be empty",
    )));
  }
  if tx.product_ids().len() != tx.digests().len() {
    return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
      "cancellation product_ids and digests length mismatch",
    )));
  }
  Ok(())
}

fn sign_checked<S: NadoSigner + ?Sized>(
  signer: &S,
  request: &NadoSignRequest,
) -> Result<SignatureHex, SigningError> {
  let sig = signer.sign(request)?;
  if !sig.is_valid() {
    return Err(SigningError::InvalidSignatureHex(
      InvalidSignatureHexError::new(),
    ));
  }
  Ok(sig)
}

/// Validates, signs, and builds a [`PlaceOrderExecute`] using the per-product EIP-712 domain.
pub fn sign_place_order<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  product_id: ProductId,
  order: Order,
) -> Result<PlaceOrderExecute, SigningError> {
  let req = NadoSignRequest::for_order(chain_id, product_id, order)?;
  let sig = sign_checked(signer, &req)?;
  Ok(PlaceOrderExecute::new(product_id, order, sig))
}

/// Validates, signs, and builds a [`CancelOrdersExecute`] against `endpoint_addr`.
pub fn sign_cancel_orders<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: Cancellation,
) -> Result<CancelOrdersExecute, SigningError> {
  let req = NadoSignRequest::for_cancellation(chain_id, endpoint_addr, tx)?;
  let sig = sign_checked(signer, &req)?;
  let NadoSignPayload::Cancellation(tx) = req.payload else {
    unreachable!()
  };
  Ok(CancelOrdersExecute::new(*tx, sig))
}

/// Signs and builds a [`CancelProductOrdersExecute`] against `endpoint_addr`.
pub fn sign_cancel_product_orders<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: CancellationProducts,
) -> Result<CancelProductOrdersExecute, SigningError> {
  let req = NadoSignRequest::for_cancellation_products(chain_id, endpoint_addr, tx);
  let sig = sign_checked(signer, &req)?;
  let NadoSignPayload::CancellationProducts(tx) = req.payload else {
    unreachable!()
  };
  Ok(CancelProductOrdersExecute::new(*tx, sig))
}

/// Validates, signs, and builds a [`WithdrawCollateralExecute`] against `endpoint_addr`.
pub fn sign_withdraw_collateral<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: WithdrawCollateral,
) -> Result<WithdrawCollateralExecute, SigningError> {
  let req = NadoSignRequest::for_withdraw_collateral(chain_id, endpoint_addr, tx)?;
  let sig = sign_checked(signer, &req)?;
  Ok(WithdrawCollateralExecute::new(tx, sig))
}

/// Validates, signs, and builds a [`WithdrawCollateralV2Execute`] against `endpoint_addr`.
pub fn sign_withdraw_collateral_v2<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: WithdrawCollateralV2,
) -> Result<WithdrawCollateralV2Execute, SigningError> {
  let req = NadoSignRequest::for_withdraw_collateral_v2(chain_id, endpoint_addr, tx)?;
  let sig = sign_checked(signer, &req)?;
  Ok(WithdrawCollateralV2Execute::new(tx, sig))
}

/// Validates, signs, and builds a [`TransferQuoteExecute`] against `endpoint_addr`.
pub fn sign_transfer_quote<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: TransferQuote,
) -> Result<TransferQuoteExecute, SigningError> {
  let req = NadoSignRequest::for_transfer_quote(chain_id, endpoint_addr, tx)?;
  let sig = sign_checked(signer, &req)?;
  Ok(TransferQuoteExecute::new(tx, sig))
}

/// Validates, signs, and builds a [`TransferQuoteV2Execute`] against `endpoint_addr`.
pub fn sign_transfer_quote_v2<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: TransferQuoteV2,
) -> Result<TransferQuoteV2Execute, SigningError> {
  let req = NadoSignRequest::for_transfer_quote_v2(chain_id, endpoint_addr, tx)?;
  let sig = sign_checked(signer, &req)?;
  Ok(TransferQuoteV2Execute::new(tx, sig))
}

/// Validates, signs, and builds a [`LiquidateSubaccountExecute`] against `endpoint_addr`.
pub fn sign_liquidate_subaccount<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: LiquidateSubaccount,
) -> Result<LiquidateSubaccountExecute, SigningError> {
  let req = NadoSignRequest::for_liquidate_subaccount(chain_id, endpoint_addr, tx)?;
  let sig = sign_checked(signer, &req)?;
  Ok(LiquidateSubaccountExecute::new(tx, sig))
}

/// Validates, signs, and builds a [`MintNlpExecute`] against `endpoint_addr`.
pub fn sign_mint_nlp<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: MintNlp,
) -> Result<MintNlpExecute, SigningError> {
  let req = NadoSignRequest::for_mint_nlp(chain_id, endpoint_addr, tx)?;
  let sig = sign_checked(signer, &req)?;
  Ok(MintNlpExecute::new(tx, sig))
}

/// Validates, signs, and builds a [`BurnNlpExecute`] against `endpoint_addr`.
pub fn sign_burn_nlp<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: BurnNlp,
) -> Result<BurnNlpExecute, SigningError> {
  let req = NadoSignRequest::for_burn_nlp(chain_id, endpoint_addr, tx)?;
  let sig = sign_checked(signer, &req)?;
  Ok(BurnNlpExecute::new(tx, sig))
}

/// Signs and builds a [`LinkSignerExecute`] against `endpoint_addr`.
pub fn sign_link_signer<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: LinkSigner,
) -> Result<LinkSignerExecute, SigningError> {
  let req = NadoSignRequest::for_link_signer(chain_id, endpoint_addr, tx);
  let sig = sign_checked(signer, &req)?;
  Ok(LinkSignerExecute::new(tx, sig))
}

/// Signs and builds an [`AddOrderSignerExecute`] against `endpoint_addr`.
pub fn sign_add_order_signer<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: AddOrderSigner,
) -> Result<AddOrderSignerExecute, SigningError> {
  let req = NadoSignRequest::for_add_order_signer(chain_id, endpoint_addr, tx);
  let sig = sign_checked(signer, &req)?;
  Ok(AddOrderSignerExecute::new(tx, sig))
}

/// Signs and builds a [`DeleteOrderSignerExecute`] against `endpoint_addr`.
pub fn sign_delete_order_signer<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: DeleteOrderSigner,
) -> Result<DeleteOrderSignerExecute, SigningError> {
  let req = NadoSignRequest::for_delete_order_signer(chain_id, endpoint_addr, tx);
  let sig = sign_checked(signer, &req)?;
  Ok(DeleteOrderSignerExecute::new(tx, sig))
}

/// Signs and builds a [`ListTriggerOrdersQuery`] against `endpoint_addr`.
pub fn sign_list_trigger_orders<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: ListTriggerOrdersTx,
) -> Result<ListTriggerOrdersQuery, SigningError> {
  let req = NadoSignRequest::for_list_trigger_orders(chain_id, endpoint_addr, tx);
  let sig = sign_checked(signer, &req)?;
  Ok(ListTriggerOrdersQuery::new(tx, sig))
}

/// Signs and builds an [`UpdateDependencyExecute`] against `endpoint_addr`.
pub fn sign_update_dependency<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: DependencyUpdate,
) -> Result<UpdateDependencyExecute, SigningError> {
  let req = NadoSignRequest::for_dependency_update(chain_id, endpoint_addr, tx);
  let sig = sign_checked(signer, &req)?;
  Ok(UpdateDependencyExecute::new(tx, sig))
}

/// Signs and builds a Subscriptions WebSocket [`WsAuthRequest`] (`StreamAuthentication`) against
/// `endpoint_addr`.
pub fn sign_stream_authentication<S: NadoSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  endpoint_addr: EvmAddress,
  tx: StreamAuthenticationTx,
  id: u64,
) -> Result<WsAuthRequest, SigningError> {
  let req = NadoSignRequest::for_stream_authentication(chain_id, endpoint_addr, tx);
  let sig = sign_checked(signer, &req)?;
  Ok(WsAuthRequest::new(tx, sig, id))
}
