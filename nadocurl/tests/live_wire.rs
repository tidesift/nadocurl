//! Live Nado wire-contract integration tests (`strict-serde` + real REST & WebSocket).
//!
//! All tests in this file are `#[ignore]` so offline CI stays fast and deterministic.
//! Run against Nado Ink Sepolia Testnet (`NADOCURL_LIVE_ENV=testnet`) or Ink Mainnet
//! (`NADOCURL_LIVE_ENV=mainnet`) via `.github/workflows/live-public.yml` or:
//!
//! ```sh
//! NADOCURL_LIVE_ENV=testnet cargo test -p nadocurl \
//!   --features ureq,reqwest,tungstenite,tokio-tungstenite,strict-serde \
//!   --test live_wire -- --ignored --test-threads=1 --nocapture
//! ```

#![cfg(all(
  feature = "std",
  feature = "ureq",
  feature = "reqwest",
  feature = "tungstenite",
  feature = "tokio-tungstenite",
  feature = "strict-serde"
))]
// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::{fmt::Write as _, thread, time::Duration};

use nadocurl::{
  HttpClientError, ReqwestHttpClient, TokioTungsteniteGatewayWsClient, TokioTungsteniteWsClient,
  TungsteniteGatewayWsClient, TungsteniteWsClient, UreqHttpClient, WsClientOptions,
  proto::{
    DecodeError, EndpointOptions, Environment, GatewayWsVersion, WsGatewayConfig,
    WsSubscriptionConfig,
    http::{
      archive::{
        GetArchiveCandlesticks, GetArchiveEdgeCandlesticks, GetArchiveEvents,
        GetArchiveFundingRate, GetArchiveFundingRates, GetArchiveIsolatedSubaccounts,
        GetArchiveMarketSnapshots, GetArchiveMatches, GetArchiveNlpSnapshots,
        GetArchiveOraclePrices, GetArchiveOrders, GetArchivePerpPrices, GetArchivePortfolio,
        GetArchiveQuotePrice, GetArchiveSequencerBacklog,
      },
      gateway::{
        EdgeQuery, GetAllProducts, GetContracts, GetDynamicFeeQuote, GetEdgeAllProducts,
        GetFeeRates, GetHealthGroups, GetInsurance, GetIsolatedPositions, GetLinkedSigner,
        GetMarketLiquidity, GetMarketPrice, GetMarketPrices, GetMaxNlpBurnable, GetMaxNlpMintable,
        GetMaxOrderSize, GetMaxWithdrawable, GetNlpLockedBalances, GetNlpPoolInfo, GetNonces,
        GetOrder, GetOrderSigners, GetOrders, GetStatus, GetSubaccountInfo, GetSymbols,
      },
      rewards::{GetPointsLeaderboard, GetRewardsSummary, GetXStocksMetadata},
      trigger::ListTwapExecutions,
      v2::{GetV2Assets, GetV2Contracts, GetV2OrderBook, GetV2Tickers, GetV2Trades},
    },
  },
  transport::HttpClientOptions,
  types::{
    CandlestickGranularity, ErrorCode, EvmAddress, I128X18, OrderDigest, PositionDirection,
    ProductId, SequencerStatus, Subaccount, Symbol, ThinVec,
    archive::{
      ArchiveProductQuery, ArchiveProductsQuery, ArchiveSnapshotsQuery, ArchiveSubaccountQuery,
      CandlesticksQuery, EventsLimit, EventsQuery, HistoricalOrdersQuery, MarketSnapshotsQuery,
      MatchesQuery,
    },
    gateway::query::{
      Contracts, DynamicFeeQuoteQuery, FeeRatesQuery, GatewayQuery, IsolatedPositionsQuery,
      LinkedSignerQuery, MarketLiquidityQuery, MarketPriceQuery, MarketPricesQuery, MaxNlpQuery,
      MaxOrderSizeQuery, MaxWithdrawableQuery, NlpLockedBalancesQuery, NoncesQuery, OrderQuery,
      OrderSignersQuery, OrdersQuery, SubaccountInfoQuery, SymbolsQuery,
    },
    rewards::{LeaderboardRankType, PointsLeaderboardQuery},
    trigger::ListTwapExecutionsQuery,
    ws::{WsProductStream, WsStreamSpec},
  },
};

const ZERO_DIGEST: OrderDigest = OrderDigest::ZERO;
/// Live Nado Gateway `query_order` returns error code `2020` when a digest is no longer resting on
/// the book.
const LIVE_ORDER_NOT_FOUND_CODE: ErrorCode = ErrorCode::new(2020);

fn target_environment() -> Environment {
  match std::env::var("NADOCURL_LIVE_ENV")
    .unwrap_or_else(|_| String::from("testnet"))
    .to_ascii_lowercase()
    .as_str()
  {
    "mainnet" => Environment::Mainnet,
    "testnet" => Environment::Testnet,
    other => panic!("unsupported NADOCURL_LIVE_ENV={other:?}; expected `testnet` or `mainnet`"),
  }
}

fn live_http_options() -> HttpClientOptions {
  HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20))
}

fn live_sync_client(env: Environment) -> UreqHttpClient {
  UreqHttpClient::from_options(&EndpointOptions::official(env), &live_http_options())
    .expect("official Nado endpoint options are valid")
}

fn live_async_client(env: Environment) -> ReqwestHttpClient {
  ReqwestHttpClient::from_options(&EndpointOptions::official(env), &live_http_options())
    .expect("official Nado endpoint options are valid")
}

/// Pacing between standard Nado REST queries (~2.5 req/s, well under 50% of the published 400
/// weight / 10s and 2,400 weight / min IP quotas).
fn pace() {
  thread::sleep(Duration::from_millis(400));
}

/// Extra pacing after weight-20 NLP Gateway queries to stay below 50% of the 10-second burst
/// budget.
fn pace_heavy() {
  thread::sleep(Duration::from_millis(1_000));
}

fn api_error_code<E>(err: &HttpClientError<E>) -> Option<ErrorCode> {
  match err {
    HttpClientError::Decode(failed) => match failed.error() {
      DecodeError::Api(api) => api.code(),
      _ => None,
    },
    _ => None,
  }
}

fn record_failure(failures: &mut Vec<String>, label: &str, detail: impl std::fmt::Display) {
  let entry = format!("{label}: {detail}");
  eprintln!("FAIL {entry}");
  failures.push(entry);
}

fn check_cond(failures: &mut Vec<String>, label: &str, cond: bool, detail: &str) {
  if !cond {
    record_failure(failures, label, detail);
  }
}

fn finish_live_failures(suite: &str, failures: &[String]) {
  if !failures.is_empty() {
    let mut msg = format!("{suite} recorded {} failure(s):\n", failures.len());
    for (idx, failure) in failures.iter().enumerate() {
      let _ = writeln!(msg, "  {}. {failure}", idx + 1);
    }
    panic!("{msg}");
  }
}

fn run_call<T, E: std::fmt::Debug>(
  failures: &mut Vec<String>,
  label: &str,
  result: Result<T, HttpClientError<E>>,
) -> Option<T> {
  match result {
    Ok(val) => Some(val),
    Err(err) => {
      record_failure(failures, label, format!("{err:?}"));
      None
    }
  }
}

fn run_call_or_api_codes<T, E: std::fmt::Debug>(
  failures: &mut Vec<String>,
  label: &str,
  result: Result<T, HttpClientError<E>>,
  allowed: &[ErrorCode],
) -> Option<T> {
  match result {
    Ok(val) => Some(val),
    Err(err) => {
      if let Some(code) = api_error_code(&err)
        && allowed.contains(&code)
      {
        return None;
      }
      record_failure(failures, label, format!("{err:?}"));
      None
    }
  }
}

struct LiveFixtures {
  quote_spot_id: ProductId,
  perp_id: ProductId,
  second_perp_id: ProductId,
  perp_price_x18: I128X18,
  nlp_subaccount: Subaccount,
  active_subaccount: Subaccount,
  active_owner: EvmAddress,
  rewards_wallet: EvmAddress,
  resting_order: Option<(ProductId, OrderDigest)>,
  recent_digest: OrderDigest,
  ticker_id: Symbol,
}

fn discover_live_fixtures(
  env: Environment,
  client: &UreqHttpClient,
  failures: &mut Vec<String>,
) -> LiveFixtures {
  // 1. Sequencer status & chain contracts.
  if let Some(resp) = run_call(failures, "GetStatus", client.execute(&GetStatus::new())) {
    let status = resp.into_body();
    eprintln!("  GetStatus ({env}): {status}");
  }
  pace();

  let fallback_owner = match env {
    Environment::Mainnet => EvmAddress::MAINNET_ENDPOINT,
    _ => EvmAddress::TESTNET_ENDPOINT,
  };
  let mut endpoint_addr = fallback_owner;
  if let Some(resp) = run_call(
    failures,
    "GetContracts",
    client.execute(&GetContracts::new()),
  ) {
    let contracts = resp.into_body();
    check_cond(
      failures,
      "GetContracts",
      contracts.chain_id() == env.chain_id(),
      &format!(
        "expected chain_id {}, got {}",
        env.chain_id(),
        contracts.chain_id()
      ),
    );
    check_cond(
      failures,
      "GetContracts",
      !contracts.endpoint_addr().is_zero(),
      "endpoint_addr must be non-zero",
    );
    endpoint_addr = contracts.endpoint_addr();
  }
  pace();

  // 2. Discover quote spot product and active perpetual products dynamically.
  let mut quote_spot_id = ProductId::new(0);
  let mut perp_id = ProductId::new(2);
  let mut second_perp_id = ProductId::new(0);
  let mut perp_price_x18 = I128X18::from_whole(50_000);

  if let Some(resp) = run_call(
    failures,
    "GetAllProducts",
    client.execute(&GetAllProducts::new()),
  ) {
    let products = resp.into_body();
    check_cond(
      failures,
      "GetAllProducts",
      !products.spot_products().is_empty(),
      "spot_products must not be empty",
    );
    check_cond(
      failures,
      "GetAllProducts",
      !products.perp_products().is_empty(),
      "perp_products must not be empty",
    );
    if let Some(quote) = products
      .spot_products()
      .iter()
      .find(|p| p.product_id() == ProductId::new(0))
      .or_else(|| products.spot_products().first())
    {
      quote_spot_id = quote.product_id();
    }
    let active_perp = products
      .perp_products()
      .iter()
      .find(|p| !p.state().open_interest().is_zero() && p.oracle_price_x18().is_positive())
      .or_else(|| {
        products
          .perp_products()
          .iter()
          .find(|p| p.oracle_price_x18().is_positive())
      })
      .or_else(|| products.perp_products().first());
    if let Some(p) = active_perp {
      perp_id = p.product_id();
      if p.oracle_price_x18().is_positive() {
        perp_price_x18 = p.oracle_price_x18();
      }
    }
    second_perp_id = products
      .perp_products()
      .iter()
      .find(|p| p.product_id() != perp_id)
      .map_or(quote_spot_id, |p| p.product_id());
  }
  pace();

  // 3. Discover NLP pool subaccount and any live resting order on the NLP book.
  let mut nlp_subaccount = Subaccount::default_for(endpoint_addr);
  let mut resting_order: Option<(ProductId, OrderDigest)> = None;
  if let Some(resp) = run_call(
    failures,
    "GetNlpPoolInfo",
    client.execute(&GetNlpPoolInfo::new()),
  ) {
    let info = resp.into_body();
    check_cond(
      failures,
      "GetNlpPoolInfo",
      !info.nlp_pools().is_empty(),
      "nlp_pools must not be empty",
    );
    if let Some(pool) = info.nlp_pools().first() {
      nlp_subaccount = pool.subaccount();
      if let Some(ord) = pool.open_orders().first() {
        resting_order = Some((ord.product_id(), ord.digest()));
      }
    }
  }
  pace_heavy();

  // 4. Discover an active trader subaccount and recent digest from Archive matches.
  let mut active_subaccount = nlp_subaccount;
  let mut recent_digest = ZERO_DIGEST;
  if let Some(resp) = run_call(
    failures,
    "GetArchiveMatches",
    client.execute(&GetArchiveMatches::new(
      MatchesQuery::new()
        .with_product_ids(ThinVec::from_slice(&[perp_id]))
        .with_limit(5),
    )),
  ) {
    let matches = resp.into_body();
    if let Some(m) = matches.matches().first() {
      active_subaccount = m.order().sender();
      recent_digest = m.digest();
    }
  }
  let active_owner = active_subaccount.owner();
  pace();

  // 5. Inspect active trader open orders (also captures a live resting order if NLP had none).
  if let Some(resp) = run_call(
    failures,
    "GetOrders",
    client.execute(&GetOrders::new(
      OrdersQuery::new(active_subaccount).with_product_ids(ThinVec::from_slice(&[perp_id])),
    )),
  ) {
    let orders = resp.into_body();
    if resting_order.is_none() {
      for list in orders.product_orders() {
        if let Some(ord) = list.orders().first() {
          resting_order = Some((ord.product_id(), ord.digest()));
          break;
        }
      }
    }
  }
  pace();

  // 6. Discover a live V2 ticker_id matching `perp_id`.
  let mut ticker_id = Symbol::from_static("BTC-PERP_USDT0");
  if let Some(resp) = run_call(
    failures,
    "GetV2Contracts",
    client.execute(&GetV2Contracts::new()),
  ) {
    let contracts = resp.into_body();
    check_cond(
      failures,
      "GetV2Contracts",
      !contracts.is_empty(),
      "v2 contracts map must not be empty",
    );
    if let Some((sym, _)) = contracts
      .iter()
      .find(|(_, c)| c.product_id() == perp_id)
      .or_else(|| contracts.iter().next())
    {
      ticker_id = sym.clone();
    }
  }
  pace();

  // 7. Discover a leaderboard wallet for Rewards nado_points.
  let mut rewards_wallet = active_owner;
  if let Some(resp) = run_call(
    failures,
    "GetPointsLeaderboard",
    client.execute(&GetPointsLeaderboard::new(
      PointsLeaderboardQuery::new(1)
        .with_rank_type(LeaderboardRankType::Roi)
        .with_limit(5),
    )),
  ) {
    let lb = resp.into_body();
    if let Some(pos) = lb.positions().first() {
      rewards_wallet = pos.subaccount().owner();
    }
  }
  pace();

  eprintln!(
    "  Discovered ({env}): quote_spot={quote_spot_id}, perp={perp_id}, second_perp={second_perp_id}, ticker={ticker_id}, resting_order={}",
    resting_order.is_some()
  );

  LiveFixtures {
    quote_spot_id,
    perp_id,
    second_perp_id,
    perp_price_x18,
    nlp_subaccount,
    active_subaccount,
    active_owner,
    rewards_wallet,
    resting_order,
    recent_digest,
    ticker_id,
  }
}

fn tier0_gateway_v1_reads(
  env: Environment,
  client: &UreqHttpClient,
  fx: &LiveFixtures,
  failures: &mut Vec<String>,
) {
  if let Some(resp) = run_call(
    failures,
    "GetSymbols",
    client.execute(&GetSymbols::new(SymbolsQuery::new())),
  ) {
    check_cond(
      failures,
      "GetSymbols",
      !resp.into_body().symbols().is_empty(),
      "symbols map must not be empty",
    );
  }
  pace();

  let _ = run_call(
    failures,
    "GetEdgeAllProducts",
    client.execute(&GetEdgeAllProducts::new()),
  );
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetMarketLiquidity",
    client.execute(&GetMarketLiquidity::new(MarketLiquidityQuery::new(
      fx.perp_id, 5,
    ))),
  ) {
    let book = resp.into_body();
    check_cond(
      failures,
      "GetMarketLiquidity",
      !book.bids().is_empty() || !book.asks().is_empty(),
      "expected non-empty order book on active perp product",
    );
  }
  pace();

  let mut live_price_x18 = fx.perp_price_x18;
  if let Some(resp) = run_call(
    failures,
    "GetMarketPrice",
    client.execute(&GetMarketPrice::new(MarketPriceQuery::new(fx.perp_id))),
  ) {
    let mp = resp.into_body();
    check_cond(
      failures,
      "GetMarketPrice",
      mp.product_id() == fx.perp_id,
      "product_id mismatch",
    );
    if mp.bid_x18().is_positive() {
      live_price_x18 = mp.bid_x18();
    }
  }
  pace();

  let price_ids = ThinVec::from_slice(&[fx.perp_id, fx.second_perp_id]);
  if let Some(resp) = run_call(
    failures,
    "GetMarketPrices",
    client.execute(&GetMarketPrices::new(MarketPricesQuery::new(
      price_ids.clone(),
    ))),
  ) {
    check_cond(
      failures,
      "GetMarketPrices",
      !resp.into_body().market_prices().is_empty(),
      "market_prices must not be empty",
    );
  }
  pace();

  let (order_pid, order_digest) = fx.resting_order.unwrap_or((fx.perp_id, fx.recent_digest));
  let _ = run_call_or_api_codes(
    failures,
    "GetOrder",
    client.execute(&GetOrder::new(OrderQuery::new(order_pid, order_digest))),
    &[LIVE_ORDER_NOT_FOUND_CODE, ErrorCode::ORDER_NOT_FOUND],
  );
  pace();

  let _ = run_call(
    failures,
    "GetNonces",
    client.execute(&GetNonces::new(NoncesQuery::new(fx.active_owner))),
  );
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetSubaccountInfo",
    client.execute(&GetSubaccountInfo::new(SubaccountInfoQuery::new(
      fx.nlp_subaccount,
    ))),
  ) {
    check_cond(
      failures,
      "GetSubaccountInfo",
      resp.into_body().exists(),
      "NLP pool subaccount must exist",
    );
  }
  pace();

  let _ = run_call(
    failures,
    "GetIsolatedPositions",
    client.execute(&GetIsolatedPositions::new(IsolatedPositionsQuery::new(
      fx.active_subaccount,
    ))),
  );
  pace();

  let _ = run_call(
    failures,
    "GetMaxOrderSize",
    client.execute(&GetMaxOrderSize::new(MaxOrderSizeQuery::new(
      fx.nlp_subaccount,
      fx.perp_id,
      live_price_x18,
      PositionDirection::Long,
    ))),
  );
  pace();

  let _ = run_call(
    failures,
    "GetMaxWithdrawable",
    client.execute(&GetMaxWithdrawable::new(MaxWithdrawableQuery::new(
      fx.nlp_subaccount,
      fx.quote_spot_id,
    ))),
  );
  pace();

  let _ = run_call(
    failures,
    "GetMaxNlpMintable",
    client.execute(&GetMaxNlpMintable::new(MaxNlpQuery::new(fx.nlp_subaccount))),
  );
  pace_heavy();

  let _ = run_call(
    failures,
    "GetMaxNlpBurnable",
    client.execute(&GetMaxNlpBurnable::new(MaxNlpQuery::new(fx.nlp_subaccount))),
  );
  pace_heavy();

  let _ = run_call(
    failures,
    "GetNlpLockedBalances",
    client.execute(&GetNlpLockedBalances::new(NlpLockedBalancesQuery::new(
      fx.nlp_subaccount,
    ))),
  );
  pace_heavy();

  let _ = run_call(
    failures,
    "GetFeeRates",
    client.execute(&GetFeeRates::new(FeeRatesQuery::new(fx.nlp_subaccount))),
  );
  pace();

  let _ = run_call(
    failures,
    "GetDynamicFeeQuote",
    client.execute(&GetDynamicFeeQuote::new(DynamicFeeQuoteQuery::withdrawal(
      fx.nlp_subaccount,
      fx.quote_spot_id,
    ))),
  );
  pace();

  let _ = run_call(
    failures,
    "GetHealthGroups",
    client.execute(&GetHealthGroups::new()),
  );
  pace();

  let _ = run_call(
    failures,
    "GetLinkedSigner",
    client.execute(&GetLinkedSigner::new(LinkedSignerQuery::new(
      fx.nlp_subaccount,
    ))),
  );
  pace();

  let _ = run_call(
    failures,
    "GetOrderSigners",
    client.execute(&GetOrderSigners::new(OrderSignersQuery::new(
      fx.active_subaccount,
    ))),
  );
  pace();

  let _ = run_call(
    failures,
    "GetInsurance",
    client.execute(&GetInsurance::new()),
  );
  pace();

  // Cached EdgeQuery (`/edge/query`) rewrite verification across representative supported ops.
  let _ = run_call(
    failures,
    "EdgeQuery(GetStatus)",
    client.execute(&EdgeQuery::new(GetStatus::new())),
  );
  pace();
  if let Some(resp) = run_call(
    failures,
    "EdgeQuery(GetContracts)",
    client.execute(&EdgeQuery::new(GetContracts::new())),
  ) {
    check_cond(
      failures,
      "EdgeQuery(GetContracts)",
      resp.into_body().chain_id() == env.chain_id(),
      "edge contracts chain_id mismatch",
    );
  }
  pace();
  let _ = run_call(
    failures,
    "EdgeQuery(GetHealthGroups)",
    client.execute(&EdgeQuery::new(GetHealthGroups::new())),
  );
  pace();
  let _ = run_call(
    failures,
    "EdgeQuery(GetMarketPrices)",
    client.execute(&EdgeQuery::new(GetMarketPrices::new(
      MarketPricesQuery::new(price_ids),
    ))),
  );
  pace();
}

fn tier0_v2_reads(client: &UreqHttpClient, fx: &LiveFixtures, failures: &mut Vec<String>) {
  if let Some(resp) = run_call(failures, "GetV2Assets", client.execute(&GetV2Assets::new())) {
    check_cond(
      failures,
      "GetV2Assets",
      !resp.into_body().is_empty(),
      "v2 assets list must not be empty",
    );
  }
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetV2OrderBook",
    client.execute(&GetV2OrderBook::new(fx.ticker_id.clone(), 5)),
  ) {
    let book = resp.into_body();
    check_cond(
      failures,
      "GetV2OrderBook",
      book.ticker_id() == &fx.ticker_id,
      "v2 orderbook ticker_id mismatch",
    );
  }
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetV2Tickers",
    client.execute(&GetV2Tickers::new()),
  ) {
    check_cond(
      failures,
      "GetV2Tickers",
      !resp.into_body().is_empty(),
      "v2 tickers map must not be empty",
    );
  }
  pace();

  let _ = run_call(
    failures,
    "GetV2Trades",
    client.execute(&GetV2Trades::new(fx.ticker_id.clone()).with_limit(5)),
  );
  pace();
}

fn tier0_archive_v1_reads(client: &UreqHttpClient, fx: &LiveFixtures, failures: &mut Vec<String>) {
  let _ = run_call(
    failures,
    "GetArchiveCandlesticks",
    client.execute(&GetArchiveCandlesticks::new(
      CandlesticksQuery::new(fx.perp_id, CandlestickGranularity::OneHour).with_limit(5),
    )),
  );
  pace();

  let _ = run_call(
    failures,
    "GetArchiveEdgeCandlesticks",
    client.execute(&GetArchiveEdgeCandlesticks::new(
      CandlesticksQuery::new(fx.perp_id, CandlestickGranularity::OneHour).with_limit(5),
    )),
  );
  pace();

  let _ = run_call(
    failures,
    "GetArchiveOrders",
    client.execute(&GetArchiveOrders::new(
      HistoricalOrdersQuery::new()
        .with_subaccounts(ThinVec::from_slice(&[fx.active_subaccount]))
        .with_limit(5),
    )),
  );
  pace();

  let _ = run_call(
    failures,
    "GetArchiveEvents",
    client.execute(&GetArchiveEvents::new(
      EventsQuery::new()
        .with_subaccounts(ThinVec::from_slice(&[fx.active_subaccount]))
        .with_limit(EventsLimit::Raw(5)),
    )),
  );
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetArchiveFundingRate",
    client.execute(&GetArchiveFundingRate::new(ArchiveProductQuery::new(
      fx.perp_id,
    ))),
  ) {
    check_cond(
      failures,
      "GetArchiveFundingRate",
      resp.into_body().product_id() == fx.perp_id,
      "funding_rate product_id mismatch",
    );
  }
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetArchiveFundingRates",
    client.execute(&GetArchiveFundingRates::new(ArchiveProductsQuery::new(
      ThinVec::from_slice(&[fx.perp_id]),
    ))),
  ) {
    check_cond(
      failures,
      "GetArchiveFundingRates",
      resp.into_body().funding_rates().contains_key(&fx.perp_id),
      "funding_rates response missing requested perp product",
    );
  }
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetArchiveOraclePrices",
    client.execute(&GetArchiveOraclePrices::new(ArchiveProductsQuery::new(
      ThinVec::from_slice(&[fx.quote_spot_id, fx.perp_id]),
    ))),
  ) {
    check_cond(
      failures,
      "GetArchiveOraclePrices",
      !resp.into_body().prices().is_empty(),
      "oracle_price list must not be empty",
    );
  }
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetArchivePerpPrices",
    client.execute(&GetArchivePerpPrices::new(ArchiveProductsQuery::new(
      ThinVec::from_slice(&[fx.perp_id]),
    ))),
  ) {
    check_cond(
      failures,
      "GetArchivePerpPrices",
      resp.into_body().perp_prices().contains_key(&fx.perp_id),
      "perp_prices response missing requested perp product",
    );
  }
  pace();

  let _ = run_call(
    failures,
    "GetArchiveMarketSnapshots",
    client.execute(&GetArchiveMarketSnapshots::new(
      MarketSnapshotsQuery::new(ArchiveSnapshotsQuery::new(3600).with_count(2))
        .with_product_ids(ThinVec::from_slice(&[fx.quote_spot_id, fx.perp_id])),
    )),
  );
  pace();

  let _ = run_call(
    failures,
    "GetArchiveNlpSnapshots",
    client.execute(&GetArchiveNlpSnapshots::new(
      ArchiveSnapshotsQuery::new(3600).with_count(2),
    )),
  );
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetArchivePortfolio",
    client.execute(&GetArchivePortfolio::new(ArchiveSubaccountQuery::new(
      fx.active_subaccount,
    ))),
  ) {
    check_cond(
      failures,
      "GetArchivePortfolio",
      !resp.into_body().periods().is_empty(),
      "portfolio response must include at least one timeframe",
    );
  }
  pace();

  let _ = run_call(
    failures,
    "GetArchiveIsolatedSubaccounts",
    client.execute(&GetArchiveIsolatedSubaccounts::new(
      ArchiveSubaccountQuery::new(fx.active_subaccount),
    )),
  );
  pace();

  if let Some(resp) = run_call(
    failures,
    "GetArchiveQuotePrice",
    client.execute(&GetArchiveQuotePrice::new()),
  ) {
    check_cond(
      failures,
      "GetArchiveQuotePrice",
      resp.into_body().price_x18().is_positive(),
      "quote_price must be positive",
    );
  }
  pace();

  let _ = run_call(
    failures,
    "GetArchiveSequencerBacklog",
    client.execute(&GetArchiveSequencerBacklog::new()),
  );
  pace();
}

fn tier0_rewards_and_trigger_reads(
  client: &UreqHttpClient,
  fx: &LiveFixtures,
  failures: &mut Vec<String>,
) {
  let _ = run_call(
    failures,
    "GetRewardsSummary",
    client.execute(&GetRewardsSummary::new(fx.rewards_wallet)),
  );
  pace();

  let _ = run_call(
    failures,
    "GetXStocksMetadata",
    client.execute(&GetXStocksMetadata::new()),
  );
  pace();

  let _ = run_call(
    failures,
    "ListTwapExecutions",
    client.execute(&ListTwapExecutions::new(ListTwapExecutionsQuery::new(
      fx.recent_digest,
    ))),
  );
  pace();
}

/// Verifies asynchronous `ReqwestHttpClient` end-to-end across all five Nado HTTP services
/// (Gateway v1 + Edge, Gateway v2, Archive v2, Archive v1, Rewards v1, Trigger v1), exercising the
/// default `Accept-Encoding: deflate` WAF compatibility header.
fn tier0_reqwest_async_reads(env: Environment, fx: &LiveFixtures, failures: &mut Vec<String>) {
  let rt = tokio::runtime::Builder::new_current_thread()
    .enable_all()
    .build()
    .expect("tokio current-thread runtime");
  let client = live_async_client(env);

  rt.block_on(async {
    let _ = run_call(
      failures,
      "reqwest GetStatus",
      client.execute(&GetStatus::new()).await,
    );
    tokio::time::sleep(Duration::from_millis(300)).await;

    if let Some(resp) = run_call(
      failures,
      "reqwest EdgeQuery(GetContracts)",
      client.execute(&EdgeQuery::new(GetContracts::new())).await,
    ) {
      check_cond(
        failures,
        "reqwest EdgeQuery(GetContracts)",
        resp.into_body().chain_id() == env.chain_id(),
        "reqwest edge contracts chain_id mismatch",
      );
    }
    tokio::time::sleep(Duration::from_millis(300)).await;

    let _ = run_call(
      failures,
      "reqwest GetV2Assets",
      client.execute(&GetV2Assets::new()).await,
    );
    tokio::time::sleep(Duration::from_millis(300)).await;

    let _ = run_call(
      failures,
      "reqwest GetV2Contracts",
      client.execute(&GetV2Contracts::new()).await,
    );
    tokio::time::sleep(Duration::from_millis(300)).await;

    let _ = run_call(
      failures,
      "reqwest GetArchiveQuotePrice",
      client.execute(&GetArchiveQuotePrice::new()).await,
    );
    tokio::time::sleep(Duration::from_millis(300)).await;

    let _ = run_call(
      failures,
      "reqwest GetXStocksMetadata",
      client.execute(&GetXStocksMetadata::new()).await,
    );
    tokio::time::sleep(Duration::from_millis(300)).await;

    let _ = run_call(
      failures,
      "reqwest GetRewardsSummary",
      client
        .execute(&GetRewardsSummary::new(fx.rewards_wallet))
        .await,
    );
    tokio::time::sleep(Duration::from_millis(300)).await;

    let _ = run_call(
      failures,
      "reqwest ListTwapExecutions",
      client
        .execute(&ListTwapExecutions::new(ListTwapExecutionsQuery::new(
          fx.recent_digest,
        )))
        .await,
    );
  });
}

#[test]
#[ignore = "hits live Nado public REST endpoints"]
fn tier0_public_rest_strict_serde() {
  let env = target_environment();
  let client = live_sync_client(env);
  let mut failures = Vec::new();

  let fx = discover_live_fixtures(env, &client, &mut failures);
  tier0_gateway_v1_reads(env, &client, &fx, &mut failures);
  tier0_v2_reads(&client, &fx, &mut failures);
  tier0_archive_v1_reads(&client, &fx, &mut failures);
  tier0_rewards_and_trigger_reads(&client, &fx, &mut failures);
  tier0_reqwest_async_reads(env, &fx, &mut failures);

  finish_live_failures(
    &format!("tier0_public_rest_strict_serde ({env})"),
    &failures,
  );
}

#[test]
#[ignore = "hits live Nado public WebSocket endpoints"]
fn tier0_public_ws_sync_strict_serde() {
  let env = target_environment();
  let mut failures = Vec::new();
  let read_timeout = Some(Duration::from_secs(10));

  // 1. Gateway Execution WS v1 (`/gateway/v1/ws`): sequential strict-serde round-trips.
  let v1_opts = WsClientOptions::official(env)
    .with_gateway_config(WsGatewayConfig::new().with_version(GatewayWsVersion::V1));
  match TungsteniteGatewayWsClient::connect_default(&v1_opts) {
    Ok(mut ws) => {
      if let Err(err) = ws.send_query(GatewayQuery::Status) {
        record_failure(&mut failures, "sync ws v1 send Status", format!("{err:?}"));
      } else {
        match ws.next_response::<SequencerStatus>(read_timeout) {
          Ok(Some(resp)) => {
            if let Err(err) = resp.into_data() {
              record_failure(&mut failures, "sync ws v1 Status body", format!("{err:?}"));
            }
          }
          Ok(None) => record_failure(&mut failures, "sync ws v1 Status", "timed out"),
          Err(err) => record_failure(&mut failures, "sync ws v1 Status read", format!("{err:?}")),
        }
      }
      if let Err(err) = ws.send_query(GatewayQuery::Contracts) {
        record_failure(
          &mut failures,
          "sync ws v1 send Contracts",
          format!("{err:?}"),
        );
      } else {
        match ws.next_response::<Contracts>(read_timeout) {
          Ok(Some(resp)) => match resp.into_data() {
            Ok(contracts) => check_cond(
              &mut failures,
              "sync ws v1 Contracts",
              contracts.chain_id() == env.chain_id(),
              "chain_id mismatch",
            ),
            Err(err) => record_failure(
              &mut failures,
              "sync ws v1 Contracts body",
              format!("{err:?}"),
            ),
          },
          Ok(None) => record_failure(&mut failures, "sync ws v1 Contracts", "timed out"),
          Err(err) => {
            record_failure(
              &mut failures,
              "sync ws v1 Contracts read",
              format!("{err:?}"),
            );
          }
        }
      }
      let _ = ws.close();
    }
    Err(err) => record_failure(&mut failures, "sync ws v1 connect", format!("{err:?}")),
  }

  // 2. Gateway Execution WS v2 (`/gateway/ws/v2`): concurrent pipelined strict-serde round-trips.
  let v2_opts = WsClientOptions::official(env)
    .with_gateway_config(WsGatewayConfig::new().with_version(GatewayWsVersion::V2));
  match TungsteniteGatewayWsClient::connect_default(&v2_opts) {
    Ok(mut ws) => {
      if let Err(err) = ws.send_query(GatewayQuery::Status) {
        record_failure(&mut failures, "sync ws v2 send Status", format!("{err:?}"));
      } else {
        match ws.next_response::<SequencerStatus>(read_timeout) {
          Ok(Some(resp)) => {
            if let Err(err) = resp.into_data() {
              record_failure(&mut failures, "sync ws v2 Status body", format!("{err:?}"));
            }
          }
          Ok(None) => record_failure(&mut failures, "sync ws v2 Status", "timed out"),
          Err(err) => record_failure(&mut failures, "sync ws v2 Status read", format!("{err:?}")),
        }
      }

      // Pipeline two Contracts queries simultaneously to exercise WS v2 concurrent in-flight tracking.
      if let Err(err) = ws.send_query(GatewayQuery::Contracts) {
        record_failure(&mut failures, "sync ws v2 pipeline #1", format!("{err:?}"));
      }
      if let Err(err) = ws.send_query(GatewayQuery::Contracts) {
        record_failure(&mut failures, "sync ws v2 pipeline #2", format!("{err:?}"));
      }
      check_cond(
        &mut failures,
        "sync ws v2 pipeline",
        ws.session().in_flight_count() == 2,
        "expected 2 concurrent in-flight WS v2 queries",
      );
      for idx in 1..=2 {
        match ws.next_response::<Contracts>(read_timeout) {
          Ok(Some(resp)) => match resp.into_data() {
            Ok(contracts) => check_cond(
              &mut failures,
              "sync ws v2 pipeline Contracts",
              contracts.chain_id() == env.chain_id(),
              "chain_id mismatch",
            ),
            Err(err) => record_failure(
              &mut failures,
              &format!("sync ws v2 pipeline #{idx} body"),
              format!("{err:?}"),
            ),
          },
          Ok(None) => record_failure(
            &mut failures,
            &format!("sync ws v2 pipeline #{idx}"),
            "timed out",
          ),
          Err(err) => record_failure(
            &mut failures,
            &format!("sync ws v2 pipeline #{idx} read"),
            format!("{err:?}"),
          ),
        }
      }
      check_cond(
        &mut failures,
        "sync ws v2 pipeline drain",
        ws.session().in_flight_count() == 0,
        "expected in_flight_count == 0 after reading both pipelined responses",
      );
      let _ = ws.close();
    }
    Err(err) => record_failure(&mut failures, "sync ws v2 connect", format!("{err:?}")),
  }

  // 3. Subscriptions WS (`/gateway/v1/subscribe`): verify live HTTP 403 refusal when
  //    `permessage-deflate` is omitted, and HTTP 101 upgrade + subscribe send when negotiated.
  //    Note: Nado sets `rsv1 = 1` on compressed server push frames; `tungstenite` does not
  //    implement RFC 7692 payload decompression, so frame-level `WsAck` / `WsEvent` strict-serde
  //    decoding is covered in `nadocurl-types/tests/live_fixtures.rs`.
  let no_deflate_opts = WsClientOptions::official(env)
    .with_subscription_config(WsSubscriptionConfig::new().with_require_permessage_deflate(false));
  match TungsteniteWsClient::connect_default(&no_deflate_opts) {
    Ok(mut ws) => {
      let _ = ws.close();
      record_failure(
        &mut failures,
        "sync subscribe without deflate",
        "expected HTTP 403 refusal when permessage-deflate is omitted",
      );
    }
    Err(err) => {
      let msg = format!("{err:?}");
      check_cond(
        &mut failures,
        "sync subscribe without deflate",
        msg.contains("403"),
        &format!("expected HTTP 403 rejection, got: {msg}"),
      );
    }
  }

  let sub_opts = WsClientOptions::official(env);
  match TungsteniteWsClient::connect_default(&sub_opts) {
    Ok(mut ws) => {
      if let Err(err) = ws.subscribe(WsStreamSpec::BestBidOffer(WsProductStream::new(
        ProductId::new(2),
      ))) {
        record_failure(&mut failures, "sync subscribe send BBO", format!("{err:?}"));
      }
      let _ = ws.close();
    }
    Err(err) => record_failure(&mut failures, "sync subscribe connect", format!("{err:?}")),
  }

  finish_live_failures(
    &format!("tier0_public_ws_sync_strict_serde ({env})"),
    &failures,
  );
}

#[test]
#[ignore = "hits live Nado public WebSocket endpoints"]
fn tier0_public_ws_async_strict_serde() {
  let env = target_environment();
  let mut failures = Vec::new();
  let rt = tokio::runtime::Builder::new_current_thread()
    .enable_all()
    .build()
    .expect("tokio current-thread runtime");

  rt.block_on(async {
    let io_timeout = Duration::from_secs(10);

    // 1. Async Gateway Execution WS v1 (`/gateway/v1/ws`).
    let v1_opts = WsClientOptions::official(env)
      .with_gateway_config(WsGatewayConfig::new().with_version(GatewayWsVersion::V1));
    match tokio::time::timeout(
      io_timeout,
      TokioTungsteniteGatewayWsClient::connect_default(&v1_opts),
    )
    .await
    {
      Ok(Ok(mut ws)) => {
        if let Err(err) = ws.send_query(GatewayQuery::Status).await {
          record_failure(&mut failures, "async ws v1 send Status", format!("{err:?}"));
        } else {
          match tokio::time::timeout(io_timeout, ws.next_response::<SequencerStatus>()).await {
            Ok(Ok(resp)) => {
              if let Err(err) = resp.into_data() {
                record_failure(&mut failures, "async ws v1 Status body", format!("{err:?}"));
              }
            }
            Ok(Err(err)) => {
              record_failure(&mut failures, "async ws v1 Status read", format!("{err:?}"));
            }
            Err(_) => record_failure(&mut failures, "async ws v1 Status", "timed out"),
          }
        }
        if let Err(err) = ws.send_query(GatewayQuery::Contracts).await {
          record_failure(
            &mut failures,
            "async ws v1 send Contracts",
            format!("{err:?}"),
          );
        } else {
          match tokio::time::timeout(io_timeout, ws.next_response::<Contracts>()).await {
            Ok(Ok(resp)) => match resp.into_data() {
              Ok(contracts) => check_cond(
                &mut failures,
                "async ws v1 Contracts",
                contracts.chain_id() == env.chain_id(),
                "chain_id mismatch",
              ),
              Err(err) => {
                record_failure(
                  &mut failures,
                  "async ws v1 Contracts body",
                  format!("{err:?}"),
                );
              }
            },
            Ok(Err(err)) => {
              record_failure(
                &mut failures,
                "async ws v1 Contracts read",
                format!("{err:?}"),
              );
            }
            Err(_) => record_failure(&mut failures, "async ws v1 Contracts", "timed out"),
          }
        }
        let _ = ws.close().await;
      }
      Ok(Err(err)) => record_failure(&mut failures, "async ws v1 connect", format!("{err:?}")),
      Err(_) => record_failure(&mut failures, "async ws v1 connect", "timed out"),
    }

    // 2. Async Gateway Execution WS v2 (`/gateway/ws/v2`): concurrent pipelined queries.
    let v2_opts = WsClientOptions::official(env)
      .with_gateway_config(WsGatewayConfig::new().with_version(GatewayWsVersion::V2));
    match tokio::time::timeout(
      io_timeout,
      TokioTungsteniteGatewayWsClient::connect_default(&v2_opts),
    )
    .await
    {
      Ok(Ok(mut ws)) => {
        if let Err(err) = ws.send_query(GatewayQuery::Contracts).await {
          record_failure(&mut failures, "async ws v2 pipeline #1", format!("{err:?}"));
        }
        if let Err(err) = ws.send_query(GatewayQuery::Contracts).await {
          record_failure(&mut failures, "async ws v2 pipeline #2", format!("{err:?}"));
        }
        check_cond(
          &mut failures,
          "async ws v2 pipeline",
          ws.session().in_flight_count() == 2,
          "expected 2 concurrent in-flight WS v2 queries",
        );
        for idx in 1..=2 {
          match tokio::time::timeout(io_timeout, ws.next_response::<Contracts>()).await {
            Ok(Ok(resp)) => match resp.into_data() {
              Ok(contracts) => check_cond(
                &mut failures,
                "async ws v2 pipeline Contracts",
                contracts.chain_id() == env.chain_id(),
                "chain_id mismatch",
              ),
              Err(err) => record_failure(
                &mut failures,
                &format!("async ws v2 pipeline #{idx} body"),
                format!("{err:?}"),
              ),
            },
            Ok(Err(err)) => record_failure(
              &mut failures,
              &format!("async ws v2 pipeline #{idx} read"),
              format!("{err:?}"),
            ),
            Err(_) => record_failure(
              &mut failures,
              &format!("async ws v2 pipeline #{idx}"),
              "timed out",
            ),
          }
        }
        check_cond(
          &mut failures,
          "async ws v2 pipeline drain",
          ws.session().in_flight_count() == 0,
          "expected in_flight_count == 0 after draining pipelined responses",
        );
        let _ = ws.close().await;
      }
      Ok(Err(err)) => record_failure(&mut failures, "async ws v2 connect", format!("{err:?}")),
      Err(_) => record_failure(&mut failures, "async ws v2 connect", "timed out"),
    }

    // 3. Async Subscriptions WS (`/gateway/v1/subscribe`): HTTP 403 refusal without deflate and
    //    HTTP 101 upgrade + subscribe send with deflate.
    let no_deflate_opts = WsClientOptions::official(env)
      .with_subscription_config(WsSubscriptionConfig::new().with_require_permessage_deflate(false));
    match tokio::time::timeout(
      io_timeout,
      TokioTungsteniteWsClient::connect_default(&no_deflate_opts),
    )
    .await
    {
      Ok(Ok(mut ws)) => {
        let _ = ws.close().await;
        record_failure(
          &mut failures,
          "async subscribe without deflate",
          "expected HTTP 403 refusal when permessage-deflate is omitted",
        );
      }
      Ok(Err(err)) => {
        let msg = format!("{err:?}");
        check_cond(
          &mut failures,
          "async subscribe without deflate",
          msg.contains("403"),
          &format!("expected HTTP 403 rejection, got: {msg}"),
        );
      }
      Err(_) => record_failure(
        &mut failures,
        "async subscribe without deflate",
        "timed out",
      ),
    }

    let sub_opts = WsClientOptions::official(env);
    match tokio::time::timeout(
      io_timeout,
      TokioTungsteniteWsClient::connect_default(&sub_opts),
    )
    .await
    {
      Ok(Ok(mut ws)) => {
        if let Err(err) = ws
          .subscribe(WsStreamSpec::BestBidOffer(WsProductStream::new(
            ProductId::new(2),
          )))
          .await
        {
          record_failure(
            &mut failures,
            "async subscribe send BBO",
            format!("{err:?}"),
          );
        }
        let _ = ws.close().await;
      }
      Ok(Err(err)) => record_failure(&mut failures, "async subscribe connect", format!("{err:?}")),
      Err(_) => record_failure(&mut failures, "async subscribe connect", "timed out"),
    }
  });

  finish_live_failures(
    &format!("tier0_public_ws_async_strict_serde ({env})"),
    &failures,
  );
}
