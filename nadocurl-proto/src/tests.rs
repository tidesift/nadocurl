use core::time::Duration;

use nadocurl_types::{ChainId, EvmAddress};

use crate::{
  AuthRequirement, ClockOffsetTracker, EndpointService, EndpointTier, EndpointUrlField,
  Environment, HttpMethod, NadoResponseHeaders, RateLimitBucket, VERSION,
  network::{
    EDGE_IP_RATE_LIMIT_PER_10S, EDGE_IP_RATE_LIMIT_PER_MIN, EIP712_DOMAIN_NAME,
    EIP712_DOMAIN_VERSION, MAINNET_CLEARINGHOUSE, MAINNET_PERP_ENGINE, MAINNET_QUERIER,
    MAINNET_SPOT_ENGINE, PERMESSAGE_DEFLATE_EXTENSION, SEC_WEBSOCKET_EXTENSIONS_HEADER,
    STANDARD_IP_RATE_LIMIT_PER_10S, STANDARD_IP_RATE_LIMIT_PER_MIN, WALLET_RATE_LIMIT_PER_10S,
    WALLET_RATE_LIMIT_PER_MIN,
  },
};

#[test]
fn core_network_constants_and_headers() {
  assert!(!VERSION.is_empty());
  assert_eq!(EIP712_DOMAIN_NAME, "Nado");
  assert_eq!(EIP712_DOMAIN_VERSION, "0.0.1");
  assert_eq!(Environment::Mainnet.chain_id(), ChainId::INK_MAINNET);
  assert_eq!(Environment::Testnet.chain_id(), ChainId::INK_SEPOLIA);
  assert_eq!(
    Environment::Mainnet.endpoint_addr(),
    EvmAddress::MAINNET_ENDPOINT
  );
  assert_eq!(
    Environment::Testnet.endpoint_addr(),
    EvmAddress::TESTNET_ENDPOINT
  );
  assert_eq!(
    Environment::from_chain_id(ChainId::INK_MAINNET),
    Some(Environment::Mainnet)
  );
  assert_eq!(
    Environment::from_chain_id(ChainId::INK_SEPOLIA),
    Some(Environment::Testnet)
  );
  assert_eq!(Environment::from_chain_id(ChainId::new(1)), None);

  assert_eq!(
    MAINNET_CLEARINGHOUSE,
    EvmAddress::from_hex("0xD218103918C19D0A10cf35300E4CfAfbD444c5fE").unwrap()
  );
  assert_eq!(
    MAINNET_SPOT_ENGINE,
    EvmAddress::from_hex("0xFcD94770B95fd9Cc67143132BB172EB17A0907fE").unwrap()
  );
  assert_eq!(
    MAINNET_PERP_ENGINE,
    EvmAddress::from_hex("0xF8599D58d1137fC56EcDd9C16ee139C8BDf96da1").unwrap()
  );
  assert_eq!(
    MAINNET_QUERIER,
    EvmAddress::from_hex("0x68798229F88251b31D534733D6C4098318c9dff8").unwrap()
  );

  assert!(EndpointService::SubscriptionsWs.is_websocket());
  assert!(EndpointService::SubscriptionsWs.requires_permessage_deflate());
  assert!(EndpointService::GatewayWsV2.is_websocket());
  assert!(!EndpointService::GatewayWsV2.requires_permessage_deflate());
  assert!(!EndpointService::GatewayV1.is_websocket());
  assert_eq!(
    EndpointService::GatewayV1.default_url(Environment::Mainnet, EndpointTier::Unified),
    "https://api.prod.nado.xyz/gateway/v1"
  );
  assert_eq!(
    EndpointService::SubscriptionsWs.default_url(Environment::Testnet, EndpointTier::Legacy),
    "wss://gateway.test.nado.xyz/v1/subscribe"
  );
  assert_eq!(
    EndpointService::ArchiveV1.default_url(Environment::Mainnet, EndpointTier::DirectTokyo),
    "https://direct-archive.prod.nado-backend.xyz/v1"
  );
  assert_eq!(SEC_WEBSOCKET_EXTENSIONS_HEADER, "Sec-WebSocket-Extensions");
  assert_eq!(PERMESSAGE_DEFLATE_EXTENSION, "permessage-deflate");

  assert_eq!(STANDARD_IP_RATE_LIMIT_PER_MIN, 2_400);
  assert_eq!(STANDARD_IP_RATE_LIMIT_PER_10S, 400);
  assert_eq!(EDGE_IP_RATE_LIMIT_PER_MIN, 12_000);
  assert_eq!(EDGE_IP_RATE_LIMIT_PER_10S, 2_000);
  assert_eq!(WALLET_RATE_LIMIT_PER_MIN, 600);
  assert_eq!(WALLET_RATE_LIMIT_PER_10S, 100);

  let headers = NadoResponseHeaders::parse([
    ("retry-after", "5"),
    ("X-RateLimit-Remaining", "350"),
    ("x-ratelimit-reset", "1797009500"),
  ]);
  assert_eq!(headers.retry_after(), Some(Duration::from_secs(5)));
  assert_eq!(headers.ratelimit_remaining(), Some(350));
  assert_eq!(headers.ratelimit_reset_secs(), Some(1_797_009_500));

  let mut clock = ClockOffsetTracker::new();
  assert_eq!(clock.adjust_from_server_time_ms(1_000, 1_250), 250);
  assert_eq!(clock.offset_ms(), 250);
  assert_eq!(clock.adjusted_timestamp_ms(2_000), 2_250);

  assert!(AuthRequirement::Eip712Signed.is_eip712_signed());
  assert!(HttpMethod::Post.is_post());
  assert!(RateLimitBucket::EdgeIp.is_edge_ip());
  assert!(EndpointUrlField::SubscriptionsWs.is_subscriptions_ws());
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::time::Duration;

  use nadocurl_types::{
    BuilderFeeDeciBps, BuilderId, ChainId, EvmAddress, I128X18, OrderAppendix, OrderDigest,
    OrderNonce, OrderType, ProductId, SignatureHex, Subaccount, ThinVec, TimestampMs, TimestampSec,
    U128X18, Utf8Bytes,
    gateway::execute::{
      AddOrderSigner, BurnNlp, Cancellation, CancellationProducts, DeleteOrderSigner, LinkSigner,
      LiquidateSubaccount, MintNlp, Order, TokenAmount, TransferQuote, TransferQuoteV2,
      WithdrawCollateral, WithdrawCollateralV2,
    },
    trigger::{DependencyUpdate, ListTriggerOrdersTx},
    ws::StreamAuthenticationTx,
  };

  use crate::{
    DualWindowBudget, Eip712Domain, Eip712PrimaryType, EndpointOptions, EndpointService,
    EndpointTier, EndpointUrlField, Endpoints, Environment, NadoResponseHeaders, NadoSignRequest,
    NadoSigner, RateLimitBucket, RateLimitTracker, SignerRole, SigningError, SlidingWindowConfig,
    WsHandshakeRequirement, sign_add_order_signer, sign_burn_nlp, sign_cancel_orders,
    sign_cancel_product_orders, sign_delete_order_signer, sign_link_signer,
    sign_liquidate_subaccount, sign_list_trigger_orders, sign_mint_nlp, sign_place_order,
    sign_stream_authentication, sign_transfer_quote, sign_transfer_quote_v2,
    sign_update_dependency, sign_withdraw_collateral, sign_withdraw_collateral_v2,
  };

  struct DummySigner {
    addr: EvmAddress,
    sig: &'static str,
  }

  impl NadoSigner for DummySigner {
    fn signer_address(&self) -> EvmAddress {
      self.addr
    }

    fn sign(&self, _request: &NadoSignRequest) -> Result<SignatureHex, SigningError> {
      Ok(SignatureHex::from_static(self.sig))
    }
  }

  const VALID_SIG: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

  #[test]
  fn endpoints_validation_tiers_and_ws_deflate_requirement() {
    let main = Endpoints::mainnet();
    assert_eq!(main.environment(), Environment::Mainnet);
    assert_eq!(main.tier(), EndpointTier::Unified);
    assert_eq!(
      main.resolve_url(EndpointService::GatewayV1, "/query"),
      "https://api.prod.nado.xyz/gateway/v1/query"
    );
    assert_eq!(
      main.resolve_url(EndpointService::ArchiveV1, ""),
      "https://api.prod.nado.xyz/archive/v1"
    );
    assert_eq!(
      main.base_url_for(EndpointService::SubscriptionsWs),
      "wss://api.prod.nado.xyz/gateway/v1/subscribe"
    );

    let sub_req = main.ws_handshake_requirement(EndpointService::SubscriptionsWs);
    assert!(sub_req.require_permessage_deflate());
    assert_eq!(
      sub_req.required_extension_header(),
      Some(("Sec-WebSocket-Extensions", "permessage-deflate"))
    );
    let gw_req = WsHandshakeRequirement::for_service(EndpointService::GatewayWsV2);
    assert!(!gw_req.require_permessage_deflate());
    assert_eq!(gw_req.required_extension_header(), None);

    let direct =
      Endpoints::for_environment_and_tier(Environment::Testnet, EndpointTier::DirectTokyo);
    assert_eq!(
      direct.base_url_for(EndpointService::GatewayV1),
      "https://direct-gateway.test.nado-backend.xyz/v1"
    );

    let custom = EndpointOptions::official(Environment::Testnet)
      .with_gateway_v1_url("https://proxy.example.com/nado/v1/")
      .resolve()
      .unwrap();
    assert_eq!(
      custom.resolve_url(EndpointService::GatewayV1, "/execute"),
      "https://proxy.example.com/nado/v1/execute"
    );

    let bad_scheme = EndpointOptions::official(Environment::Mainnet)
      .with_subscriptions_ws_url("https://api.prod.nado.xyz/gateway/v1/subscribe")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_scheme.field(), EndpointUrlField::SubscriptionsWs);

    let bad_query = EndpointOptions::official(Environment::Mainnet)
      .with_gateway_v1_url("https://api.prod.nado.xyz/gateway/v1?bad=1")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_query.field(), EndpointUrlField::GatewayV1);
  }

  #[test]
  fn dual_window_rate_limit_tracker_atomic_acquisition() {
    let mut budget = DualWindowBudget::new(
      SlidingWindowConfig::new(10, 10_000),
      SlidingWindowConfig::new(25, 60_000),
    );
    assert!(budget.try_acquire(0, 6).is_ok());
    assert_eq!(budget.remaining(0), 4);
    // Burst window has only 4 left; requesting 5 must fail WITHOUT mutating sustained window.
    let err = budget.try_acquire(1_000, 5).unwrap_err();
    assert_eq!(err, Duration::from_millis(9_000));
    assert_eq!(budget.remaining(1_000), 4);

    // After burst expires at 10_000 ms, sustained still has 19 left and burst has 10.
    assert_eq!(budget.remaining(10_000), 10);
    assert!(budget.try_acquire(10_000, 10).is_ok());
    assert!(budget.try_acquire(20_000, 9).is_ok());
    // Now sustained used 6 + 10 + 9 = 25 (full), even though burst resets at 30_000 ms!
    let wait = budget.try_acquire(30_000, 1).unwrap_err();
    assert_eq!(wait, Duration::from_millis(30_000));

    let mut tracker = RateLimitTracker::nado_default();
    assert_eq!(tracker.remaining(RateLimitBucket::StandardIp, 0), 400);
    assert_eq!(tracker.remaining(RateLimitBucket::EdgeIp, 0), 2_000);
    assert_eq!(tracker.remaining(RateLimitBucket::WalletExecute, 0), 100);
    let headers = NadoResponseHeaders::parse([("Retry-After", "3")]);
    tracker.sync_from_headers(RateLimitBucket::WalletExecute, 1_000, &headers);
    assert_eq!(
      tracker.retry_after(RateLimitBucket::WalletExecute, 1_000, 1),
      Some(Duration::from_secs(3))
    );
    assert_eq!(tracker.retry_after(RateLimitBucket::EdgeIp, 1_000, 1), None);
  }

  #[test]
  fn eip712_domains_and_zero_crypto_signing_seam() {
    let btc_domain = Eip712Domain::for_environment_order(Environment::Mainnet, ProductId::new(2));
    assert_eq!(btc_domain.name(), "Nado");
    assert_eq!(btc_domain.version(), "0.0.1");
    assert_eq!(btc_domain.chain_id(), ChainId::INK_MAINNET);
    assert_eq!(
      btc_domain.verifying_contract(),
      EvmAddress::from_hex("0x0000000000000000000000000000000000000002").unwrap()
    );
    assert!(Eip712PrimaryType::Order.uses_product_verifying_contract());
    assert!(!Eip712PrimaryType::Cancellation.uses_product_verifying_contract());

    let ep_domain = Eip712Domain::for_environment_endpoint(Environment::Testnet);
    assert_eq!(ep_domain.chain_id(), ChainId::INK_SEPOLIA);
    assert_eq!(ep_domain.verifying_contract(), EvmAddress::TESTNET_ENDPOINT);

    assert!(SignerRole::MainWallet.can_manage_signers());
    assert!(SignerRole::LinkedSigner.can_manage_collateral());
    assert!(!SignerRole::LinkedSigner.can_manage_signers());
    assert!(!SignerRole::OrderSigner.can_manage_collateral());
    assert!(SignerRole::OrderSigner.can_trade());

    let owner = EvmAddress::MAINNET_ENDPOINT;
    let sub = Subaccount::default_for(owner);
    let nonce = OrderNonce::try_pack(TimestampMs::new(1_797_009_460_121), 7).unwrap();
    let appendix = OrderAppendix::builder()
      .order_type(OrderType::PostOnly)
      .builder(BuilderId::new(42), BuilderFeeDeciBps::try_new(50).unwrap())
      .try_build()
      .unwrap();
    let order = Order::new(
      sub,
      I128X18::from_whole(46_851),
      I128X18::ONE,
      TimestampSec::new(4_294_967_295),
      nonce,
      appendix,
    );

    let signer = DummySigner {
      addr: owner,
      sig: VALID_SIG,
    };
    let placed = sign_place_order(&signer, ChainId::INK_MAINNET, ProductId::new(2), order).unwrap();
    assert_eq!(placed.product_id(), ProductId::new(2));
    assert!(placed.signature().is_standard_ecdsa());

    // Zero amount or bad appendix fails before signing.
    let zero_order = Order::new(
      sub,
      I128X18::from_whole(46_851),
      I128X18::ZERO,
      TimestampSec::new(4_294_967_295),
      nonce,
      appendix,
    );
    assert!(
      NadoSignRequest::for_order(ChainId::INK_MAINNET, ProductId::new(2), zero_order).is_err()
    );

    // Invalid signature returned by signer is rejected.
    let bad_signer = DummySigner {
      addr: owner,
      sig: "not-hex",
    };
    assert!(
      sign_place_order(&bad_signer, ChainId::INK_MAINNET, ProductId::new(2), order)
        .unwrap_err()
        .is_invalid_signature_hex()
    );

    // Exercise all non-order signing helpers.
    let digest = OrderDigest::new([0xAA; 32]);
    let cancel_tx = Cancellation::new(
      sub,
      ThinVec::from_slice(&[ProductId::new(2)]),
      ThinVec::from_slice(&[digest]),
      nonce,
    );
    assert!(sign_cancel_orders(&signer, ChainId::INK_MAINNET, owner, cancel_tx).is_ok());
    let cancel_prod =
      CancellationProducts::new(sub, ThinVec::from_slice(&[ProductId::new(2)]), nonce);
    assert!(sign_cancel_product_orders(&signer, ChainId::INK_MAINNET, owner, cancel_prod).is_ok());
    assert!(
      sign_withdraw_collateral(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        WithdrawCollateral::new(
          sub,
          ProductId::QUOTE,
          TokenAmount::from_raw(1_000_000_000_000_000_000),
          1
        ),
      )
      .is_ok()
    );
    assert!(
      sign_withdraw_collateral_v2(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        WithdrawCollateralV2::new(
          sub,
          ProductId::QUOTE,
          TokenAmount::from_raw(1_000_000_000_000_000_000),
          2,
          EvmAddress::ZERO,
        ),
      )
      .is_ok()
    );
    assert!(
      sign_transfer_quote(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        TransferQuote::new(sub, sub, U128X18::ONE, 3),
      )
      .is_ok()
    );
    assert!(
      sign_transfer_quote_v2(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        TransferQuoteV2::new(sub, sub, U128X18::ONE, 4),
        U128X18::ZERO,
      )
      .is_ok()
    );
    assert!(
      sign_liquidate_subaccount(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        LiquidateSubaccount::new(sub, sub, ProductId::new(2), false, I128X18::ONE, 5),
      )
      .is_ok()
    );
    assert!(
      sign_mint_nlp(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        MintNlp::new(sub, U128X18::ONE, 6),
      )
      .is_ok()
    );
    assert!(
      sign_burn_nlp(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        BurnNlp::new(sub, U128X18::ONE, 7),
      )
      .is_ok()
    );
    assert!(
      sign_link_signer(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        LinkSigner::new(sub, sub, 8)
      )
      .is_ok()
    );
    assert!(
      sign_add_order_signer(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        AddOrderSigner::new(sub, owner, 9),
      )
      .is_ok()
    );
    assert!(
      sign_delete_order_signer(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        DeleteOrderSigner::new(sub, owner, 10),
      )
      .is_ok()
    );
    assert!(
      sign_list_trigger_orders(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        ListTriggerOrdersTx::new(sub, TimestampMs::new(1_797_009_500_000)),
      )
      .is_ok()
    );
    assert!(
      sign_update_dependency(
        &signer,
        ChainId::INK_MAINNET,
        owner,
        DependencyUpdate::new(sub, digest, OrderDigest::new([0x22; 32]), nonce),
      )
      .is_ok()
    );
    let auth_req = sign_stream_authentication(
      &signer,
      ChainId::INK_MAINNET,
      owner,
      StreamAuthenticationTx::new(sub, TimestampMs::new(1_797_009_500_000)),
      11,
    )
    .unwrap();
    assert_eq!(auth_req.id(), 11);
    assert_eq!(Utf8Bytes::from_static("ok").as_str(), "ok");
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use nadocurl_types::{
    CandlestickGranularity, ChainId, Empty, ErrorCode, EvmAddress, I128X18, OrderAppendix,
    OrderDigest, OrderNonce, OrderType, ProductId, ProductType, SequencerStatus, SignatureHex,
    Subaccount, Symbol, ThinVec, TimestampMs, TimestampNs, TimestampSec, TriggerKind,
    TwapAppendixParams,
    archive::{
      ArchiveProductQuery, ArchiveProductsQuery, ArchiveSnapshotsQuery, CandlesticksQuery,
      MarketSnapshotsQuery,
    },
    gateway::{
      execute::{
        CancelAndPlaceExecute, CancelOrdersExecute, CancelProductOrdersExecute, Cancellation,
        CancellationProducts, GatewayExecute, Order, PlaceOrderExecute, PlaceOrdersExecute,
      },
      query::{
        GatewayQuery, MarketLiquidityQuery, MarketPricesQuery, OrderBook, OrdersQuery,
        SubaccountInfoQuery,
      },
    },
    rewards::{LeaderboardRankType, LeaderboardSortOrder, PointsLeaderboardQuery},
    trigger::{
      ListTriggerOrdersQuery, ListTriggerOrdersTx, ListTwapExecutionsQuery,
      PlaceTriggerOrderExecute, PriceRequirement, PriceTriggerCriteria, TimeTriggerCriteria,
      TriggerCriteria,
    },
    ws::{
      StreamAuthenticationTx, WsBookDepthEvent, WsProductStream, WsStreamSpec, WsSubaccountStream,
    },
  };

  use crate::{
    AuthRequirement, BookApplyOutcome, DecodeError, EndpointService, GatewayWsVersion, HttpMethod,
    HttpOperation, JsonCodec, L2BookState, RateLimitBucket, SerdeJson, WsGatewayConfig,
    WsGatewaySession, WsOutbound, WsProtocolError, WsSessionEvent, WsSubscriptionConfig,
    WsSubscriptionSession,
    http::{
      archive::{
        GetArchiveCandlesticks, GetArchiveEdgeCandlesticks, GetArchiveFundingRate,
        GetArchiveFundingRates, GetArchiveMarketSnapshots, GetArchiveOraclePrices,
        GetArchiveQuotePrice,
      },
      execute::{CancelAndPlace, CancelOrders, CancelProductOrders, PlaceOrder, PlaceOrders},
      gateway::{
        EdgeQuery, GetContracts, GetMarketLiquidity, GetMarketPrices, GetOrders, GetStatus,
        GetSubaccountInfo,
      },
      rewards::{GetPointsLeaderboard, GetRewardsSummary, GetXStocksMetadata},
      trigger::{ListTriggerOrders, ListTwapExecutions, PlaceTriggerOrder},
      v2::{GetV2Assets, GetV2Contracts, GetV2OrderBook, GetV2Tickers, GetV2Trades},
    },
  };

  const VALID_SIG: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

  #[test]
  fn gateway_queries_edge_and_error_decoding() {
    let codec = SerdeJson;

    let req = GetContracts.encode(&codec).unwrap();
    assert_eq!(req.service(), EndpointService::GatewayV1);
    assert_eq!(req.method(), HttpMethod::Post);
    assert_eq!(req.path_and_query(), "/query");
    assert_eq!(req.bucket(), RateLimitBucket::StandardIp);
    assert_eq!(req.weight(), 1);
    assert_eq!(req.body().as_bytes(), br#"{"type":"contracts"}"#);

    let contracts = GetContracts
      .decode(
        200,
        br#"{"status":"success","request_type":"query_contracts","data":{"chain_id":"57073","endpoint_addr":"0x05ec92d78ed421f3d3ada77ffde167106565974e"}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(contracts.chain_id(), ChainId::INK_MAINNET);
    assert_eq!(contracts.endpoint_addr(), EvmAddress::MAINNET_ENDPOINT);

    // Edge wrapper switches to /edge/query, cached_* tag, EdgeIp bucket, and weight 1.
    let edge_req = EdgeQuery::new(GetStatus).encode(&codec).unwrap();
    assert_eq!(edge_req.path_and_query(), "/edge/query");
    assert_eq!(edge_req.bucket(), RateLimitBucket::EdgeIp);
    assert_eq!(edge_req.weight(), 1);
    assert_eq!(edge_req.body().as_bytes(), br#"{"type":"cached_status"}"#);
    let status = EdgeQuery::new(GetStatus)
      .decode(200, br#"{"status":"success","data":"active"}"#, &codec)
      .unwrap();
    assert_eq!(status, SequencerStatus::Active);

    // Dynamic weights for market_prices, orders, and subaccount_info.
    let mp = GetMarketPrices::new(MarketPricesQuery::new(ThinVec::from_slice(&[
      ProductId::new(1),
      ProductId::new(2),
      ProductId::new(4),
    ])));
    assert_eq!(mp.encode(&codec).unwrap().weight(), 3);
    assert!(
      GetMarketPrices::new(MarketPricesQuery::new(ThinVec::empty()))
        .encode(&codec)
        .is_err()
    );
    assert!(
      GetMarketLiquidity::new(MarketLiquidityQuery::new(ProductId::new(2), 0))
        .encode(&codec)
        .is_err()
    );

    let sub = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);
    let orders_op = GetOrders::new(
      OrdersQuery::new(sub)
        .with_product_ids(ThinVec::from_slice(&[ProductId::new(2), ProductId::new(4)])),
    );
    assert_eq!(orders_op.encode(&codec).unwrap().weight(), 4);

    let sub_info_plain = GetSubaccountInfo::new(SubaccountInfoQuery::new(sub));
    assert_eq!(sub_info_plain.encode(&codec).unwrap().weight(), 2);
    let sub_info_sim1 = GetSubaccountInfo::new(SubaccountInfoQuery::new(sub).with_txns(
      ThinVec::from_slice(&[nadocurl_types::Utf8Bytes::from_static("{}")]),
    ));
    assert_eq!(sub_info_sim1.encode(&codec).unwrap().weight(), 10);

    // Structured Gateway failure decoding (both HTTP 200 and HTTP 400).
    let api_err = GetContracts
      .decode(
        400,
        br#"{"status":"failure","request_type":"execute_place_order","error":"invalid builder id","error_code":2118}"#,
        &codec,
      )
      .unwrap_err();
    match api_err {
      DecodeError::Api(resp) => {
        assert_eq!(resp.status(), 400);
        assert_eq!(resp.code(), Some(ErrorCode::INVALID_BUILDER));
        assert!(resp.is_builder_error());
        assert_eq!(resp.message(), "invalid builder id");
      }
      other => panic!("expected Api error, got {other:?}"),
    }

    // Unstructured 502 fallback.
    let status_err = GetContracts
      .decode(502, b"bad gateway", &codec)
      .unwrap_err();
    assert!(status_err.is_http_status());
  }

  #[test]
  fn gateway_executes_v2_archive_trigger_and_rewards_ops() {
    let codec = SerdeJson;
    let sub = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);
    let nonce = OrderNonce::try_pack(TimestampMs::new(1_797_009_460_121), 1).unwrap();
    let order = Order::new(
      sub,
      I128X18::from_whole(46_851),
      I128X18::ONE,
      TimestampSec::new(4_294_967_295),
      nonce,
      OrderAppendix::DEFAULT_V1,
    );
    let sig = SignatureHex::from_static(VALID_SIG);

    // PlaceOrder weight = 1 with spot_leverage default/true, 20 when spot_leverage = false.
    let place = PlaceOrder::new(PlaceOrderExecute::new(
      ProductId::new(2),
      order,
      sig.clone(),
    ));
    let place_req = place.encode(&codec).unwrap();
    assert_eq!(place_req.auth(), AuthRequirement::Eip712Signed);
    assert_eq!(place_req.bucket(), RateLimitBucket::WalletExecute);
    assert_eq!(place_req.weight(), 1);
    assert!(!place_req.idempotent());

    let no_lev = PlaceOrder::new(
      PlaceOrderExecute::new(ProductId::new(2), order, sig.clone()).with_spot_leverage(false),
    );
    assert_eq!(no_lev.encode(&codec).unwrap().weight(), 20);

    let placed = place
      .decode(
        200,
        br#"{"status":"success","data":{"digest":"0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(
      placed.digest(),
      OrderDigest::from_hex("0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
        .unwrap()
    );

    // Batch place_orders rejects empty batch.
    assert!(
      PlaceOrders::new(PlaceOrdersExecute::new(ThinVec::empty()))
        .encode(&codec)
        .is_err()
    );

    // CancelOrders validates length parity; CancelProductOrders charges 50 for empty product list.
    let digest = placed.digest();
    let cancel = CancelOrders::new(CancelOrdersExecute::new(
      Cancellation::new(
        sub,
        ThinVec::from_slice(&[ProductId::new(2)]),
        ThinVec::from_slice(&[digest]),
        nonce,
      ),
      sig.clone(),
    ));
    assert_eq!(cancel.encode(&codec).unwrap().weight(), 1);
    assert!(!cancel.encode(&codec).unwrap().idempotent());

    let cancel_all = CancelProductOrders::new(CancelProductOrdersExecute::new(
      CancellationProducts::new(sub, ThinVec::empty(), nonce),
      sig.clone(),
    ));
    assert_eq!(cancel_all.encode(&codec).unwrap().weight(), 50);

    let cap = CancelAndPlace::new(CancelAndPlaceExecute::new(
      Cancellation::new(
        sub,
        ThinVec::from_slice(&[ProductId::new(2)]),
        ThinVec::from_slice(&[digest]),
        nonce,
      ),
      sig.clone(),
      PlaceOrderExecute::new(ProductId::new(2), order, sig.clone()),
    ));
    assert_eq!(cap.encode(&codec).unwrap().weight(), 2);

    // Gateway v2 REST GET encoding & decoding.
    let v2_book_req = GetV2OrderBook::new(Symbol::from_static("BTC-PERP_USDT0"), 20)
      .encode(&codec)
      .unwrap();
    assert_eq!(v2_book_req.service(), EndpointService::GatewayV2);
    assert_eq!(v2_book_req.method(), HttpMethod::Get);
    assert_eq!(
      v2_book_req.path_and_query(),
      "/orderbook?ticker_id=BTC-PERP_USDT0&depth=20"
    );
    let v2_tickers_req = GetV2Tickers::new()
      .with_market(ProductType::Perp)
      .encode(&codec)
      .unwrap();
    assert_eq!(v2_tickers_req.path_and_query(), "/tickers?market=perp");
    let v2_trades_req = GetV2Trades::new(Symbol::from_static("BTC-PERP_USDT0"))
      .with_limit(50)
      .with_max_trade_id(999)
      .encode(&codec)
      .unwrap();
    assert_eq!(
      v2_trades_req.path_and_query(),
      "/trades?ticker_id=BTC-PERP_USDT0&limit=50&max_trade_id=999"
    );
    assert_eq!(
      GetV2Assets.encode(&codec).unwrap().path_and_query(),
      "/assets"
    );
    assert_eq!(
      GetV2Contracts.encode(&codec).unwrap().path_and_query(),
      "/contracts"
    );

    // Archive v1 operations.
    let candles_req = GetArchiveCandlesticks::new(CandlesticksQuery::new(
      ProductId::new(2),
      CandlestickGranularity::OneHour,
    ))
    .encode(&codec)
    .unwrap();
    assert_eq!(candles_req.service(), EndpointService::ArchiveV1);
    assert_eq!(candles_req.path_and_query(), "");
    assert_eq!(candles_req.bucket(), RateLimitBucket::StandardIp);

    let edge_candles_req = GetArchiveEdgeCandlesticks::new(CandlesticksQuery::new(
      ProductId::new(2),
      CandlestickGranularity::OneMinute,
    ))
    .encode(&codec)
    .unwrap();
    assert_eq!(edge_candles_req.bucket(), RateLimitBucket::EdgeIp);

    let fr_req = GetArchiveFundingRate::new(ArchiveProductQuery::new(ProductId::new(2)))
      .encode(&codec)
      .unwrap();
    assert_eq!(fr_req.weight(), 1);
    let frs_req = GetArchiveFundingRates::new(ArchiveProductsQuery::new(ThinVec::from_slice(&[
      ProductId::new(2),
      ProductId::new(4),
    ])))
    .encode(&codec)
    .unwrap();
    assert_eq!(frs_req.weight(), 2);
    assert_eq!(
      GetArchiveOraclePrices::new(ArchiveProductsQuery::new(ThinVec::from_slice(&[
        ProductId::new(2),
      ])))
      .encode(&codec)
      .unwrap()
      .bucket(),
      RateLimitBucket::EdgeIp
    );
    assert_eq!(
      GetArchiveQuotePrice
        .encode(&codec)
        .unwrap()
        .body()
        .as_bytes(),
      br#"{"quote_price":{}}"#
    );
    assert!(
      GetArchiveMarketSnapshots::new(MarketSnapshotsQuery::new(ArchiveSnapshotsQuery::new(0)))
        .encode(&codec)
        .is_err()
    );

    // Trigger Service v1 validation (price vs TWAP appendix matching).
    let twap_appendix = OrderAppendix::builder()
      .twap(false, TwapAppendixParams::new(6, 2_500))
      .try_build()
      .unwrap();
    let twap_order = Order::new(
      sub,
      I128X18::from_whole(46_851),
      I128X18::from_whole(6),
      TimestampSec::new(4_294_967_295),
      nonce,
      twap_appendix,
    );
    let good_twap = PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
      ProductId::new(2),
      twap_order,
      TriggerCriteria::TimeTrigger(TimeTriggerCriteria::new(60)),
      sig.clone(),
    ));
    let twap_req = good_twap.encode(&codec).unwrap();
    assert_eq!(twap_req.service(), EndpointService::TriggerV1);
    assert_eq!(twap_req.path_and_query(), "/execute");
    assert_eq!(
      good_twap
        .decode(200, br#"{"status":"success","data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#, &codec)
        .unwrap()
        .digest(),
      OrderDigest::new([0x11; 32])
    );

    // Mismatched non-trigger appendix rejected.
    let bad_trigger = PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
      ProductId::new(2),
      order,
      TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
        PriceRequirement::OraclePriceAbove(I128X18::from_whole(50_000)),
      )),
      sig.clone(),
    ));
    assert!(bad_trigger.encode(&codec).is_err());

    let list_triggers = ListTriggerOrders::new(ListTriggerOrdersQuery::new(
      ListTriggerOrdersTx::new(sub, TimestampMs::new(1_797_009_500_000)),
      sig,
    ));
    let lt_req = list_triggers.encode(&codec).unwrap();
    assert_eq!(lt_req.path_and_query(), "/query");
    assert!(lt_req.requires_eip712_signature());
    assert!(
      core::str::from_utf8(lt_req.body().as_bytes())
        .unwrap()
        .contains(r#""type":"list_trigger_orders""#)
    );
    let twap_execs = ListTwapExecutions::new(ListTwapExecutionsQuery::new(digest));
    assert!(
      core::str::from_utf8(twap_execs.encode(&codec).unwrap().body().as_bytes())
        .unwrap()
        .contains(r#""type":"list_twap_executions""#)
    );

    // Rewards v1 POST & GET operations.
    let rewards_op = GetRewardsSummary::new(EvmAddress::MAINNET_ENDPOINT);
    let rewards_req = rewards_op.encode(&codec).unwrap();
    assert_eq!(rewards_req.method(), HttpMethod::Post);
    assert_eq!(rewards_req.path_and_query(), "");
    assert!(
      core::str::from_utf8(rewards_req.body().as_bytes())
        .unwrap()
        .contains(r#""nado_points""#)
    );
    let summary = rewards_op
      .decode(
        200,
        br#"{"points_per_epoch":[],"all_time_points":{"points":"1000000000000000000","rank":7,"tier":2}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(summary.all_time_points().rank(), 7);

    let lb_req = GetPointsLeaderboard::new(
      PointsLeaderboardQuery::new(1)
        .with_rank_type(LeaderboardRankType::Roi)
        .with_limit(25)
        .with_start(50)
        .with_order(LeaderboardSortOrder::Desc),
    )
    .encode(&codec)
    .unwrap();
    assert_eq!(lb_req.method(), HttpMethod::Post);
    assert_eq!(lb_req.path_and_query(), "");
    assert_eq!(lb_req.weight(), 10);
    assert_eq!(
      GetXStocksMetadata.encode(&codec).unwrap().path_and_query(),
      "/xstocks/markets"
    );
    assert_eq!(
      OrderAppendix::builder()
        .trigger_kind(TriggerKind::Price)
        .order_type(OrderType::Default)
        .try_build()
        .unwrap()
        .trigger_kind(),
      TriggerKind::Price
    );
  }

  #[test]
  fn l2_book_snapshot_delta_continuity_and_gap_reset() {
    let codec = SerdeJson;
    let mut book = L2BookState::new(ProductId::new(2));
    assert!(!book.is_synced());

    // Delta before snapshot -> AwaitingSnapshot.
    let delta0: WsBookDepthEvent = codec
      .decode_slice(
        br#"{
          "min_timestamp": "100",
          "max_timestamp": "200",
          "last_max_timestamp": "50",
          "product_id": 2,
          "bids": [["46851000000000000000000", "2000000000000000000"]],
          "asks": []
        }"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_delta(&delta0),
      BookApplyOutcome::AwaitingSnapshot
    );

    // Apply REST snapshot at timestamp 150.
    let snap: OrderBook = codec
      .decode_slice(
        br#"{
          "bids": [["46850000000000000000000", "1000000000000000000"]],
          "asks": [["46852000000000000000000", "1500000000000000000"]],
          "product_id": 2,
          "timestamp": "150"
        }"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_snapshot(&snap),
      BookApplyOutcome::AppliedSnapshot
    );
    assert!(book.is_synced());
    assert_eq!(book.mid_price(), Some(I128X18::from_whole(46_851)));
    assert_eq!(book.spread(), Some(I128X18::from_whole(2)));

    // Bridging delta [min=100, max=200] covers snapshot ts=150 -> AppliedDelta.
    assert_eq!(book.apply_delta(&delta0), BookApplyOutcome::AppliedDelta);
    assert_eq!(
      book.best_bid(),
      Some((I128X18::from_whole(46_851), I128X18::from_whole(2)))
    );
    assert_eq!(book.last_max_timestamp(), Some(TimestampNs::new(200)));

    // Contiguous delta (last_max_timestamp == 200) removing best bid (qty = 0).
    let delta1: WsBookDepthEvent = codec
      .decode_slice(
        br#"{
          "min_timestamp": "201",
          "max_timestamp": "300",
          "last_max_timestamp": "200",
          "product_id": 2,
          "bids": [["46851000000000000000000", "0"]],
          "asks": []
        }"#,
      )
      .unwrap();
    assert_eq!(book.apply_delta(&delta1), BookApplyOutcome::AppliedDelta);
    assert_eq!(
      book.best_bid(),
      Some((I128X18::from_whole(46_850), I128X18::ONE))
    );

    // Gap (last_max_timestamp = 350 != 300) resets local book.
    let delta_gap: WsBookDepthEvent = codec
      .decode_slice(
        br#"{
          "min_timestamp": "360",
          "max_timestamp": "400",
          "last_max_timestamp": "350",
          "product_id": 2,
          "bids": [],
          "asks": []
        }"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_delta(&delta_gap),
      BookApplyOutcome::TimestampGap {
        expected_prev: TimestampNs::new(300),
        received_prev: TimestampNs::new(350),
      }
    );
    assert!(!book.is_synced());
    assert_eq!(book.best_bid(), None);
  }

  #[test]
  fn ws_subscription_deflate_enforcement_auth_replay_and_gateway_v2() {
    let codec = SerdeJson;
    assert_eq!(
      WsSubscriptionSession::required_upgrade_headers(),
      [("Sec-WebSocket-Extensions", "permessage-deflate")]
    );

    let mut session = WsSubscriptionSession::new(WsSubscriptionConfig::new());
    // Mandatory permessage-deflate enforcement rejects non-deflate connects.
    assert!(matches!(
      session.on_connected(0, false, &codec),
      Err(WsProtocolError::DeflateRequired)
    ));

    let sub_addr = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);
    let bbo = WsStreamSpec::BestBidOffer(WsProductStream::new(ProductId::new(2)));
    let order_update = WsStreamSpec::OrderUpdate(WsSubaccountStream::new(sub_addr));
    assert_eq!(session.subscribe(bbo, &codec).unwrap(), None);
    assert_eq!(session.subscribe(order_update, &codec).unwrap(), None);

    // Connect with deflate negotiated -> public stream replayed, ReauthenticationRequired emitted.
    session.on_connected(1_000, true, &codec).unwrap();
    assert_eq!(session.poll_event(), Some(WsSessionEvent::Connected));
    assert_eq!(
      session.poll_event(),
      Some(WsSessionEvent::ReauthenticationRequired)
    );
    let WsOutbound::SendText(sub_frame) = session.poll_outbound().unwrap() else {
      panic!("expected SendText subscribe frame");
    };
    assert!(sub_frame.as_str().contains(r#""method":"subscribe""#));
    assert!(sub_frame.as_str().contains(r#""best_bid_offer""#));
    assert!(session.poll_outbound().is_none());

    // Ack public subscribe (id = 1).
    session
      .on_text_frame(1_050, r#"{"result":null,"id":1}"#, &codec)
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsSessionEvent::Ack(_))));
    assert_eq!(
      session.confirmed_subscriptions(),
      core::slice::from_ref(&bbo)
    );

    // Authenticate (id = 2) -> on ACK, desired private order update stream replays.
    let auth_id = session
      .authenticate(
        StreamAuthenticationTx::new(sub_addr, TimestampMs::new(1_797_009_500_000)),
        SignatureHex::from_static(VALID_SIG),
        &codec,
      )
      .unwrap();
    assert_eq!(auth_id, 2);
    let _ = session.poll_outbound().unwrap();
    session
      .on_text_frame(1_100, r#"{"result":null,"id":2}"#, &codec)
      .unwrap();
    assert!(session.is_authenticated());
    assert!(matches!(
      session.poll_event(),
      Some(WsSessionEvent::Authenticated { .. })
    ));
    assert!(matches!(session.poll_event(), Some(WsSessionEvent::Ack(_))));
    let WsOutbound::SendText(update_frame) = session.poll_outbound().unwrap() else {
      panic!("expected replayed private subscribe frame");
    };
    assert!(update_frame.as_str().contains(r#""type":"order_update""#));

    // Gateway Execution WS v1 sequential vs v2 concurrent dispatch.
    let mut gw_v1 =
      WsGatewaySession::new(WsGatewayConfig::new().with_version(GatewayWsVersion::V1));
    gw_v1.on_connected(0);
    assert_eq!(
      gw_v1.send_query(GatewayQuery::Status, &codec).unwrap(),
      None
    );
    assert!(matches!(
      gw_v1.send_query(GatewayQuery::Contracts, &codec),
      Err(WsProtocolError::SequentialRequestInFlight)
    ));
    let early_v1 = gw_v1
      .decode_response::<SequencerStatus, _>(50, r#"{"status":"success","data":"active"}"#, &codec)
      .unwrap_err();
    let WsProtocolError::GatewayResponse(failure) = early_v1 else {
      panic!("expected an unmatched gateway response");
    };
    assert!(failure.error().is_unmatched());
    assert_eq!(
      failure.reply().raw(),
      br#"{"status":"success","data":"active"}"#
    );
    assert!(failure.reply().request().is_none());
    assert_eq!(gw_v1.in_flight_count(), 1);
    assert!(gw_v1.poll_outbound().unwrap().is_send_text());
    let resp_v1 = gw_v1
      .decode_response::<SequencerStatus, _>(51, r#"{"status":"success","data":"active"}"#, &codec)
      .unwrap();
    assert_eq!(resp_v1.into_data().unwrap(), SequencerStatus::Active);
    assert_eq!(gw_v1.in_flight_count(), 0);

    let mut gw_v2 = WsGatewaySession::new(WsGatewayConfig::new());
    gw_v2.on_connected(0);
    assert_eq!(
      gw_v2.send_query(GatewayQuery::Status, &codec).unwrap(),
      None
    );
    assert_eq!(
      gw_v2.send_query(GatewayQuery::Contracts, &codec).unwrap(),
      None
    );
    assert_eq!(gw_v2.in_flight_count(), 2);
    let early = gw_v2.receive_response(
      90,
      br#"{"status":"success","request_type":"query_status","data":"active"}"#,
      &codec,
    );
    assert!(early.request().is_none());
    assert_eq!(gw_v2.in_flight_count(), 2);
    assert!(gw_v2.poll_outbound().unwrap().is_send_text());
    assert!(gw_v2.poll_outbound().unwrap().is_send_text());
    let ambiguous = gw_v2.receive_response(95, br#"{"status":"success","data":"active"}"#, &codec);
    assert!(ambiguous.request().is_none());
    assert_eq!(gw_v2.in_flight_count(), 2);
    let resp_v2 = gw_v2
      .decode_response::<SequencerStatus, _>(
        100,
        r#"{"status":"success","request_type":"query_status","data":"active"}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(resp_v2.into_data().unwrap(), SequencerStatus::Active);
    assert_eq!(gw_v2.in_flight_count(), 1);
    let contracts = gw_v2.receive_response(
      101,
      br#"{"status":"success","request_type":"query_contracts"}"#,
      &codec,
    );
    assert!(contracts.request().is_some());
    assert_eq!(gw_v2.in_flight_count(), 0);

    // Ensure GatewayExecute variant compiles in send_execute signature.
    let _exec_check: fn(
      &mut WsGatewaySession,
      GatewayExecute,
      &SerdeJson,
    ) -> Result<Option<u64>, WsProtocolError> = WsGatewaySession::send_execute;
  }
}
