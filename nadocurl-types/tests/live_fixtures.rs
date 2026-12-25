//! Sanitized offline regression fixtures covering live Nado Mainnet and Testnet wire shapes
//! under both `serde` and `strict-serde`.

#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::collections::BTreeMap;

use nadocurl_types::{
  Decimal, EvmAddress, GatewayResponse, I128X18, OrderDigest, OrderNonce, OrderSide, ProductId,
  ProductType, Subaccount, Symbol, ThinVec, TimestampMs, TimestampSec, TradingStatus,
  archive::{
    ArchiveQuery, ArchiveSnapshotsQuery, EventsLimit, EventsQuery, EventsResponse, FundingRate,
    FundingRateHistory, HistoricalOrdersResponse, IsolatedSubaccountsResponse,
    MarketSnapshotsQuery, MarketSnapshotsResponse, MatchesResponse, NlpSnapshotsResponse,
    OraclePricesResponse, PerpPricesResponse, PortfolioPeriod, PortfolioResponse, SequencerBacklog,
  },
  gateway::{
    execute::{CancelOrdersExecute, Cancellation, GatewayExecute},
    query::{
      DynamicFeeQuote, DynamicFeeQuoteKind, DynamicFeeQuoteQuery, GatewayQuery, NlpLockedBalances,
      NlpPoolInfo, OrderSigners, OrdersQuery, SubaccountOrders, SymbolsData,
    },
    v2::{V2Asset, V2Contract, V2OrderBook, V2Ticker, V2Trade},
  },
  rewards::{
    LeaderboardRankType, LeaderboardSortOrder, NadoPointsQuery, PointsLeaderboardQuery,
    PointsLeaderboardResponse, QualificationStatus, RewardsQuery, RewardsSummary, XStockMetadata,
  },
  ws::{WsAck, WsGatewayRequest, WsMessage, WsStreamSpec, WsSubscriptionsList},
};

const TEST_OWNER_HEX: &str = "0x1111111111111111111111111111111111111111";
const TEST_SUBACCOUNT_HEX: &str =
  "0x111111111111111111111111111111111111111164656661756c740000000000";
const TEST_SUBACCOUNT_2_HEX: &str =
  "0x222222222222222222222222222222222222222264656661756c740000000000";
const NLP_POOL_SUBACCOUNT_HEX: &str =
  "0x0000000000000000000000000000000000000000000000000000000000000002";
const TEST_DIGEST_HEX: &str = "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TEST_SIG_HEX: &str = "0x11223344556677889900aabbccddeeff11223344556677889900aabbccddeeff11223344556677889900aabbccddeeff11223344556677889900aabbccddeeff1b";

#[test]
fn gateway_symbols_soft_reduce_only_and_not_tradable() {
  let raw = r#"{
    "status": "success",
    "request_type": "query_symbols",
    "data": {
      "symbols": {
        "BTC-PERP": {
          "type": "perp",
          "product_id": 2,
          "symbol": "BTC-PERP",
          "price_increment_x18": "1000000000000000000",
          "size_increment": "50000000000000",
          "min_size": "50000000000000",
          "maker_fee_rate_x18": "100000000000000",
          "taker_fee_rate_x18": "350000000000000",
          "long_weight_initial_x18": "975000000000000000",
          "long_weight_maintenance_x18": "987500000000000000",
          "max_open_interest_x18": "500000000000000000000000000",
          "trading_status": "live"
        },
        "XAU-PERP": {
          "type": "perp",
          "product_id": 48,
          "symbol": "XAU-PERP",
          "price_increment_x18": "100000000000000000",
          "size_increment": "1000000000000000",
          "min_size": "1000000000000000",
          "maker_fee_rate_x18": "100000000000000",
          "taker_fee_rate_x18": "350000000000000",
          "long_weight_initial_x18": "950000000000000000",
          "long_weight_maintenance_x18": "975000000000000000",
          "trading_status": "soft_reduce_only"
        },
        "AAPL-PERP": {
          "type": "perp",
          "product_id": 102,
          "symbol": "AAPL-PERP",
          "price_increment_x18": "10000000000000000",
          "size_increment": "10000000000000000",
          "min_size": "10000000000000000",
          "maker_fee_rate_x18": "100000000000000",
          "taker_fee_rate_x18": "350000000000000",
          "long_weight_initial_x18": "900000000000000000",
          "long_weight_maintenance_x18": "950000000000000000",
          "trading_status": "not_tradable"
        }
      }
    }
  }"#;

  let resp: GatewayResponse<SymbolsData> = serde_json::from_str(raw).unwrap();
  let data = resp.into_data().unwrap();
  assert_eq!(
    data
      .symbols()
      .get(&Symbol::from_static("BTC-PERP"))
      .unwrap()
      .trading_status(),
    &TradingStatus::Live
  );
  assert_eq!(
    data
      .symbols()
      .get(&Symbol::from_static("XAU-PERP"))
      .unwrap()
      .trading_status(),
    &TradingStatus::SoftReduceOnly
  );
  assert_eq!(
    data
      .symbols()
      .get(&Symbol::from_static("AAPL-PERP"))
      .unwrap()
      .trading_status(),
    &TradingStatus::NotTradable
  );
}

#[test]
fn gateway_orders_nlp_pool_open_orders_locked_balances_signers_and_dynamic_fee_quote() {
  // OrdersQuery always serializes product_ids even when empty.
  let sub = Subaccount::from_hex(TEST_SUBACCOUNT_HEX).unwrap();
  let query_json = serde_json::to_string(&GatewayQuery::Orders(OrdersQuery::new(sub))).unwrap();
  assert!(query_json.contains(r#""product_ids":[]"#));

  // SubaccountOrders returns nested product_orders with OpenOrder.id.
  let orders_raw = format!(
    r#"{{
      "status": "success",
      "request_type": "query_orders",
      "data": {{
        "sender": "{TEST_SUBACCOUNT_HEX}",
        "product_orders": [
          {{
            "product_id": 2,
            "orders": [
              {{
                "product_id": 2,
                "sender": "{TEST_SUBACCOUNT_HEX}",
                "price_x18": "49260000000000000000000",
                "amount": "5200000000000000",
                "expiration": "1798213363",
                "order_type": "post_only",
                "nonce": "1885563252061914699",
                "appendix": "1537",
                "unfilled_amount": "5200000000000000",
                "digest": "{TEST_DIGEST_HEX}",
                "placed_at": "1798213250",
                "id": 99
              }}
            ]
          }}
        ]
      }}
    }}"#
  );
  let orders_resp: GatewayResponse<SubaccountOrders> = serde_json::from_str(&orders_raw).unwrap();
  let orders = orders_resp.into_data().unwrap();
  assert_eq!(orders.product_orders().len(), 1);
  assert_eq!(orders.product_orders()[0].product_id(), ProductId::new(2));
  assert_eq!(orders.product_orders()[0].orders()[0].id(), Some(99));

  // NlpPoolInfo carries pool open_orders and SpotBalanceAmount with optional
  // last_cumulative_funding_x18.
  let nlp_raw = format!(
    r#"{{
      "status": "success",
      "request_type": "query_nlp_pool_info",
      "data": {{
        "nlp_pools": [
          {{
            "pool_id": 0,
            "subaccount": "{NLP_POOL_SUBACCOUNT_HEX}",
            "owner": "0x0000000000000000000000000000000000000000",
            "balance_weight_x18": "1000000000000000000",
            "open_orders": [
              {{
                "product_id": 2,
                "sender": "{NLP_POOL_SUBACCOUNT_HEX}",
                "price_x18": "49250000000000000000000",
                "amount": "10000000000000000",
                "expiration": "1798213363",
                "nonce": "1885563252061914700",
                "appendix": "1",
                "unfilled_amount": "10000000000000000",
                "digest": "{TEST_DIGEST_HEX}",
                "placed_at": "1798213250",
                "id": 42
              }}
            ],
            "subaccount_info": {{
              "subaccount": "{NLP_POOL_SUBACCOUNT_HEX}",
              "exists": true,
              "healths": [
                {{"assets": "1000000000000000000000", "liabilities": "0", "health": "1000000000000000000000"}},
                {{"assets": "1000000000000000000000", "liabilities": "0", "health": "1000000000000000000000"}},
                {{"assets": "1000000000000000000000", "liabilities": "0", "health": "1000000000000000000000"}}
              ],
              "health_contributions": [],
              "spot_count": 1,
              "perp_count": 0,
              "spot_balances": [
                {{
                  "product_id": 0,
                  "balance": {{
                    "amount": "1000000000000000000000",
                    "last_cumulative_funding_x18": "0"
                  }}
                }}
              ],
              "perp_balances": [],
              "spot_products": [],
              "perp_products": []
            }}
          }}
        ]
      }}
    }}"#
  );
  let nlp_resp: GatewayResponse<NlpPoolInfo> = serde_json::from_str(&nlp_raw).unwrap();
  let nlp = nlp_resp.into_data().unwrap();
  assert_eq!(nlp.nlp_pools()[0].open_orders().len(), 1);
  assert_eq!(nlp.nlp_pools()[0].open_orders()[0].id(), Some(42));
  assert_eq!(
    nlp.nlp_pools()[0].subaccount_info().spot_balances()[0]
      .balance()
      .last_cumulative_funding_x18(),
    Some(I128X18::ZERO)
  );

  // NlpLockedBalances uses nested SpotBalance structs.
  let locked_raw = r#"{
    "status": "success",
    "request_type": "query_nlp_locked_balances",
    "data": {
      "balance_locked": {"product_id": 11, "balance": {"amount": "500000000000000000"}},
      "balance_unlocked": {"product_id": 11, "balance": {"amount": "1500000000000000000"}},
      "locked_balances": [
        {
          "balance": {"product_id": 11, "balance": {"amount": "500000000000000000"}},
          "unlocked_at": "1798500000"
        }
      ]
    }
  }"#;
  let locked: NlpLockedBalances =
    serde_json::from_str::<GatewayResponse<NlpLockedBalances>>(locked_raw)
      .unwrap()
      .into_data()
      .unwrap();
  assert_eq!(locked.balance_locked().product_id(), ProductId::new(11));
  assert_eq!(locked.locked_balances().len(), 1);
  assert_eq!(
    locked.locked_balances()[0].balance().balance().amount(),
    I128X18::from_raw(500_000_000_000_000_000)
  );

  // OrderSigners is a string array of EVM addresses.
  let signers_raw = format!(
    r#"{{
      "status": "success",
      "request_type": "query_order_signers",
      "data": {{"order_signers": ["{TEST_OWNER_HEX}"]}}
    }}"#
  );
  let signers: OrderSigners = serde_json::from_str::<GatewayResponse<OrderSigners>>(&signers_raw)
    .unwrap()
    .into_data()
    .unwrap();
  assert_eq!(
    signers.order_signers(),
    &[EvmAddress::from_hex(TEST_OWNER_HEX).unwrap()]
  );

  // DynamicFeeQuote request + response schema.
  let dfq_query = DynamicFeeQuoteQuery::withdrawal(sub, ProductId::new(0));
  assert_eq!(dfq_query.kind(), DynamicFeeQuoteKind::Withdrawal);
  let dfq_json = serde_json::to_string(&GatewayQuery::DynamicFeeQuote(dfq_query)).unwrap();
  assert!(dfq_json.contains(r#""kind":"withdrawal""#));
  let dfq_raw = r#"{
    "status": "success",
    "request_type": "query_dynamic_fee_quote",
    "data": {
      "required_fee_x18": "0",
      "fee_cap_x18": "1000000000000000000",
      "pressure_x18": "0"
    }
  }"#;
  let dfq: DynamicFeeQuote = serde_json::from_str::<GatewayResponse<DynamicFeeQuote>>(dfq_raw)
    .unwrap()
    .into_data()
    .unwrap();
  assert_eq!(dfq.required_fee_x18(), I128X18::ZERO);
  assert_eq!(dfq.fee_cap_x18(), I128X18::ONE);
}

#[test]
fn v2_assets_orderbook_tickers_trades_contracts_numeric_floats() {
  let assets_raw = r#"[
    {
      "product_id": 0,
      "ticker_id": null,
      "market_type": null,
      "name": "USDT0",
      "symbol": "USDT0",
      "maker_fee": null,
      "taker_fee": null,
      "can_withdraw": true,
      "can_deposit": true
    },
    {
      "product_id": 2,
      "ticker_id": "BTC-PERP_USDT0",
      "market_type": "perp",
      "name": "Bitcoin Perp",
      "symbol": "BTC-PERP",
      "maker_fee": 0.0001,
      "taker_fee": 0.00035,
      "can_withdraw": false,
      "can_deposit": false
    }
  ]"#;
  let assets: Vec<V2Asset> = serde_json::from_str(assets_raw).unwrap();
  assert_eq!(assets.len(), 2);
  assert_eq!(assets[0].maker_fee(), None);
  assert_eq!(
    assets[1].taker_fee(),
    Some(Decimal::from_str_exact("0.00035").unwrap())
  );

  let book_raw = r#"{
    "product_id": 2,
    "ticker_id": "BTC-PERP_USDT0",
    "bids": [[49253.0, 0.1186], [49250.5, 3.12575]],
    "asks": [[49254.0, 7.0591]],
    "timestamp": 1798213255511
  }"#;
  let book: V2OrderBook = serde_json::from_str(book_raw).unwrap();
  assert_eq!(book.product_id(), Some(ProductId::new(2)));
  assert_eq!(book.timestamp(), TimestampMs::new(1_798_213_255_511));
  assert_eq!(book.bids()[0][0], Decimal::from(49_253));

  let tickers_raw = r#"{
    "BTC-PERP_USDT0": {
      "product_id": 2,
      "ticker_id": "BTC-PERP_USDT0",
      "base_currency": "BTC-PERP",
      "quote_currency": "USDT0",
      "last_price": 49254.25,
      "base_volume": 2158.52,
      "quote_volume": 106316280.123456,
      "price_change_percent_24h": -1.1292051511725312
    }
  }"#;
  let tickers: BTreeMap<Symbol, V2Ticker> = serde_json::from_str(tickers_raw).unwrap();
  let btc = tickers.get(&Symbol::from_static("BTC-PERP_USDT0")).unwrap();
  assert_eq!(btc.product_id(), Some(ProductId::new(2)));
  assert!(btc.price_change_percent_24h().is_negative());

  let trades_raw = r#"[
    {
      "product_id": 2,
      "ticker_id": "BTC-PERP_USDT0",
      "trade_id": 211318659,
      "price": 49243.75865,
      "base_filled": -0.0044,
      "quote_filled": 216.67253806,
      "timestamp": 1798213253,
      "trade_type": "sell"
    }
  ]"#;
  let trades: Vec<V2Trade> = serde_json::from_str(trades_raw).unwrap();
  assert_eq!(trades[0].product_id(), Some(ProductId::new(2)));
  assert_eq!(trades[0].timestamp(), TimestampSec::new(1_798_213_253));
  assert_eq!(trades[0].trade_type(), OrderSide::Sell);
  assert!(trades[0].base_filled().is_negative());

  let contracts_raw = r#"{
    "BTC-PERP_USDT0": {
      "product_id": 2,
      "ticker_id": "BTC-PERP_USDT0",
      "base_currency": "BTC-PERP",
      "quote_currency": "USDT0",
      "last_price": 49254.0,
      "base_volume": 2158.52,
      "quote_volume": 106316280.0,
      "product_type": "perpetual",
      "contract_price": 49255.0,
      "contract_price_currency": "USD",
      "open_interest": 386.234,
      "open_interest_usd": 19023956.0,
      "index_price": 49252.5,
      "mark_price": 49254.1,
      "funding_rate": 2.99999999999985e-4,
      "next_funding_rate_timestamp": 1798214400,
      "price_change_percent_24h": 0.42,
      "funding_interval_minutes": 60.0,
      "long_open_interest": 200.0,
      "long_open_interest_usd": 9850800.0,
      "short_open_interest": 186.234,
      "short_open_interest_usd": 9173156.0
    }
  }"#;
  let contracts: BTreeMap<Symbol, V2Contract> = serde_json::from_str(contracts_raw).unwrap();
  let btc_c = contracts
    .get(&Symbol::from_static("BTC-PERP_USDT0"))
    .unwrap();
  assert_eq!(btc_c.product_type(), ProductType::Perp);
  assert_eq!(btc_c.funding_interval_minutes(), Some(Decimal::from(60)));
  assert!(btc_c.long_open_interest().is_some());
  assert!(btc_c.short_open_interest_usd().is_some());
}

#[test]
fn archive_snapshots_prices_funding_backlog_and_isolated_subaccounts() {
  // FundingRate with premium_x18 and top-level map FundingRateHistory.
  let fr_raw = r#"{
    "product_id": 2,
    "funding_rate_x18": "123000000000000",
    "update_time": "1798213200",
    "premium_x18": "-45000000000000"
  }"#;
  let fr: FundingRate = serde_json::from_str(fr_raw).unwrap();
  assert_eq!(
    fr.premium_x18(),
    Some(I128X18::from_raw(-45_000_000_000_000))
  );

  let fr_map_raw =
    r#"{"2":{"product_id":2,"funding_rate_x18":"123000000000000","update_time":"1798213200"}}"#;
  let fr_map: FundingRateHistory = serde_json::from_str(fr_map_raw).unwrap();
  assert!(fr_map.funding_rates().contains_key(&ProductId::new(2)));

  let oracle_raw = r#"{"prices":[{"product_id":2,"oracle_price_x18":"49250000000000000000000","update_time":"1798213200"}]}"#;
  let oracle: OraclePricesResponse = serde_json::from_str(oracle_raw).unwrap();
  assert_eq!(oracle.prices().len(), 1);

  let perp_raw = r#"{"2":{"product_id":2,"index_price_x18":"49250000000000000000000","mark_price_x18":"49255000000000000000000","update_time":"1798213200"}}"#;
  let perp: PerpPricesResponse = serde_json::from_str(perp_raw).unwrap();
  assert!(perp.perp_prices().contains_key(&ProductId::new(2)));

  let iso_raw = format!(
    r#"{{"isolated_subaccounts":[{{"subaccount":"{TEST_SUBACCOUNT_2_HEX}","parent_subaccount":"{TEST_SUBACCOUNT_HEX}","product_id":2,"created_at":"1798000000"}}]}}"#
  );
  let iso: IsolatedSubaccountsResponse = serde_json::from_str(&iso_raw).unwrap();
  assert_eq!(iso.isolated_subaccounts().len(), 1);

  // ArchiveQuery::SequencerBacklog serializes as {"backlog":{}} and decodes extra fields.
  assert_eq!(
    serde_json::to_string(&ArchiveQuery::SequencerBacklog(nadocurl_types::Empty)).unwrap(),
    r#"{"backlog":{}}"#
  );
  let backlog_raw = r#"{
    "total_txs": "117130210",
    "total_submissions": "117129974",
    "backlog_size": "236",
    "updated_at": "1798215209",
    "backlog_eta_in_seconds": "99",
    "txs_per_second": "2.38"
  }"#;
  let backlog: SequencerBacklog = serde_json::from_str(backlog_raw).unwrap();
  assert_eq!(backlog.backlog_size(), 236);
  assert_eq!(
    backlog.txs_per_second(),
    Some(Decimal::from_str_exact("2.38").unwrap())
  );

  // NlpSnapshotsResponse uses cumulative_mint_quote / cumulative_burn_quote.
  let nlp_snap_raw = r#"{
    "snapshots": [
      {
        "submission_idx": "117126601",
        "timestamp": "1798213229",
        "cumulative_volume": "16368511780153863924042702938",
        "cumulative_trades": "13646130",
        "cumulative_mint_quote": "27656871627329906177868492",
        "cumulative_burn_quote": "22044557010203137353711561",
        "cumulative_pnl": "844753639073930504401683",
        "oracle_price_x18": "1134095103333111663",
        "depositors": "1365",
        "tvl": "6457068256200699328558614"
      }
    ]
  }"#;
  let nlp_snaps: NlpSnapshotsResponse = serde_json::from_str(nlp_snap_raw).unwrap();
  assert_eq!(nlp_snaps.snapshots()[0].depositors(), 1_365);

  // MarketSnapshotsQuery wraps interval and MarketSnapshot decodes int timestamp + all maps.
  let ms_q = ArchiveQuery::MarketSnapshots(
    MarketSnapshotsQuery::new(ArchiveSnapshotsQuery::new(3600).with_count(1))
      .with_product_ids(ThinVec::from_slice(&[ProductId::new(0), ProductId::new(2)])),
  );
  let ms_q_json = serde_json::to_string(&ms_q).unwrap();
  assert!(ms_q_json.contains(r#""market_snapshots":{"interval":"#));

  let ms_raw = r#"{
    "snapshots": [
      {
        "timestamp": 1798215211,
        "cumulative_users": 130965,
        "daily_active_users": 273,
        "cumulative_trades": {"2": 22780220, "0": 0},
        "cumulative_volumes": {"2": "60340098255657893297213334453", "0": "0"},
        "cumulative_trade_sizes": {"2": "816938168850000000000000", "0": "0"},
        "cumulative_taker_fees": {"2": "12710401494108689889085760", "0": "0"},
        "cumulative_sequencer_fees": {"2": "0", "0": "0"},
        "cumulative_maker_fees": {"2": "-4210945159532974562657975", "0": "0"},
        "cumulative_liquidation_amounts": {"0": "0", "2": "100284151328814896731305604"},
        "open_interests": {"2": "12545113981814999904844055"},
        "total_deposits": {"0": "29696357947242105580155804"},
        "total_borrows": {"0": "10708395861206370538235032"},
        "funding_rates": {"2": "0"},
        "deposit_rates": {"0": "0"},
        "borrow_rates": {"0": "0"},
        "cumulative_inflows": {"2": "0", "0": "317716598329392999999781698"},
        "cumulative_outflows": {"0": "-282040732981256354166846798", "2": "0"},
        "oracle_prices": {"0": "1000000000000000000", "2": "49408049999999999625235"},
        "tvl": "36965544811235243661308293"
      }
    ]
  }"#;
  let ms: MarketSnapshotsResponse = serde_json::from_str(ms_raw).unwrap();
  assert_eq!(
    ms.snapshots()[0].timestamp(),
    TimestampSec::new(1_798_215_211)
  );
  assert_eq!(
    ms.snapshots()[0]
      .cumulative_trades()
      .get(&ProductId::new(2)),
    Some(&22_780_220)
  );
}

#[test]
fn archive_orders_matches_events_and_portfolio() {
  let orders_raw = format!(
    r#"{{
      "orders": [
        {{
          "digest": "{TEST_DIGEST_HEX}",
          "subaccount": "{TEST_SUBACCOUNT_HEX}",
          "product_id": 2,
          "submission_idx": "117126559",
          "last_fill_submission_idx": "117126560",
          "amount": "62100000000000000",
          "price_x18": "49260000000000000000000",
          "base_filled": "62100000000000000",
          "quote_filled": "-3059504925738860829124",
          "fee": "458925738860829124",
          "realized_pnl": "0",
          "expiration": "18446744073709551615",
          "nonce": "1885563199004349932",
          "appendix": "513",
          "isolated": false,
          "closed_amount": "0",
          "builder_fee": "0",
          "closed_net_entry": "0",
          "closed_margin": null,
          "first_fill_timestamp": "1798213240",
          "last_fill_timestamp": "1798213241",
          "pre_balance": {{
            "base": {{"perp": {{"product_id": 2, "balance": {{"amount": "0", "v_quote_balance": "0", "last_cumulative_funding_x18": "0"}}}}}},
            "quote": {{"spot": {{"product_id": 0, "balance": {{"amount": "5000000000000000000000"}}}}}}
          }},
          "post_balance": {{
            "base": {{"perp": {{"product_id": 2, "balance": {{"amount": "62100000000000000", "v_quote_balance": "-3059504925738860829124", "last_cumulative_funding_x18": "0"}}}}}}
          }},
          "is_otc": false
        }}
      ]
    }}"#
  );
  let hist_orders: HistoricalOrdersResponse = serde_json::from_str(&orders_raw).unwrap();
  assert_eq!(
    hist_orders.orders()[0].last_fill_submission_idx(),
    Some(117_126_560)
  );
  assert_eq!(hist_orders.orders()[0].is_otc(), Some(false));

  let matches_raw = format!(
    r#"{{
      "matches": [
        {{
          "digest": "{TEST_DIGEST_HEX}",
          "order": {{
            "sender": "{TEST_SUBACCOUNT_HEX}",
            "priceX18": "49260000000000000000000",
            "amount": "62100000000000000",
            "expiration": "18446744073709551615",
            "nonce": "1885563199004349932",
            "appendix": "513"
          }},
          "base_filled": "37350000000000000",
          "quote_filled": "-1840137020553082962444",
          "fee": "276020553082962444",
          "sequencer_fee": "0",
          "cumulative_fee": "458925738860829124",
          "cumulative_base_filled": "62100000000000000",
          "cumulative_quote_filled": "-3059504925738860829124",
          "submission_idx": "117126559",
          "realized_pnl": "0",
          "builder_fee": "0",
          "isolated": false,
          "pre_balance": {{
            "base": {{"perp": {{"product_id": 2, "balance": {{"amount": "0", "v_quote_balance": "0", "last_cumulative_funding_x18": "0"}}}}}},
            "quote": {{"spot": {{"product_id": 0, "balance": {{"amount": "5000000000000000000000"}}}}}}
          }},
          "post_balance": {{
            "base": {{"perp": {{"product_id": 2, "balance": {{"amount": "37350000000000000", "v_quote_balance": "-1840137020553082962444", "last_cumulative_funding_x18": "0"}}}}}}
          }},
          "net_entry_unrealized": "1840137020553082962444",
          "net_entry_cumulative": "1840137020553082962444",
          "is_taker": true,
          "closed_amount": "0",
          "closed_net_entry": "0",
          "margin": null,
          "is_otc": false
        }}
      ],
      "txs": [
        {{
          "submission_idx": "117126559",
          "timestamp": "1798213240",
          "tx": {{"match_orders": {{"product_id": 2}}}}
        }}
      ]
    }}"#
  );
  let matches: MatchesResponse = serde_json::from_str(&matches_raw).unwrap();
  assert_eq!(matches.matches()[0].is_taker(), Some(true));
  assert_eq!(matches.txs()[0].tx().unwrap().tx_type(), "match_orders");

  // EventsQuery serializes tagged EventsLimit::Raw and EventsResponse decodes ArchiveProduct.
  let ev_q = ArchiveQuery::Events(EventsQuery::new().with_limit(EventsLimit::Raw(2)));
  assert!(
    serde_json::to_string(&ev_q)
      .unwrap()
      .contains(r#""limit":{"raw":2}"#)
  );

  let events_raw = format!(
    r#"{{
      "events": [
        {{
          "subaccount": "{TEST_SUBACCOUNT_HEX}",
          "product_id": 2,
          "submission_idx": "117130215",
          "event_type": "match_orders",
          "isolated": false,
          "isolated_product_id": null,
          "pre_balance": {{"perp": {{"product_id": 2, "balance": {{"amount": "73450000000000000", "v_quote_balance": "-3600000000000000000000", "last_cumulative_funding_x18": "0"}}}}}},
          "post_balance": {{"perp": {{"product_id": 2, "balance": {{"amount": "108750000000000000", "v_quote_balance": "-5371597500000000000000", "last_cumulative_funding_x18": "0"}}}}}},
          "product": {{
            "perp": {{
              "product_id": 2,
              "oracle_price_x18": "49408050000000000000000",
              "risk": {{
                "long_weight_initial_x18": "975000000000000000",
                "short_weight_initial_x18": "1025000000000000000",
                "long_weight_maintenance_x18": "987500000000000000",
                "short_weight_maintenance_x18": "1012500000000000000",
                "price_x18": "49408050000000000000000"
              }},
              "state": {{
                "cumulative_funding_long_x18": "100",
                "cumulative_funding_short_x18": "100",
                "available_settle": "0",
                "open_interest": "100000000000000000000"
              }},
              "book_info": {{
                "size_increment": "50000000000000",
                "price_increment_x18": "1000000000000000000",
                "min_size": "50000000000000",
                "collected_fees": "0"
              }}
            }}
          }},
          "net_interest_unrealized": "0",
          "net_interest_cumulative": "0",
          "net_funding_unrealized": "0",
          "net_funding_cumulative": "-4030241744372303471",
          "net_entry_unrealized": "5371597500000000000000",
          "net_entry_cumulative": "5379842064911760287080",
          "quote_volume_cumulative": "590698276581076260689976",
          "cumulative_trade_count": "174"
        }}
      ],
      "txs": [
        {{
          "submission_idx": "117130215",
          "timestamp": "1798215200",
          "tx": {{"match_orders": {{}}}}
        }}
      ]
    }}"#
  );
  let events: EventsResponse = serde_json::from_str(&events_raw).unwrap();
  assert_eq!(events.events()[0].cumulative_trade_count(), Some(174));
  assert!(events.events()[0].product().unwrap().is_perp());

  let portfolio_raw = r#"[
    [
      "day",
      {
        "accountValueHistory": [["1798124400", "42113.16120181993"]],
        "pnlHistory": [["1798124400", "125.5"]],
        "volumeHistory": [["1798124400", "100000.0"]],
        "tradeSizeHistory": [["1798124400", "2.0"]],
        "marketCountHistory": [["1798124400", "2"]]
      }
    ],
    [
      "perpAllTime",
      {
        "accountValueHistory": [],
        "pnlHistory": [],
        "volumeHistory": [],
        "tradeSizeHistory": [],
        "marketCountHistory": []
      }
    ]
  ]"#;
  let portfolio: PortfolioResponse = serde_json::from_str(portfolio_raw).unwrap();
  assert_eq!(portfolio.periods().len(), 2);
  assert_eq!(portfolio.periods()[0].period(), &PortfolioPeriod::Day);
  assert_eq!(
    portfolio.periods()[0].timeframe().market_count_history()[0].count(),
    2
  );
  assert_eq!(
    portfolio.periods()[1].period(),
    &PortfolioPeriod::PerpAllTime
  );
}

#[test]
fn rewards_nado_points_leaderboard_and_xstocks() {
  let owner = EvmAddress::from_hex(TEST_OWNER_HEX).unwrap();
  let np_req =
    serde_json::to_string(&RewardsQuery::NadoPoints(NadoPointsQuery::new(owner))).unwrap();
  assert!(np_req.contains(r#""nado_points":{"address":"#));

  let lb_req = serde_json::to_string(&RewardsQuery::Leaderboard(
    PointsLeaderboardQuery::new(1)
      .with_rank_type(LeaderboardRankType::Roi)
      .with_limit(5)
      .with_order(LeaderboardSortOrder::Desc),
  ))
  .unwrap();
  assert!(lb_req.contains(r#""leaderboard":{"contest_id":1"#));

  let summary_raw = r#"{
    "points_per_epoch": [
      {
        "epoch": 1,
        "description": "Private Alpha",
        "start_time": "1763650800",
        "end_time": "1768525200",
        "total_points": "6926931052790700000000000",
        "points": "0",
        "rank": 0,
        "tier": 1
      }
    ],
    "all_time_points": {
      "points": "126995616281732700000",
      "rank": 10283,
      "tier": 3
    }
  }"#;
  let summary: RewardsSummary = serde_json::from_str(summary_raw).unwrap();
  assert_eq!(summary.points_per_epoch().len(), 1);
  assert_eq!(summary.all_time_points().rank(), 10_283);

  let lb_raw = format!(
    r#"{{
      "positions": [
        {{
          "subaccount": "{TEST_SUBACCOUNT_HEX}",
          "contest_id": 1,
          "account_value": "7776.643134035864",
          "update_time": "1780322400",
          "tracks": {{
            "roi": {{"value": "6.750759391916802", "rank": "1", "qualification_status": "qualified"}},
            "volume": {{"value": "123456.78", "rank": "0", "qualification_status": "insufficient_account_value"}}
          }},
          "social_accounts": [
            {{
              "provider": "twitter",
              "provider_user_id": "1234567890",
              "username": "sample_trader",
              "display_name": "Sample Trader",
              "profile_image_url": "https://example.com/avatar.png"
            }}
          ]
        }}
      ]
    }}"#
  );
  let lb: PointsLeaderboardResponse = serde_json::from_str(&lb_raw).unwrap();
  assert_eq!(lb.positions().len(), 1);
  assert_eq!(
    lb.positions()[0]
      .tracks()
      .get(&LeaderboardRankType::Roi)
      .unwrap()
      .qualification_status(),
    &QualificationStatus::Qualified
  );
  assert_eq!(
    lb.positions()[0]
      .tracks()
      .get(&LeaderboardRankType::Volume)
      .unwrap()
      .qualification_status(),
    &QualificationStatus::InsufficientAccountValue
  );

  let xstocks_raw = format!(
    r#"[
      {{
        "marketId": "115",
        "marketType": null,
        "network": "prod",
        "tokens": [
          {{
            "address": "{TEST_OWNER_HEX}",
            "symbol": "wQQQx",
            "decimals": 18,
            "isXstock": true
          }}
        ],
        "createdAt": "2026-06-19T15:06:46Z"
      }}
    ]"#
  );
  let xstocks: Vec<XStockMetadata> = serde_json::from_str(&xstocks_raw).unwrap();
  assert_eq!(xstocks[0].market_id(), "115");
  assert!(xstocks[0].tokens()[0].is_xstock());
}

#[test]
fn ws_gateway_untagged_and_subscriptions_default_list_ack() {
  // Untagged Gateway WS query and correlated execute round-trips.
  let query_frame = WsGatewayRequest::query(GatewayQuery::Status);
  let query_json = serde_json::to_string(&query_frame).unwrap();
  assert_eq!(query_json, r#"{"type":"status"}"#);
  assert_eq!(
    serde_json::from_str::<WsGatewayRequest>(&query_json).unwrap(),
    query_frame
  );
  assert_eq!(query_frame.correlation_id(), None);

  let cancel = CancelOrdersExecute::new(
    Cancellation::new(
      Subaccount::from_hex(TEST_SUBACCOUNT_HEX).unwrap(),
      ThinVec::from_slice(&[ProductId::new(2)]),
      ThinVec::from_slice(&[OrderDigest::from_hex(TEST_DIGEST_HEX).unwrap()]),
      OrderNonce::new(1234),
    ),
    nadocurl_types::SignatureHex::from_static(TEST_SIG_HEX),
  )
  .with_id(77);
  let exec_frame = WsGatewayRequest::execute(GatewayExecute::CancelOrders(cancel));
  assert_eq!(exec_frame.correlation_id(), Some(77));
  let exec_json = serde_json::to_string(&exec_frame).unwrap();
  assert!(exec_json.contains(r#""cancel_orders""#));
  assert!(exec_json.contains(r#""id":77"#));
  assert_eq!(
    serde_json::from_str::<WsGatewayRequest>(&exec_json).unwrap(),
    exec_frame
  );

  // Subscriptions WS `method: "list"` ack returns array directly with `{"type":"default"}`.
  let ack_raw = r#"{
    "result": [
      {"type": "default"},
      {"type": "best_bid_offer", "product_id": 2}
    ],
    "id": 2
  }"#;
  let ack: WsAck = serde_json::from_str(ack_raw).unwrap();
  let list: &WsSubscriptionsList = ack.result().unwrap();
  assert_eq!(list.subscriptions().len(), 2);
  assert_eq!(list.subscriptions()[0], WsStreamSpec::Default);

  // Real-time push frames decode cleanly under strict-serde.
  let bbo_raw = r#"{
    "type": "best_bid_offer",
    "timestamp": "1798213255511000000",
    "product_id": 2,
    "bid_price": "49253000000000000000000",
    "bid_qty": "118600000000000000",
    "ask_price": "49254000000000000000000",
    "ask_qty": "7059100000000000000"
  }"#;
  let msg: WsMessage = serde_json::from_str(bbo_raw).unwrap();
  assert!(msg.is_event());
}
