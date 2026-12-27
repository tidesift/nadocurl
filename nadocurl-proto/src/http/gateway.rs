//! Transport-blind Nado Gateway v1 query operations (`POST /query` and cached `/edge/query`).

use nadocurl_types::{
  ProductId, SequencerStatus, Utf8Bytes,
  gateway::query::{
    AllProducts, Contracts, DynamicFeeQuote, DynamicFeeQuoteKind, DynamicFeeQuoteQuery,
    EdgeAllProducts, FeeRates, FeeRatesQuery, GatewayQuery, HealthGroups, Insurance,
    IsolatedPositions, IsolatedPositionsQuery, LinkedSigner, LinkedSignerQuery,
    MarketLiquidityQuery, MarketPrice, MarketPriceQuery, MarketPrices, MarketPricesQuery,
    MaxNlpAmount, MaxNlpQuery, MaxOrderSize, MaxOrderSizeQuery, MaxWithdrawable,
    MaxWithdrawableQuery, NlpLockedBalances, NlpLockedBalancesQuery, NlpPoolInfo, Nonces,
    NoncesQuery, OpenOrder, OrderBook, OrderQuery, OrderSigners, OrderSignersQuery, OrdersQuery,
    SubaccountInfo, SubaccountInfoQuery, SubaccountOrders, SymbolsData, SymbolsQuery,
  },
};
use serde::Serialize;
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_gateway_response},
  network::EndpointService,
  rate_limit::RateLimitBucket,
};

fn encode_gateway_query<C: JsonCodec>(
  query: &GatewayQuery,
  weight: u32,
  codec: &C,
) -> Result<EncodedRequest, EncodeError> {
  validate_gateway_query(query)?;
  let bytes = codec.encode_vec(query)?;
  Ok(EncodedRequest::new(
    EndpointService::GatewayV1,
    HttpMethod::Post,
    Utf8Bytes::from_static("/query"),
    EncodedBody::Json(bytes),
    AuthRequirement::Public,
    RateLimitBucket::StandardIp,
    weight,
    true,
  ))
}

pub(crate) fn validate_gateway_query(query: &GatewayQuery) -> Result<(), EncodeError> {
  if let GatewayQuery::SubaccountInfo(params) = query
    && !params.txns_are_valid()
  {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "subaccount_info transactions must be JSON objects",
    )));
  }
  if let GatewayQuery::MaxWithdrawable(params) = query
    && params.recipient().is_some()
    && params.product_id() != ProductId::QUOTE
  {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "max_withdrawable recipient requires product_id 0",
    )));
  }
  Ok(())
}

/// Wraps any Gateway v1 read-only query operation to target Nado's cached low-latency Edge path
/// (`/edge/query`), billed at weight `1` against [`RateLimitBucket::EdgeIp`] (`12_000 / min`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EdgeQuery<O> {
  inner: O,
}

impl<O> EdgeQuery<O> {
  /// Wraps `inner` to dispatch against Nado's cached Edge endpoint (`/edge/query`).
  #[inline]
  pub const fn new(inner: O) -> Self {
    Self { inner }
  }

  /// Returns a shared reference to the wrapped Gateway v1 query operation.
  #[inline]
  pub const fn inner(&self) -> &O {
    &self.inner
  }

  /// Unwraps and returns the inner Gateway v1 query operation.
  #[inline]
  pub fn into_inner(self) -> O {
    self.inner
  }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum EdgeGatewayQueryWire<'a> {
  #[serde(rename = "cached_status")]
  Status {},
  #[serde(rename = "cached_contracts")]
  Contracts {},
  #[serde(rename = "cached_symbols")]
  Symbols(&'a SymbolsQuery),
  #[serde(rename = "cached_all_products")]
  AllProducts {},
  #[serde(rename = "cached_edge_all_products")]
  EdgeAllProducts {},
  #[serde(rename = "cached_health_groups")]
  HealthGroups {},
  #[serde(rename = "cached_nlp_pool_info")]
  NlpPoolInfo {},
  #[serde(rename = "cached_prices")]
  Prices(&'a MarketPricesQuery),
}

impl<O: HttpOperation> HttpOperation for EdgeQuery<O> {
  type Response = O::Response;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let encoded = self.inner.encode(codec)?;
    if encoded.service() != EndpointService::GatewayV1 || encoded.path_and_query() != "/query" {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "EdgeQuery only supports Gateway v1 /query operations",
      )));
    }
    let query: GatewayQuery = codec.decode_slice(encoded.body().as_bytes())?;
    let edge_wire = match &query {
      GatewayQuery::Status => EdgeGatewayQueryWire::Status {},
      GatewayQuery::Contracts => EdgeGatewayQueryWire::Contracts {},
      GatewayQuery::Symbols(q) => EdgeGatewayQueryWire::Symbols(q),
      GatewayQuery::AllProducts => EdgeGatewayQueryWire::AllProducts {},
      GatewayQuery::EdgeAllProducts => EdgeGatewayQueryWire::EdgeAllProducts {},
      GatewayQuery::HealthGroups => EdgeGatewayQueryWire::HealthGroups {},
      GatewayQuery::NlpPoolInfo => EdgeGatewayQueryWire::NlpPoolInfo {},
      GatewayQuery::MarketPrices(q) => EdgeGatewayQueryWire::Prices(q),
      _ => {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "Gateway query is not supported on /edge/query",
        )));
      }
    };
    let bytes = codec.encode_vec(&edge_wire)?;
    Ok(EncodedRequest::new(
      EndpointService::GatewayV1,
      HttpMethod::Post,
      Utf8Bytes::from_static("/edge/query"),
      EncodedBody::Json(bytes),
      AuthRequirement::Public,
      RateLimitBucket::EdgeIp,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    self.inner.decode(status, body, codec)
  }
}

macro_rules! unit_gateway_query_op {
  (
    $(#[$meta:meta])*
    $op:ident,
    variant = $variant:ident,
    weight = $weight:expr,
    response = $resp:ty
  ) => {
    $(#[$meta])*
    #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
    #[view(view = copy, new(const, attrs(inline)))]
    pub struct $op;

    impl HttpOperation for $op {
      type Response = $resp;

      fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
        encode_gateway_query(&GatewayQuery::$variant, $weight, codec)
      }

      fn decode<C: JsonCodec>(
        &self,
        status: u16,
        body: &[u8],
        codec: &C,
      ) -> Result<Self::Response, DecodeError> {
        decode_gateway_response(status, body, codec)
      }
    }
  };
}

macro_rules! wrapped_gateway_query_op {
  (
    $(#[$meta:meta])*
    $op:ident($inner:ty),
    variant = $variant:ident,
    weight = $weight:expr,
    response = $resp:ty
  ) => {
    $(#[$meta])*
    #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
    #[view(new(const, attrs(inline)), get(const, attrs(inline)))]
    pub struct $op {
      /// Typed Gateway v1 query parameters.
      query: $inner,
    }

    impl From<$inner> for $op {
      #[inline]
      fn from(query: $inner) -> Self {
        Self { query }
      }
    }

    impl HttpOperation for $op {
      type Response = $resp;

      fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
        encode_gateway_query(&GatewayQuery::$variant(self.query.clone()), $weight, codec)
      }

      fn decode<C: JsonCodec>(
        &self,
        status: u16,
        body: &[u8],
        codec: &C,
      ) -> Result<Self::Response, DecodeError> {
        decode_gateway_response(status, body, codec)
      }
    }
  };
}

unit_gateway_query_op!(
  /// Queries Nado sequencer health (`type = "status"`, IP weight `1`).
  GetStatus,
  variant = Status,
  weight = 1,
  response = SequencerStatus
);

unit_gateway_query_op!(
  /// Queries chain ID and Endpoint contract address (`type = "contracts"`, IP weight `1`).
  GetContracts,
  variant = Contracts,
  weight = 1,
  response = Contracts
);

wrapped_gateway_query_op!(
  /// Queries active `tx_nonce` and `order_nonce` for an address (`type = "nonces"`, IP weight `2`).
  GetNonces(NoncesQuery),
  variant = Nonces,
  weight = 2,
  response = Nonces
);

wrapped_gateway_query_op!(
  /// Queries trading rules, fee rates, and risk weights per symbol (`type = "symbols"`, IP weight `2`).
  GetSymbols(SymbolsQuery),
  variant = Symbols,
  weight = 2,
  response = SymbolsData
);

unit_gateway_query_op!(
  /// Queries all spot and perpetual product specifications (`type = "all_products"`, IP weight `5`).
  GetAllProducts,
  variant = AllProducts,
  weight = 5,
  response = AllProducts
);

unit_gateway_query_op!(
  /// Queries cross-chain product snapshots (`type = "edge_all_products"`, IP weight `5`).
  GetEdgeAllProducts,
  variant = EdgeAllProducts,
  weight = 5,
  response = EdgeAllProducts
);

/// Queries an L2 order book snapshot (`type = "market_liquidity"`, IP weight `1`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetMarketLiquidity {
  /// Product ID and per-side book depth (`depth > 0`).
  query: MarketLiquidityQuery,
}

impl From<MarketLiquidityQuery> for GetMarketLiquidity {
  #[inline]
  fn from(query: MarketLiquidityQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetMarketLiquidity {
  type Response = OrderBook;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.query.depth() == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "market_liquidity depth must be greater than zero",
      )));
    }
    encode_gateway_query(&GatewayQuery::MarketLiquidity(self.query), 1, codec)
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_response(status, body, codec)
  }
}

wrapped_gateway_query_op!(
  /// Queries top-of-book BBO for a single product (`type = "market_price"`, IP weight `1`).
  GetMarketPrice(MarketPriceQuery),
  variant = MarketPrice,
  weight = 1,
  response = MarketPrice
);

/// Queries top-of-book BBO for multiple products (`type = "market_prices"`, IP weight
/// `len(product_ids)`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetMarketPrices {
  /// Target product IDs (must be non-empty).
  query: MarketPricesQuery,
}

impl From<MarketPricesQuery> for GetMarketPrices {
  #[inline]
  fn from(query: MarketPricesQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetMarketPrices {
  type Response = MarketPrices;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let count = self.query.product_ids().len();
    if count == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "market_prices product_ids must not be empty",
      )));
    }
    let weight = u32::try_from(count).unwrap_or(u32::MAX);
    encode_gateway_query(
      &GatewayQuery::MarketPrices(self.query.clone()),
      weight,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_response(status, body, codec)
  }
}

wrapped_gateway_query_op!(
  /// Looks up a single resting order by `(product_id, digest)` (`type = "order"`, IP weight `1`).
  GetOrder(OrderQuery),
  variant = Order,
  weight = 1,
  response = OpenOrder
);

/// Queries open orders for a subaccount (`type = "orders"`, IP weight `2 * len(product_ids)` or
/// `2`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrders {
  /// Subaccount and optional product filter.
  query: OrdersQuery,
}

impl From<OrdersQuery> for GetOrders {
  #[inline]
  fn from(query: OrdersQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetOrders {
  type Response = SubaccountOrders;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let count = self.query.product_ids().len().max(1);
    let weight = u32::try_from(count).unwrap_or(u32::MAX).saturating_mul(2);
    encode_gateway_query(&GatewayQuery::Orders(self.query.clone()), weight, codec)
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_response(status, body, codec)
  }
}

/// Queries unified cross-margin subaccount state (`type = "subaccount_info"`, IP weight `2`, `10`
/// with simulation, or `15` with simulation and `pre_state=true`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetSubaccountInfo {
  /// Subaccount and optional dry-run `txns`.
  query: SubaccountInfoQuery,
}

impl From<SubaccountInfoQuery> for GetSubaccountInfo {
  #[inline]
  fn from(query: SubaccountInfoQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetSubaccountInfo {
  type Response = SubaccountInfo;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let weight = match (self.query.txns().is_some(), self.query.pre_state()) {
      (false, _) => 2,
      (true, Some(true)) => 15,
      (true, _) => 10,
    };
    encode_gateway_query(
      &GatewayQuery::SubaccountInfo(self.query.clone()),
      weight,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_response(status, body, codec)
  }
}

wrapped_gateway_query_op!(
  /// Queries active isolated-margin positions for a cross subaccount (`type = "isolated_positions"`, IP weight `10`).
  GetIsolatedPositions(IsolatedPositionsQuery),
  variant = IsolatedPositions,
  weight = 10,
  response = IsolatedPositions
);

wrapped_gateway_query_op!(
  /// Queries maximum allowable order size (`type = "max_order_size"`, IP weight `5`).
  GetMaxOrderSize(MaxOrderSizeQuery),
  variant = MaxOrderSize,
  weight = 5,
  response = MaxOrderSize
);

wrapped_gateway_query_op!(
  /// Queries maximum withdrawable spot quantity (`type = "max_withdrawable"`, IP weight `5`).
  GetMaxWithdrawable(MaxWithdrawableQuery),
  variant = MaxWithdrawable,
  weight = 5,
  response = MaxWithdrawable
);

wrapped_gateway_query_op!(
  /// Queries maximum NLP vault mintable quote amount (`type = "max_nlp_mintable"`, IP weight `20`).
  GetMaxNlpMintable(MaxNlpQuery),
  variant = MaxNlpMintable,
  weight = 20,
  response = MaxNlpAmount
);

wrapped_gateway_query_op!(
  /// Queries maximum NLP vault burnable share amount (`type = "max_nlp_burnable"`, IP weight `20`).
  GetMaxNlpBurnable(MaxNlpQuery),
  variant = MaxNlpBurnable,
  weight = 20,
  response = MaxNlpAmount
);

unit_gateway_query_op!(
  /// Queries active NLP liquidity provider vault pools (`type = "nlp_pool_info"`, IP weight `20`).
  GetNlpPoolInfo,
  variant = NlpPoolInfo,
  weight = 20,
  response = NlpPoolInfo
);

wrapped_gateway_query_op!(
  /// Queries locked and unlocked NLP shares for a subaccount (`type = "nlp_locked_balances"`, IP weight `20`).
  GetNlpLockedBalances(NlpLockedBalancesQuery),
  variant = NlpLockedBalances,
  weight = 20,
  response = NlpLockedBalances
);

wrapped_gateway_query_op!(
  /// Queries per-product fee schedule and sequencer fees (`type = "fee_rates"`, IP weight `2`).
  GetFeeRates(FeeRatesQuery),
  variant = FeeRates,
  weight = 2,
  response = FeeRates
);

/// Queries dynamic sequencer fee quote for v2 withdrawal/transfer (`type = "dynamic_fee_quote"`,
/// IP weight `2`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetDynamicFeeQuote {
  /// Typed Gateway v1 dynamic fee quote parameters.
  query: DynamicFeeQuoteQuery,
}

impl From<DynamicFeeQuoteQuery> for GetDynamicFeeQuote {
  #[inline]
  fn from(query: DynamicFeeQuoteQuery) -> Self {
    Self { query }
  }
}

impl HttpOperation for GetDynamicFeeQuote {
  type Response = DynamicFeeQuote;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    match self.query.kind() {
      DynamicFeeQuoteKind::Withdrawal if self.query.product_id().is_none() => {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "dynamic_fee_quote withdrawal requires product_id",
        )));
      }
      DynamicFeeQuoteKind::TransferQuote if self.query.recipient().is_none() => {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "dynamic_fee_quote transfer_quote requires recipient",
        )));
      }
      _ => {}
    }
    encode_gateway_query(&GatewayQuery::DynamicFeeQuote(self.query), 2, codec)
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_gateway_response(status, body, codec)
  }
}

unit_gateway_query_op!(
  /// Queries correlated spot/perp health offset pairs (`type = "health_groups"`, IP weight `2`).
  GetHealthGroups,
  variant = HealthGroups,
  weight = 2,
  response = HealthGroups
);

wrapped_gateway_query_op!(
  /// Queries active full-execute linked signer (`type = "linked_signer"`, IP weight `5`).
  GetLinkedSigner(LinkedSignerQuery),
  variant = LinkedSigner,
  weight = 5,
  response = LinkedSigner
);

wrapped_gateway_query_op!(
  /// Queries active trade-only order signers (`type = "order_signers"`, IP weight `5`).
  GetOrderSigners(OrderSignersQuery),
  variant = OrderSigners,
  weight = 5,
  response = OrderSigners
);

unit_gateway_query_op!(
  /// Queries protocol insurance fund balance (`type = "insurance"`, IP weight `2`).
  GetInsurance,
  variant = Insurance,
  weight = 2,
  response = Insurance
);
