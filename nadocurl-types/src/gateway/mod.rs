//! Nado Gateway v1 (queries & signed executes) and v2 (human-readable market data) REST models.

/// Gateway v1 signed execute actions and EIP-712 transaction payloads.
pub mod execute;

/// Gateway v1 query requests and response payloads (all 24 operations).
pub mod query;

/// Gateway & Archive v2 human-readable `Decimal` market data models.
pub mod v2;

pub use execute::{
  AddOrderSigner, AddOrderSignerExecute, BurnNlp, BurnNlpExecute, CancelAndPlaceExecute,
  CancelOrdersExecute, CancelOrdersResponse, CancelProductOrdersExecute, Cancellation,
  CancellationProducts, DeleteOrderSigner, DeleteOrderSignerExecute, GatewayExecute, LinkSigner,
  LinkSignerExecute, LiquidateSubaccount, LiquidateSubaccountExecute, MintNlp, MintNlpExecute,
  Order, OrderSignerExecute, PlaceOrderExecute, PlaceOrderOutcome, PlaceOrderResponse,
  PlaceOrdersExecute, PlaceOrdersItemResponse, PlaceOrdersResponse, TokenAmount, TransferQuote,
  TransferQuoteExecute, TransferQuoteV2, TransferQuoteV2Execute, WithdrawCollateral,
  WithdrawCollateralExecute, WithdrawCollateralV2, WithdrawCollateralV2Execute,
};
pub use query::{
  AllProducts, BookInfo, Contracts, DynamicFeeQuote, DynamicFeeQuoteKind, DynamicFeeQuoteQuery,
  EdgeAllProducts, FeeRates, FeeRatesQuery, GatewayQuery, HealthGroup, HealthGroups,
  HealthSnapshot, Insurance, IsolatedPosition, IsolatedPositions, IsolatedPositionsQuery,
  LinkedSigner, LinkedSignerQuery, MarketLiquidityQuery, MarketPrice, MarketPriceQuery,
  MarketPrices, MarketPricesQuery, MaxNlpAmount, MaxNlpQuery, MaxOrderSize, MaxOrderSizeQuery,
  MaxWithdrawable, MaxWithdrawableQuery, NlpLockedBalance, NlpLockedBalances,
  NlpLockedBalancesQuery, NlpPool, NlpPoolInfo, Nonces, NoncesQuery, OpenOrder, OrderBook,
  OrderQuery, OrderSigners, OrderSignersQuery, OrdersQuery, PerpBalance, PerpBalanceAmount,
  PerpProduct, PerpProductState, ProductOrderList, ProductOrders, RiskParams, SpotBalance,
  SpotBalanceAmount, SpotProduct, SpotProductConfig, SpotProductState, SubaccountInfo,
  SubaccountInfoQuery, SubaccountOrders, SymbolInfo, SymbolsData, SymbolsMap, SymbolsQuery,
};
pub use v2::{V2Asset, V2Contract, V2OrderBook, V2Ticker, V2Trade};
