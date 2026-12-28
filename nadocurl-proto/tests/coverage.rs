use core::{
  hash::{Hash, Hasher},
  time::Duration,
};
use std::collections::hash_map::DefaultHasher;

use nadocurl_proto::{
  AuthRequirement, EncodeError, EndpointConfigError, EndpointService, EndpointTier,
  EndpointUrlField, Environment, NadoResponseHeaders, RateLimitBucket, SigningError, VERSION,
  network::{
    EDGE_IP_RATE_LIMIT_PER_10S, EDGE_IP_RATE_LIMIT_PER_MIN, EIP712_DOMAIN_NAME,
    EIP712_DOMAIN_VERSION, MAINNET_CLEARINGHOUSE, MAINNET_PERP_ENGINE, MAINNET_QUERIER,
    MAINNET_SPOT_ENGINE, MAX_OPEN_ORDERS_PER_PRODUCT, MAX_PENDING_TRIGGERS_PER_PRODUCT,
    ONE_MINUTE_WINDOW_MS, PERMESSAGE_DEFLATE_EXTENSION, PLACE_ORDERS_BATCH_PENALTY_MS,
    RETRY_AFTER_HEADER, SEC_WEBSOCKET_EXTENSIONS_HEADER, STANDARD_IP_RATE_LIMIT_PER_10S,
    STANDARD_IP_RATE_LIMIT_PER_MIN, TEN_SECOND_WINDOW_MS, WALLET_RATE_LIMIT_PER_10S,
    WALLET_RATE_LIMIT_PER_MIN, X_RATELIMIT_REMAINING_HEADER, X_RATELIMIT_RESET_HEADER,
  },
  types::{
    ChainId, EvmAddress, InvalidBuilderFeeError, InvalidHexBytesError, InvalidOrderAppendixError,
    InvalidOrderNonceError, InvalidSignatureHexError, InvalidSubaccountNameError,
  },
};
use tidecurl_utils::EndpointUrlError;

fn hash_of<T: Hash>(value: &T) -> u64 {
  let mut hasher = DefaultHasher::new();
  value.hash(&mut hasher);
  hasher.finish()
}

#[test]
fn core_network_and_all_54_default_urls_coverage() {
  assert!(!VERSION.is_empty());
  assert_eq!(EIP712_DOMAIN_NAME, "Nado");
  assert_eq!(EIP712_DOMAIN_VERSION, "0.0.1");
  assert!(!MAINNET_CLEARINGHOUSE.is_zero());
  assert!(!MAINNET_SPOT_ENGINE.is_zero());
  assert!(!MAINNET_PERP_ENGINE.is_zero());
  assert!(!MAINNET_QUERIER.is_zero());
  assert_eq!(ONE_MINUTE_WINDOW_MS, 60_000);
  assert_eq!(TEN_SECOND_WINDOW_MS, 10_000);
  assert_eq!(STANDARD_IP_RATE_LIMIT_PER_MIN, 2_400);
  assert_eq!(STANDARD_IP_RATE_LIMIT_PER_10S, 400);
  assert_eq!(EDGE_IP_RATE_LIMIT_PER_MIN, 12_000);
  assert_eq!(EDGE_IP_RATE_LIMIT_PER_10S, 2_000);
  assert_eq!(WALLET_RATE_LIMIT_PER_MIN, 600);
  assert_eq!(WALLET_RATE_LIMIT_PER_10S, 100);
  assert_eq!(MAX_OPEN_ORDERS_PER_PRODUCT, 500);
  assert_eq!(MAX_PENDING_TRIGGERS_PER_PRODUCT, 25);
  assert_eq!(PLACE_ORDERS_BATCH_PENALTY_MS, 50);
  assert_eq!(SEC_WEBSOCKET_EXTENSIONS_HEADER, "Sec-WebSocket-Extensions");
  assert_eq!(PERMESSAGE_DEFLATE_EXTENSION, "permessage-deflate");
  assert_eq!(RETRY_AFTER_HEADER, "Retry-After");
  assert_eq!(X_RATELIMIT_REMAINING_HEADER, "X-RateLimit-Remaining");
  assert_eq!(X_RATELIMIT_RESET_HEADER, "X-RateLimit-Reset");

  // Environment.
  assert_eq!(Environment::default(), Environment::Mainnet);
  assert!(Environment::Mainnet.is_mainnet());
  assert!(Environment::Testnet.is_testnet());
  assert_eq!(Environment::Mainnet.to_string(), "mainnet");
  assert_eq!(Environment::Testnet.to_string(), "testnet");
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
  assert_eq!(Environment::from_chain_id(ChainId::new(999)), None);

  // EndpointTier.
  assert_eq!(EndpointTier::default(), EndpointTier::Unified);
  assert!(EndpointTier::Unified.is_unified());
  assert!(EndpointTier::Legacy.is_legacy());
  assert!(EndpointTier::DirectTokyo.is_direct_tokyo());
  assert_eq!(EndpointTier::Unified.to_string(), "unified");
  assert_eq!(EndpointTier::Legacy.to_string(), "legacy");
  assert_eq!(EndpointTier::DirectTokyo.to_string(), "direct-tokyo");

  // EndpointService: all 9 variants x 2 envs x 3 tiers = 54 URLs.
  let services = [
    (EndpointService::GatewayV1, "gateway_v1", false, false),
    (EndpointService::GatewayV2, "gateway_v2", false, false),
    (EndpointService::ArchiveV1, "archive_v1", false, false),
    (EndpointService::ArchiveV2, "archive_v2", false, false),
    (EndpointService::TriggerV1, "trigger_v1", false, false),
    (EndpointService::RewardsV1, "rewards_v1", false, false),
    (EndpointService::GatewayWsV1, "gateway_ws_v1", true, false),
    (EndpointService::GatewayWsV2, "gateway_ws_v2", true, false),
    (
      EndpointService::SubscriptionsWs,
      "subscriptions_ws",
      true,
      true,
    ),
  ];
  assert!(EndpointService::GatewayV1.is_gateway_v1());
  assert!(EndpointService::GatewayV2.is_gateway_v2());
  assert!(EndpointService::ArchiveV1.is_archive_v1());
  assert!(EndpointService::ArchiveV2.is_archive_v2());
  assert!(EndpointService::TriggerV1.is_trigger_v1());
  assert!(EndpointService::RewardsV1.is_rewards_v1());
  assert!(EndpointService::GatewayWsV1.is_gateway_ws_v1());
  assert!(EndpointService::GatewayWsV2.is_gateway_ws_v2());
  assert!(EndpointService::SubscriptionsWs.is_subscriptions_ws());

  for (svc, name, is_ws, deflate) in services {
    assert_eq!(svc.to_string(), name);
    assert_eq!(svc.as_str(), name);
    assert_eq!(svc.is_websocket(), is_ws);
    assert_eq!(svc.requires_permessage_deflate(), deflate);
    let _ = hash_of(&svc);
    for env in [Environment::Mainnet, Environment::Testnet] {
      for tier in [
        EndpointTier::Unified,
        EndpointTier::Legacy,
        EndpointTier::DirectTokyo,
      ] {
        let url = svc.default_url(env, tier);
        if is_ws {
          assert!(url.starts_with("wss://"));
        } else {
          assert!(url.starts_with("https://"));
        }
      }
    }
  }
}

#[test]
fn core_errors_headers_and_auth_requirement_coverage() {
  // EndpointUrlField all 9 variants.
  let fields = [
    (EndpointUrlField::GatewayV1, "gateway_v1_url"),
    (EndpointUrlField::GatewayV2, "gateway_v2_url"),
    (EndpointUrlField::ArchiveV1, "archive_v1_url"),
    (EndpointUrlField::ArchiveV2, "archive_v2_url"),
    (EndpointUrlField::TriggerV1, "trigger_v1_url"),
    (EndpointUrlField::RewardsV1, "rewards_v1_url"),
    (EndpointUrlField::GatewayWsV1, "gateway_ws_v1_url"),
    (EndpointUrlField::GatewayWsV2, "gateway_ws_v2_url"),
    (EndpointUrlField::SubscriptionsWs, "subscriptions_ws_url"),
  ];
  assert!(EndpointUrlField::GatewayV1.is_gateway_v1());
  assert!(EndpointUrlField::GatewayV2.is_gateway_v2());
  assert!(EndpointUrlField::ArchiveV1.is_archive_v1());
  assert!(EndpointUrlField::ArchiveV2.is_archive_v2());
  assert!(EndpointUrlField::TriggerV1.is_trigger_v1());
  assert!(EndpointUrlField::RewardsV1.is_rewards_v1());
  assert!(EndpointUrlField::GatewayWsV1.is_gateway_ws_v1());
  assert!(EndpointUrlField::GatewayWsV2.is_gateway_ws_v2());
  assert!(EndpointUrlField::SubscriptionsWs.is_subscriptions_ws());
  for (field, name) in fields {
    assert_eq!(field.to_string(), name);
    let err = EndpointConfigError::new(field, EndpointUrlError::UnsupportedScheme);
    assert_eq!(err.field(), field);
    assert_eq!(err.reason(), EndpointUrlError::UnsupportedScheme);
    assert!(err.to_string().contains(name));
    let _ = hash_of(&err);
  }

  // Core EncodeError & SigningError variants.
  let enc_errs = [
    EncodeError::from(InvalidOrderAppendixError::IsolatedTwapConflict),
    EncodeError::from(InvalidOrderNonceError::RandomBitsOverflow(0x10_0000)),
    EncodeError::from(InvalidBuilderFeeError::new(2048)),
    EncodeError::from(InvalidHexBytesError::new(20)),
    EncodeError::from(InvalidSubaccountNameError::InteriorNul),
    EncodeError::from(InvalidSignatureHexError::new()),
  ];
  assert!(enc_errs[0].is_invalid_order_appendix());
  assert!(enc_errs[1].is_invalid_order_nonce());
  assert!(enc_errs[2].is_invalid_builder_fee());
  assert!(enc_errs[3].is_invalid_hex_bytes());
  assert!(enc_errs[4].is_invalid_subaccount_name());
  assert!(enc_errs[5].is_invalid_signature_hex());
  for err in &enc_errs {
    assert!(!err.to_string().is_empty());
  }

  let sig_errs = [
    SigningError::from(InvalidOrderAppendixError::IsolatedTwapConflict),
    SigningError::from(InvalidOrderNonceError::RecvTimeOverflow(u64::MAX)),
    SigningError::from(InvalidSignatureHexError::new()),
  ];
  assert!(sig_errs[0].is_invalid_order_appendix());
  assert!(sig_errs[1].is_invalid_order_nonce());
  assert!(sig_errs[2].is_invalid_signature_hex());
  for err in &sig_errs {
    assert!(!err.to_string().is_empty());
  }

  // RateLimitBucket & NadoResponseHeaders.
  assert_eq!(RateLimitBucket::StandardIp.to_string(), "standard_ip");
  assert_eq!(RateLimitBucket::EdgeIp.to_string(), "edge_ip");
  assert_eq!(RateLimitBucket::WalletExecute.to_string(), "wallet_execute");
  assert!(RateLimitBucket::StandardIp.is_standard_ip());
  assert!(RateLimitBucket::EdgeIp.is_edge_ip());
  assert!(RateLimitBucket::WalletExecute.is_wallet_execute());

  let parsed = NadoResponseHeaders::parse([
    ("X-Ignored", "123"),
    ("RETRY-AFTER", " 7 "),
    ("x-ratelimit-remaining", " 42 "),
    ("X-RATELIMIT-RESET", " 1700000000 "),
  ]);
  assert_eq!(parsed.retry_after(), Some(Duration::from_secs(7)));
  assert_eq!(parsed.ratelimit_remaining(), Some(42));
  assert_eq!(parsed.ratelimit_reset_secs(), Some(1_700_000_000));

  let malformed = NadoResponseHeaders::parse([
    ("Retry-After", "not-a-number"),
    ("X-RateLimit-Remaining", "bad"),
    ("X-RateLimit-Reset", "bad"),
  ]);
  assert_eq!(malformed, NadoResponseHeaders::default());

  // AuthRequirement.
  assert!(AuthRequirement::Public.is_public());
  assert!(!AuthRequirement::Public.is_eip712_signed());
  assert_eq!(AuthRequirement::Public.as_str(), "public");
  assert!(AuthRequirement::Eip712Signed.is_eip712_signed());
  assert_eq!(AuthRequirement::Eip712Signed.as_str(), "eip712-signed");
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::time::Duration;

  use nadocurl_proto::{
    ApiErrorResponse, AuthRequirement, BookApplyOutcome, DecodeError, DualWindowBudget,
    Eip712Domain, Eip712PrimaryType, EncodeError, EncodedBody, EncodedRequest, EndpointOptions,
    EndpointService, EndpointTier, EndpointUrlField, Endpoints, Environment, HttpMethod,
    L2BookState, NadoResponseHeaders, NadoSignPayload, NadoSignRequest, NadoSigner,
    OrderSignPayload, RateLimitBucket, RateLimitTracker, SignerRole, SigningError,
    SlidingWindowConfig, WsHandshakeRequirement, WsProtocolError, WsServerError,
    sign_add_order_signer, sign_burn_nlp, sign_cancel_orders, sign_cancel_product_orders,
    sign_delete_order_signer, sign_link_signer, sign_liquidate_subaccount,
    sign_list_trigger_orders, sign_mint_nlp, sign_place_order, sign_stream_authentication,
    sign_transfer_quote, sign_transfer_quote_v2, sign_update_dependency, sign_withdraw_collateral,
    sign_withdraw_collateral_v2,
    types::{
      ApiError, ChainId, EnvelopeError, ErrorCode, EvmAddress, I128X18, OrderAppendix, OrderDigest,
      OrderNonce, ProductId, SignatureHex, Subaccount, ThinVec, TimestampMs, TimestampSec, U128X18,
      Utf8Bytes,
      gateway::execute::{
        AddOrderSigner, BurnNlp, Cancellation, CancellationProducts, DeleteOrderSigner, LinkSigner,
        LiquidateSubaccount, MintNlp, Order, TokenAmount, TransferQuote, TransferQuoteV2,
        WithdrawCollateral, WithdrawCollateralV2,
      },
      trigger::{DependencyUpdate, ListTriggerOrdersTx},
      ws::{StreamAuthenticationTx, WsProductStream, WsStreamSpec},
    },
  };
  use tidecurl_utils::HttpStatusError;

  const VALID_SIG: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

  struct OkSigner(EvmAddress);

  impl NadoSigner for OkSigner {
    fn signer_address(&self) -> EvmAddress {
      self.0
    }

    fn sign(&self, _request: &NadoSignRequest) -> Result<SignatureHex, SigningError> {
      Ok(SignatureHex::from_static(VALID_SIG))
    }
  }

  struct FailingSigner(EvmAddress);

  impl NadoSigner for FailingSigner {
    fn signer_address(&self) -> EvmAddress {
      self.0
    }

    fn sign(&self, _request: &NadoSignRequest) -> Result<SignatureHex, SigningError> {
      Err(SigningError::SignerFailed(Utf8Bytes::from_static(
        "hardware wallet locked",
      )))
    }
  }

  #[test]
  fn endpoints_all_tiers_overrides_and_validation_errors() {
    // WsHandshakeRequirement.
    let req = WsHandshakeRequirement::new(EndpointService::SubscriptionsWs, true);
    assert_eq!(req.service(), EndpointService::SubscriptionsWs);
    assert!(req.require_permessage_deflate());
    assert_eq!(
      req.required_extension_header(),
      Some(("Sec-WebSocket-Extensions", "permessage-deflate"))
    );
    let gw_req = WsHandshakeRequirement::for_service(EndpointService::GatewayWsV1);
    assert!(!gw_req.require_permessage_deflate());
    assert_eq!(gw_req.required_extension_header(), None);

    // Default, mainnet, testnet, and all 6 env*tier combinations.
    assert_eq!(Endpoints::default(), Endpoints::mainnet());
    assert_eq!(Endpoints::testnet().environment(), Environment::Testnet);
    for env in [Environment::Mainnet, Environment::Testnet] {
      for tier in [
        EndpointTier::Unified,
        EndpointTier::Legacy,
        EndpointTier::DirectTokyo,
      ] {
        let eps = Endpoints::for_environment_and_tier(env, tier);
        assert_eq!(eps.environment(), env);
        assert_eq!(eps.tier(), tier);
        for svc in [
          EndpointService::GatewayV1,
          EndpointService::GatewayV2,
          EndpointService::ArchiveV1,
          EndpointService::ArchiveV2,
          EndpointService::TriggerV1,
          EndpointService::RewardsV1,
          EndpointService::GatewayWsV1,
          EndpointService::GatewayWsV2,
          EndpointService::SubscriptionsWs,
        ] {
          assert_eq!(eps.base_url_for(svc), svc.default_url(env, tier));
          assert_eq!(
            eps.ws_handshake_requirement(svc),
            WsHandshakeRequirement::for_service(svc)
          );
        }
      }
    }

    // EndpointOptions default + all 9 custom overrides resolved cleanly.
    let default_opts = EndpointOptions::default();
    assert_eq!(default_opts.environment(), Environment::Mainnet);
    assert_eq!(default_opts.tier(), EndpointTier::Unified);
    assert_eq!(default_opts.resolve().unwrap(), Endpoints::mainnet());

    let custom_opts =
      EndpointOptions::official_with_tier(Environment::Testnet, EndpointTier::Legacy)
        .with_environment(Environment::Mainnet)
        .with_tier(EndpointTier::DirectTokyo)
        .with_gateway_v1_url("https://gw1.example.com/v1")
        .with_gateway_v2_url("https://gw2.example.com/v2")
        .with_archive_v1_url("https://ar1.example.com/v1")
        .with_archive_v2_url("https://ar2.example.com/v2")
        .with_trigger_v1_url("https://tr1.example.com/v1")
        .with_rewards_v1_url("https://rw1.example.com/v1")
        .with_gateway_ws_v1_url("wss://gw1.example.com/v1/ws")
        .with_gateway_ws_v2_url("wss://gw2.example.com/ws/v2")
        .with_subscriptions_ws_url("wss://sub.example.com/v1/subscribe");
    let resolved = Endpoints::from_options(&custom_opts).unwrap();
    assert_eq!(
      resolved.base_url_for(EndpointService::GatewayV1),
      "https://gw1.example.com/v1"
    );
    assert_eq!(
      resolved.base_url_for(EndpointService::GatewayV2),
      "https://gw2.example.com/v2"
    );
    assert_eq!(
      resolved.base_url_for(EndpointService::ArchiveV1),
      "https://ar1.example.com/v1"
    );
    assert_eq!(
      resolved.base_url_for(EndpointService::ArchiveV2),
      "https://ar2.example.com/v2"
    );
    assert_eq!(
      resolved.base_url_for(EndpointService::TriggerV1),
      "https://tr1.example.com/v1"
    );
    assert_eq!(
      resolved.base_url_for(EndpointService::RewardsV1),
      "https://rw1.example.com/v1"
    );
    assert_eq!(
      resolved.base_url_for(EndpointService::GatewayWsV1),
      "wss://gw1.example.com/v1/ws"
    );
    assert_eq!(
      resolved.base_url_for(EndpointService::GatewayWsV2),
      "wss://gw2.example.com/ws/v2"
    );
    assert_eq!(
      resolved.base_url_for(EndpointService::SubscriptionsWs),
      "wss://sub.example.com/v1/subscribe"
    );
    assert_eq!(
      resolved.resolve_url(EndpointService::GatewayV1, "/query"),
      "https://gw1.example.com/v1/query"
    );

    // Every single one of the 9 URL fields reports its exact EndpointUrlField on validation failure.
    let bad_cases = [
      (
        EndpointOptions::default().with_gateway_v1_url("wss://bad.example.com"),
        EndpointUrlField::GatewayV1,
      ),
      (
        EndpointOptions::default().with_gateway_v2_url("wss://bad.example.com"),
        EndpointUrlField::GatewayV2,
      ),
      (
        EndpointOptions::default().with_archive_v1_url("wss://bad.example.com"),
        EndpointUrlField::ArchiveV1,
      ),
      (
        EndpointOptions::default().with_archive_v2_url("wss://bad.example.com"),
        EndpointUrlField::ArchiveV2,
      ),
      (
        EndpointOptions::default().with_trigger_v1_url("wss://bad.example.com"),
        EndpointUrlField::TriggerV1,
      ),
      (
        EndpointOptions::default().with_rewards_v1_url("wss://bad.example.com"),
        EndpointUrlField::RewardsV1,
      ),
      (
        EndpointOptions::default().with_gateway_ws_v1_url("https://bad.example.com"),
        EndpointUrlField::GatewayWsV1,
      ),
      (
        EndpointOptions::default().with_gateway_ws_v2_url("https://bad.example.com"),
        EndpointUrlField::GatewayWsV2,
      ),
      (
        EndpointOptions::default().with_subscriptions_ws_url("https://bad.example.com"),
        EndpointUrlField::SubscriptionsWs,
      ),
    ];
    for (opts, expected_field) in bad_cases {
      assert_eq!(opts.resolve().unwrap_err().field(), expected_field);
    }
  }

  #[test]
  fn rate_limit_dual_window_and_tracker_full_coverage() {
    let mut b = DualWindowBudget::new(
      SlidingWindowConfig::new(5, 10_000),
      SlidingWindowConfig::new(5, 60_000),
    );
    assert_eq!(b.burst_config(), SlidingWindowConfig::new(5, 10_000));
    assert_eq!(b.sustained_config(), SlidingWindowConfig::new(5, 60_000));
    assert!(b.can_acquire(0, 5));
    assert!(b.try_acquire(0, 5).is_ok());
    assert!(!b.can_acquire(1_000, 1));
    // Both burst (9s) and sustained (59s) exhausted -> takes max (59s).
    assert_eq!(b.retry_after(1_000, 1), Some(Duration::from_millis(59_000)));
    b.clear();
    assert_eq!(b.remaining(1_000), 5);

    // Sync from headers: remaining + reset, remaining without reset, and retry-after.
    let h_rem =
      NadoResponseHeaders::parse([("X-RateLimit-Remaining", "2"), ("X-RateLimit-Reset", "30")]);
    b.sync_from_headers(1_000, &h_rem);
    assert_eq!(b.remaining(1_000), 2);
    let h_rem_no_reset = NadoResponseHeaders::parse([("X-RateLimit-Remaining", "1")]);
    b.sync_from_headers(1_000, &h_rem_no_reset);
    assert_eq!(b.remaining(1_000), 1);

    // RateLimitTracker::default, new, bucket, bucket_mut, all 3 buckets.
    let mut tracker = RateLimitTracker::default();
    assert_eq!(tracker, RateLimitTracker::nado_default());
    let custom = RateLimitTracker::new(
      DualWindowBudget::standard_ip(),
      DualWindowBudget::edge_ip(),
      DualWindowBudget::wallet_execute(),
    );
    assert_eq!(tracker, custom);

    for bucket in [
      RateLimitBucket::StandardIp,
      RateLimitBucket::EdgeIp,
      RateLimitBucket::WalletExecute,
    ] {
      assert!(tracker.bucket(bucket).burst_config().max_weight() > 0);
      assert!(tracker.try_acquire(bucket, 0, 1).is_ok());
      assert_eq!(tracker.retry_after(bucket, 0, 1), None);
      let rem = tracker.remaining(bucket, 0);
      assert!(rem > 0);
      tracker.sync_from_headers(bucket, 0, &NadoResponseHeaders::default());
      tracker.bucket_mut(bucket).clear();
    }
  }

  #[test]
  fn auth_eip712_domains_payloads_and_signing_errors() {
    // SignerRole.
    for (role, name, trade, collat, signers) in [
      (SignerRole::MainWallet, "main_wallet", true, true, true),
      (SignerRole::LinkedSigner, "linked_signer", true, true, false),
      (SignerRole::OrderSigner, "order_signer", true, false, false),
    ] {
      assert_eq!(role.to_string(), name);
      assert_eq!(role.can_trade(), trade);
      assert_eq!(role.can_manage_collateral(), collat);
      assert_eq!(role.can_manage_signers(), signers);
    }
    assert!(SignerRole::MainWallet.is_main_wallet());
    assert!(SignerRole::LinkedSigner.is_linked_signer());
    assert!(SignerRole::OrderSigner.is_order_signer());

    let ptypes = [
      (Eip712PrimaryType::Order, "Order", true),
      (Eip712PrimaryType::Cancellation, "Cancellation", false),
      (
        Eip712PrimaryType::CancellationProducts,
        "CancellationProducts",
        false,
      ),
      (
        Eip712PrimaryType::WithdrawCollateral,
        "WithdrawCollateral",
        false,
      ),
      (
        Eip712PrimaryType::WithdrawCollateralV2,
        "WithdrawCollateralV2",
        false,
      ),
      (Eip712PrimaryType::TransferQuote, "TransferQuote", false),
      (
        Eip712PrimaryType::LiquidateSubaccount,
        "LiquidateSubaccount",
        false,
      ),
      (Eip712PrimaryType::MintNlp, "MintNlp", false),
      (Eip712PrimaryType::BurnNlp, "BurnNlp", false),
      (Eip712PrimaryType::LinkSigner, "LinkSigner", false),
      (Eip712PrimaryType::AddOrderSigner, "AddOrderSigner", false),
      (
        Eip712PrimaryType::DeleteOrderSigner,
        "DeleteOrderSigner",
        false,
      ),
      (
        Eip712PrimaryType::ListTriggerOrders,
        "ListTriggerOrders",
        false,
      ),
      (
        Eip712PrimaryType::DependencyUpdate,
        "DependencyUpdate",
        false,
      ),
      (
        Eip712PrimaryType::StreamAuthentication,
        "StreamAuthentication",
        false,
      ),
      (
        Eip712PrimaryType::NadoAuthentication,
        "NadoAuthentication",
        false,
      ),
    ];
    for (pt, name, uses_prod) in ptypes {
      assert_eq!(pt.to_string(), name);
      assert_eq!(pt.uses_product_verifying_contract(), uses_prod);
    }
    assert!(Eip712PrimaryType::Order.is_order());
    assert!(Eip712PrimaryType::NadoAuthentication.is_nado_authentication());

    // Eip712Domain, OrderSignPayload, NadoSignPayload, NadoSignRequest.
    let custom_domain = Eip712Domain::new(
      Utf8Bytes::from_static("Nado"),
      Utf8Bytes::from_static("0.0.1"),
      ChainId::INK_MAINNET,
      EvmAddress::MAINNET_ENDPOINT,
    );
    assert_eq!(
      custom_domain,
      Eip712Domain::for_environment_endpoint(Environment::Mainnet)
    );
    assert_eq!(custom_domain.name(), "Nado");
    assert_eq!(custom_domain.version(), "0.0.1");
    assert_eq!(custom_domain.chain_id(), ChainId::INK_MAINNET);
    assert_eq!(
      custom_domain.verifying_contract(),
      EvmAddress::MAINNET_ENDPOINT
    );

    let owner = EvmAddress::MAINNET_ENDPOINT;
    let sub = Subaccount::default_for(owner);
    let pid = ProductId::new(2);
    let digest = OrderDigest::new([0xAA; 32]);
    let nonce = OrderNonce::new(1);
    let valid_order = Order::new(
      sub,
      I128X18::from_whole(50_000),
      I128X18::ONE,
      TimestampSec::new(1_800_000_000),
      nonce,
      OrderAppendix::DEFAULT_V1,
    );
    let osp = OrderSignPayload::new(pid, valid_order);
    assert_eq!(osp.product_id(), pid);
    assert_eq!(*osp.order(), valid_order);

    let reqs = [
      (
        NadoSignRequest::for_order(ChainId::INK_MAINNET, pid, valid_order).unwrap(),
        Eip712PrimaryType::Order,
      ),
      (
        NadoSignRequest::for_cancellation(
          ChainId::INK_MAINNET,
          owner,
          Cancellation::new(
            sub,
            ThinVec::from_slice(&[pid]),
            ThinVec::from_slice(&[digest]),
            nonce,
          ),
        )
        .unwrap(),
        Eip712PrimaryType::Cancellation,
      ),
      (
        NadoSignRequest::for_cancellation_products(
          ChainId::INK_MAINNET,
          owner,
          CancellationProducts::new(sub, ThinVec::from_slice(&[pid]), nonce),
        ),
        Eip712PrimaryType::CancellationProducts,
      ),
      (
        NadoSignRequest::for_withdraw_collateral(
          ChainId::INK_MAINNET,
          owner,
          WithdrawCollateral::new(
            sub,
            ProductId::QUOTE,
            TokenAmount::from_raw(1_000_000_000_000_000_000),
            1,
          ),
        )
        .unwrap(),
        Eip712PrimaryType::WithdrawCollateral,
      ),
      (
        NadoSignRequest::for_withdraw_collateral_v2(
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
        .unwrap(),
        Eip712PrimaryType::WithdrawCollateralV2,
      ),
      (
        NadoSignRequest::for_transfer_quote(
          ChainId::INK_MAINNET,
          owner,
          TransferQuote::new(sub, sub, U128X18::ONE, 3),
        )
        .unwrap(),
        Eip712PrimaryType::TransferQuote,
      ),
      (
        NadoSignRequest::for_transfer_quote_v2(
          ChainId::INK_MAINNET,
          owner,
          TransferQuoteV2::new(sub, sub, U128X18::ONE, 4),
        )
        .unwrap(),
        Eip712PrimaryType::TransferQuote,
      ),
      (
        NadoSignRequest::for_liquidate_subaccount(
          ChainId::INK_MAINNET,
          owner,
          LiquidateSubaccount::new(sub, sub, pid, false, I128X18::ONE, 5),
        )
        .unwrap(),
        Eip712PrimaryType::LiquidateSubaccount,
      ),
      (
        NadoSignRequest::for_mint_nlp(
          ChainId::INK_MAINNET,
          owner,
          MintNlp::new(sub, U128X18::ONE, 6),
        )
        .unwrap(),
        Eip712PrimaryType::MintNlp,
      ),
      (
        NadoSignRequest::for_burn_nlp(
          ChainId::INK_MAINNET,
          owner,
          BurnNlp::new(sub, U128X18::ONE, 7),
        )
        .unwrap(),
        Eip712PrimaryType::BurnNlp,
      ),
      (
        NadoSignRequest::for_link_signer(ChainId::INK_MAINNET, owner, LinkSigner::new(sub, sub, 8)),
        Eip712PrimaryType::LinkSigner,
      ),
      (
        NadoSignRequest::for_add_order_signer(
          ChainId::INK_MAINNET,
          owner,
          AddOrderSigner::new(sub, owner, 9),
        ),
        Eip712PrimaryType::AddOrderSigner,
      ),
      (
        NadoSignRequest::for_delete_order_signer(
          ChainId::INK_MAINNET,
          owner,
          DeleteOrderSigner::new(sub, owner, 10),
        ),
        Eip712PrimaryType::DeleteOrderSigner,
      ),
      (
        NadoSignRequest::for_list_trigger_orders(
          ChainId::INK_MAINNET,
          owner,
          ListTriggerOrdersTx::new(sub, TimestampMs::new(1_700_000_000_000)),
        ),
        Eip712PrimaryType::ListTriggerOrders,
      ),
      (
        NadoSignRequest::for_dependency_update(
          ChainId::INK_MAINNET,
          owner,
          DependencyUpdate::new(sub, digest, OrderDigest::new([0x22; 32]), nonce),
        ),
        Eip712PrimaryType::DependencyUpdate,
      ),
      (
        NadoSignRequest::for_stream_authentication(
          ChainId::INK_MAINNET,
          owner,
          StreamAuthenticationTx::new(sub, TimestampMs::new(1_700_000_000_000)),
        ),
        Eip712PrimaryType::StreamAuthentication,
      ),
    ];
    for (req, expected_pt) in &reqs {
      assert_eq!(req.primary_type(), *expected_pt);
      assert_eq!(req.payload().primary_type(), *expected_pt);
      assert_eq!(req.domain().chain_id(), ChainId::INK_MAINNET);
      let rebuilt = NadoSignRequest::new(req.domain().clone(), req.payload().clone());
      assert_eq!(&rebuilt, req);
    }
    assert!(reqs[0].0.payload().is_order());
    assert!(reqs[15].0.payload().is_stream_authentication());
    assert!(
      NadoSignPayload::StreamAuthentication(StreamAuthenticationTx::new(sub, TimestampMs::new(1),))
        .try_unwrap_order()
        .is_err()
    );

    // Every pre-sign validation error path.
    let bad_appendix_order = Order::new(
      sub,
      I128X18::ONE,
      I128X18::ONE,
      TimestampSec::new(10),
      nonce,
      OrderAppendix::from_raw(2),
    );
    assert!(
      NadoSignRequest::for_order(ChainId::INK_MAINNET, pid, bad_appendix_order)
        .unwrap_err()
        .is_invalid_order_appendix()
    );
    let zero_price_order = Order::new(
      sub,
      I128X18::ZERO,
      I128X18::ONE,
      TimestampSec::new(10),
      nonce,
      OrderAppendix::DEFAULT_V1,
    );
    assert!(
      NadoSignRequest::for_order(ChainId::INK_MAINNET, pid, zero_price_order)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      NadoSignRequest::for_cancellation(
        ChainId::INK_MAINNET,
        owner,
        Cancellation::new(sub, ThinVec::empty(), ThinVec::empty(), nonce),
      )
      .unwrap_err()
      .is_invalid_parameter()
    );
    assert!(
      NadoSignRequest::for_cancellation(
        ChainId::INK_MAINNET,
        owner,
        Cancellation::new(
          sub,
          ThinVec::from_slice(&[pid]),
          ThinVec::from_slice(&[digest, digest]),
          nonce,
        ),
      )
      .unwrap_err()
      .is_invalid_parameter()
    );
    assert!(
      NadoSignRequest::for_withdraw_collateral(
        ChainId::INK_MAINNET,
        owner,
        WithdrawCollateral::new(sub, ProductId::QUOTE, TokenAmount::from_raw(0), 1),
      )
      .is_err()
    );
    assert!(
      NadoSignRequest::for_withdraw_collateral_v2(
        ChainId::INK_MAINNET,
        owner,
        WithdrawCollateralV2::new(
          sub,
          ProductId::QUOTE,
          TokenAmount::from_raw(0),
          2,
          EvmAddress::ZERO
        ),
      )
      .is_err()
    );
    assert!(
      NadoSignRequest::for_transfer_quote(
        ChainId::INK_MAINNET,
        owner,
        TransferQuote::new(sub, sub, U128X18::ZERO, 3),
      )
      .is_err()
    );
    assert!(
      NadoSignRequest::for_transfer_quote_v2(
        ChainId::INK_MAINNET,
        owner,
        TransferQuoteV2::new(sub, sub, U128X18::ZERO, 4),
      )
      .is_err()
    );
    assert!(
      NadoSignRequest::for_liquidate_subaccount(
        ChainId::INK_MAINNET,
        owner,
        LiquidateSubaccount::new(sub, sub, pid, false, I128X18::ZERO, 5),
      )
      .is_err()
    );
    assert!(
      NadoSignRequest::for_mint_nlp(
        ChainId::INK_MAINNET,
        owner,
        MintNlp::new(sub, U128X18::ZERO, 6),
      )
      .is_err()
    );
    assert!(
      NadoSignRequest::for_burn_nlp(
        ChainId::INK_MAINNET,
        owner,
        BurnNlp::new(sub, U128X18::ZERO, 7),
      )
      .is_err()
    );

    // NadoSigner default role + failing signer propagation across sign_* helpers.
    let ok_signer = OkSigner(owner);
    assert_eq!(ok_signer.signer_address(), owner);
    assert_eq!(ok_signer.role(), SignerRole::MainWallet);
    let fail_signer = FailingSigner(owner);
    assert!(
      sign_place_order(&fail_signer, ChainId::INK_MAINNET, pid, valid_order)
        .unwrap_err()
        .is_signer_failed()
    );
    assert!(
      sign_cancel_orders(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        Cancellation::new(
          sub,
          ThinVec::from_slice(&[pid]),
          ThinVec::from_slice(&[digest]),
          nonce,
        ),
      )
      .is_err()
    );
    assert!(
      sign_cancel_product_orders(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        CancellationProducts::new(sub, ThinVec::empty(), nonce),
      )
      .is_err()
    );
    assert!(
      sign_withdraw_collateral(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        WithdrawCollateral::new(
          sub,
          ProductId::QUOTE,
          TokenAmount::from_raw(1_000_000_000_000_000_000),
          1
        ),
      )
      .is_err()
    );
    assert!(
      sign_withdraw_collateral_v2(
        &fail_signer,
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
      .is_err()
    );
    assert!(
      sign_transfer_quote(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        TransferQuote::new(sub, sub, U128X18::ONE, 3),
      )
      .is_err()
    );
    assert!(
      sign_transfer_quote_v2(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        TransferQuoteV2::new(sub, sub, U128X18::ONE, 4),
        U128X18::ZERO,
      )
      .is_err()
    );
    assert!(
      sign_liquidate_subaccount(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        LiquidateSubaccount::new(sub, sub, pid, false, I128X18::ONE, 5),
      )
      .is_err()
    );
    assert!(
      sign_mint_nlp(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        MintNlp::new(sub, U128X18::ONE, 6),
      )
      .is_err()
    );
    assert!(
      sign_burn_nlp(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        BurnNlp::new(sub, U128X18::ONE, 7),
      )
      .is_err()
    );
    assert!(
      sign_link_signer(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        LinkSigner::new(sub, sub, 8)
      )
      .is_err()
    );
    assert!(
      sign_add_order_signer(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        AddOrderSigner::new(sub, owner, 9),
      )
      .is_err()
    );
    assert!(
      sign_delete_order_signer(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        DeleteOrderSigner::new(sub, owner, 10),
      )
      .is_err()
    );
    assert!(
      sign_list_trigger_orders(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        ListTriggerOrdersTx::new(sub, TimestampMs::new(1)),
      )
      .is_err()
    );
    assert!(
      sign_update_dependency(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        DependencyUpdate::new(sub, digest, OrderDigest::new([0x22; 32]), nonce),
      )
      .is_err()
    );
    assert!(
      sign_stream_authentication(
        &fail_signer,
        ChainId::INK_MAINNET,
        owner,
        StreamAuthenticationTx::new(sub, TimestampMs::new(1)),
        1,
      )
      .is_err()
    );
  }

  #[test]
  fn alloc_errors_encoded_request_and_book_basics() {
    // ApiErrorResponse all branches (Some & None error code, HTTP status flags).
    let r_429 = ApiErrorResponse::new(429, ApiError::new(None, "too many"));
    assert_eq!(r_429.status(), 429);
    assert_eq!(r_429.error().message(), "too many");
    assert_eq!(r_429.code(), None);
    assert_eq!(r_429.message(), "too many");
    assert_eq!(r_429.request_type(), None);
    assert!(r_429.is_rate_limit());
    assert!(!r_429.is_auth_error());
    assert!(!r_429.is_builder_error());
    assert!(r_429.to_string().contains("429"));

    let r_1000 = ApiErrorResponse::new(
      400,
      ApiError::new(Some(ErrorCode::RATE_LIMIT_EXCEEDED), "rl"),
    );
    assert!(r_1000.is_rate_limit());
    assert!(!r_1000.is_auth_error());
    assert!(!r_1000.is_builder_error());

    let r_401 = ApiErrorResponse::new(401, ApiError::new(None, "unauth"));
    assert!(r_401.is_auth_error());
    assert!(!r_401.is_rate_limit());

    let r_403 = ApiErrorResponse::new(403, ApiError::new(None, "forbidden"));
    assert!(r_403.is_auth_error());

    let r_sig = ApiErrorResponse::new(
      400,
      ApiError::new(Some(ErrorCode::INVALID_SIGNATURE), "bad sig"),
    );
    assert!(r_sig.is_auth_error());

    let r_bld = ApiErrorResponse::new(
      400,
      ApiError::new(Some(ErrorCode::INVALID_BUILDER), "bad builder"),
    );
    assert!(r_bld.is_builder_error());
    assert!(!r_bld.is_rate_limit());
    assert!(!r_bld.is_auth_error());

    // DecodeError, WsServerError, WsProtocolError, EncodeError::InvalidParameter, SigningError::InvalidParameter.
    let de_api = DecodeError::from(r_bld);
    let de_env = DecodeError::from(EnvelopeError::MissingData);
    let de_http = DecodeError::from(HttpStatusError::from_bytes(503, b"unavailable"));
    let de_utf8 = DecodeError::InvalidUtf8(Utf8Bytes::from_static("bad utf8"));
    assert!(de_api.is_api());
    assert!(de_env.is_envelope());
    assert!(de_http.is_http_status());
    assert!(de_utf8.is_invalid_utf8());
    for de in [&de_api, &de_env, &de_http, &de_utf8] {
      assert!(!de.to_string().is_empty());
    }

    let ws_srv = WsServerError::new(Some(5), "bad sub");
    assert_eq!(ws_srv.id(), Some(5));
    assert_eq!(ws_srv.message(), "bad sub");
    assert!(ws_srv.to_string().contains("bad sub"));

    let ws_errs = [
      WsProtocolError::from(EncodeError::InvalidParameter(Utf8Bytes::from_static("p"))),
      WsProtocolError::from(de_utf8),
      WsProtocolError::from(ws_srv),
      WsProtocolError::AuthRequired(WsStreamSpec::BestBidOffer(WsProductStream::new(
        ProductId::new(2),
      ))),
      WsProtocolError::DeflateRequired,
      WsProtocolError::SequentialRequestInFlight,
      WsProtocolError::NotConnected,
    ];
    assert!(ws_errs[0].is_encode());
    assert!(ws_errs[1].is_decode());
    assert!(ws_errs[2].is_server_error());
    assert!(ws_errs[3].is_auth_required());
    assert!(ws_errs[4].is_deflate_required());
    assert!(ws_errs[5].is_sequential_request_in_flight());
    assert!(ws_errs[6].is_not_connected());
    for err in &ws_errs {
      assert!(!err.to_string().is_empty());
    }
    let se_param = SigningError::InvalidParameter(Utf8Bytes::from_static("bad"));
    assert!(se_param.is_invalid_parameter());
    assert!(!se_param.to_string().is_empty());

    // EncodedRequest.
    let pub_req = EncodedRequest::new(
      EndpointService::GatewayV2,
      HttpMethod::Get,
      Utf8Bytes::from_static("/assets"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      RateLimitBucket::StandardIp,
      1,
      true,
    );
    assert_eq!(pub_req.service(), EndpointService::GatewayV2);
    assert_eq!(pub_req.method(), HttpMethod::Get);
    assert_eq!(pub_req.path_and_query(), "/assets");
    assert_eq!(pub_req.body(), &EncodedBody::Empty);
    assert_eq!(pub_req.auth(), AuthRequirement::Public);
    assert_eq!(pub_req.bucket(), RateLimitBucket::StandardIp);
    assert_eq!(pub_req.weight(), 1);
    assert!(pub_req.idempotent());
    assert!(!pub_req.requires_eip712_signature());

    let signed_req = EncodedRequest::new(
      EndpointService::GatewayV1,
      HttpMethod::Post,
      Utf8Bytes::from_static("/execute"),
      EncodedBody::Json(b"{}".to_vec()),
      AuthRequirement::Eip712Signed,
      RateLimitBucket::WalletExecute,
      10,
      false,
    );
    assert!(signed_req.requires_eip712_signature());

    // BookApplyOutcome predicates & L2BookState empty basics.
    assert!(BookApplyOutcome::AppliedSnapshot.is_applied_snapshot());
    assert!(BookApplyOutcome::AppliedDelta.is_applied_delta());
    assert!(BookApplyOutcome::IgnoredStale.is_ignored_stale());
    assert!(
      BookApplyOutcome::TimestampGap {
        expected_prev: nadocurl_proto::types::TimestampNs::new(1),
        received_prev: nadocurl_proto::types::TimestampNs::new(2),
      }
      .is_timestamp_gap()
    );
    assert!(BookApplyOutcome::AwaitingSnapshot.is_awaiting_snapshot());
    assert!(BookApplyOutcome::IgnoredOther.is_ignored_other());

    let mut book = L2BookState::new(ProductId::new(2));
    assert_eq!(book.product_id(), ProductId::new(2));
    assert!(book.book().is_empty());
    assert_eq!(book.last_max_timestamp(), None);
    assert!(!book.is_synced());
    assert_eq!(book.best_bid(), None);
    assert_eq!(book.best_ask(), None);
    assert_eq!(book.spread(), None);
    assert_eq!(book.mid_price(), None);
    assert!(book.top_bids(5).is_empty());
    assert!(book.top_asks(5).is_empty());
    book.reset();
    assert!(!book.is_synced());
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use nadocurl_proto::{
    BookApplyOutcome, DecodeError, EncodeError, EndpointService, GatewayWsVersion, HttpMethod,
    HttpOperation, JsonCodec, L2BookState, RateLimitBucket, SerdeJson, WsGatewayConfig,
    WsGatewaySession, WsOutbound, WsSessionEvent, WsSubscriptionConfig, WsSubscriptionSession,
    http::{
      archive::{
        GetArchiveCandlesticks, GetArchiveEdgeCandlesticks, GetArchiveEvents,
        GetArchiveFundingRate, GetArchiveFundingRates, GetArchiveIsolatedSubaccounts,
        GetArchiveMarketSnapshots, GetArchiveMatches, GetArchiveNlpSnapshots,
        GetArchiveOraclePrices, GetArchiveOrders, GetArchivePerpPrices, GetArchivePortfolio,
        GetArchiveQuotePrice, GetArchiveSequencerBacklog,
      },
      decode_gateway_response, decode_gateway_void, decode_nado_error, decode_plain_json,
      decode_rewards_response,
      execute::{
        AddOrderSignerOp, BurnNlpOp, CancelAndPlace, CancelOrders, CancelProductOrders,
        DeleteOrderSignerOp, LinkSignerOp, LiquidateSubaccountOp, MintNlpOp, PlaceOrder,
        PlaceOrders, TransferQuoteOp, TransferQuoteV2Op, WithdrawCollateralOp,
        WithdrawCollateralV2Op,
      },
      gateway::{
        EdgeQuery, GetAllProducts, GetContracts, GetDynamicFeeQuote, GetEdgeAllProducts,
        GetFeeRates, GetHealthGroups, GetInsurance, GetIsolatedPositions, GetLinkedSigner,
        GetMarketLiquidity, GetMarketPrice, GetMarketPrices, GetMaxNlpBurnable, GetMaxNlpMintable,
        GetMaxOrderSize, GetMaxWithdrawable, GetNlpLockedBalances, GetNlpPoolInfo, GetNonces,
        GetOrder, GetOrderSigners, GetOrders, GetStatus, GetSubaccountInfo, GetSymbols,
      },
      rewards::{GetPointsLeaderboard, GetRewardsSummary, GetXStocksMetadata},
      trigger::{
        CancelProductTriggerOrders, CancelTriggerOrders, ListTriggerOrders, ListTwapExecutions,
        PlaceTriggerOrder, UpdateTriggerDependency,
      },
      v2::{GetV2Assets, GetV2Contracts, GetV2OrderBook, GetV2Tickers, GetV2Trades},
    },
    types::{
      CandlestickGranularity, Empty, EvmAddress, I128X18, OrderAppendix, OrderDigest, OrderNonce,
      PositionDirection, ProductId, ProductType, SequencerStatus, SignatureHex, Subaccount, Symbol,
      ThinVec, TimestampMs, TimestampNs, TimestampSec, TriggerKind, TwapAppendixParams, U128X18,
      Utf8Bytes,
      archive::{
        ArchiveProductQuery, ArchiveProductsQuery, ArchiveSnapshotsQuery, ArchiveSubaccountQuery,
        CandlesticksQuery, EventsQuery, HistoricalOrdersQuery, MarketSnapshotsQuery, MatchesQuery,
      },
      gateway::{
        execute::{
          AddOrderSigner, AddOrderSignerExecute, BurnNlp, BurnNlpExecute, CancelAndPlaceExecute,
          CancelOrdersExecute, CancelProductOrdersExecute, Cancellation, CancellationProducts,
          DeleteOrderSigner, DeleteOrderSignerExecute, GatewayExecute, LinkSigner,
          LinkSignerExecute, LiquidateSubaccount, LiquidateSubaccountExecute, MintNlp,
          MintNlpExecute, Order, PlaceOrderExecute, PlaceOrdersExecute, TokenAmount, TransferQuote,
          TransferQuoteExecute, TransferQuoteV2, TransferQuoteV2Execute, WithdrawCollateral,
          WithdrawCollateralExecute, WithdrawCollateralV2, WithdrawCollateralV2Execute,
        },
        query::{
          Contracts, DynamicFeeQuoteQuery, FeeRatesQuery, GatewayQuery, IsolatedPositionsQuery,
          LinkedSignerQuery, MarketLiquidityQuery, MarketPriceQuery, MarketPricesQuery,
          MaxNlpQuery, MaxOrderSizeQuery, MaxWithdrawableQuery, NlpLockedBalancesQuery,
          NoncesQuery, OrderBook, OrderQuery, OrderSignersQuery, OrdersQuery, SubaccountInfoQuery,
          SymbolsQuery,
        },
      },
      rewards::{LeaderboardRankType, PointsLeaderboardQuery},
      trigger::{
        DependencyUpdate, ListTriggerOrdersQuery, ListTriggerOrdersTx, ListTwapExecutionsQuery,
        PlaceTriggerOrderExecute, PriceRequirement, PriceTriggerCriteria, TimeTriggerCriteria,
        TriggerCriteria, UpdateDependencyExecute,
      },
      ws::{
        StreamAuthenticationTx, WsBookDepthEvent, WsEvent, WsProductStream, WsStreamSpec,
        WsSubaccountStream,
      },
    },
  };
  use serde::{Serialize, de::DeserializeOwned};
  use tidecurl_utils::{HeartbeatConfig, JsonError};

  const ADDR_HEX: &str = "0x05ec92d78ed421f3d3ada77ffde167106565974e";
  const SUB_HEX: &str = "0x05ec92d78ed421f3d3ada77ffde167106565974e64656661756c740000000000";
  const DIGEST_HEX: &str = "0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
  const VALID_SIG: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

  struct NonUtf8Codec;

  impl JsonCodec for NonUtf8Codec {
    fn encode_vec<T: Serialize + ?Sized>(&self, _value: &T) -> Result<Vec<u8>, JsonError> {
      Ok(vec![0xFF, 0xFE])
    }

    fn decode_slice<T: DeserializeOwned>(&self, bytes: &[u8]) -> Result<T, JsonError> {
      SerdeJson.decode_slice(bytes)
    }
  }

  struct FailingEncodeCodec;

  impl JsonCodec for FailingEncodeCodec {
    fn encode_vec<T: Serialize + ?Sized>(&self, _value: &T) -> Result<Vec<u8>, JsonError> {
      Err(JsonError::new("encode boom"))
    }

    fn decode_slice<T: DeserializeOwned>(&self, _bytes: &[u8]) -> Result<T, JsonError> {
      Err(JsonError::new("decode boom"))
    }
  }

  #[test]
  fn http_response_decoders_full_coverage() {
    let codec = SerdeJson;

    // decode_nado_error: Gateway failure, Rewards error, plain JSON fallback, raw text, whitespace.
    let e_gw = decode_nado_error(
      400,
      br#"{"status":"failure","error":"bad order","error_code":2002}"#,
      &codec,
    );
    assert!(e_gw.is_api());
    let e_rw = decode_nado_error(404, br#"{"error":"unknown wallet"}"#, &codec);
    assert!(e_rw.is_api());
    let e_json_other = decode_nado_error(500, br#"{"other":1}"#, &codec);
    assert!(e_json_other.is_http_status());
    let e_plain = decode_nado_error(502, b"bad gateway", &codec);
    assert!(e_plain.is_http_status());
    let e_empty = decode_nado_error(504, b"   ", &codec);
    assert!(e_empty.is_http_status());

    // decode_gateway_response: ok, missing data, 200 API failure, 200 failure without message, bad json, non-2xx.
    let ok: SequencerStatus =
      decode_gateway_response(200, br#"{"status":"success","data":"active"}"#, &codec).unwrap();
    assert_eq!(ok, SequencerStatus::Active);
    assert!(
      decode_gateway_response::<_, Contracts>(200, br#"{"status":"success"}"#, &codec)
        .unwrap_err()
        .is_envelope()
    );
    assert!(
      decode_gateway_response::<_, Contracts>(
        200,
        br#"{"status":"failure","error":"nope","error_code":2000}"#,
        &codec,
      )
      .unwrap_err()
      .is_api()
    );
    assert!(
      decode_gateway_response::<_, Contracts>(200, br#"{"status":"failure"}"#, &codec)
        .unwrap_err()
        .is_envelope()
    );
    assert!(
      decode_gateway_response::<_, Contracts>(200, b"{bad", &codec)
        .unwrap_err()
        .is_json()
    );
    assert!(
      decode_gateway_response::<_, Contracts>(429, br#"{"status":"failure","error":"rl"}"#, &codec)
        .unwrap_err()
        .is_api()
    );

    // decode_gateway_void: omitted, null, {}, failure with & without error, non-2xx.
    assert_eq!(
      decode_gateway_void(200, br#"{"status":"success"}"#, &codec).unwrap(),
      Empty
    );
    assert_eq!(
      decode_gateway_void(200, br#"{"status":"success","data":null}"#, &codec).unwrap(),
      Empty
    );
    assert_eq!(
      decode_gateway_void(200, br#"{"status":"success","data":{}}"#, &codec).unwrap(),
      Empty
    );
    assert!(
      decode_gateway_void(200, br#"{"status":"failure","error":"err"}"#, &codec)
        .unwrap_err()
        .is_api()
    );
    assert!(
      decode_gateway_void(200, br#"{"status":"failure"}"#, &codec)
        .unwrap_err()
        .is_envelope()
    );
    assert!(
      decode_gateway_void(500, b"err", &codec)
        .unwrap_err()
        .is_http_status()
    );

    // decode_plain_json: ok, bad json, non-2xx.
    assert_eq!(
      decode_plain_json::<_, Empty>(200, b"{}", &codec).unwrap(),
      Empty
    );
    assert!(
      decode_plain_json::<_, Empty>(200, b"bad", &codec)
        .unwrap_err()
        .is_json()
    );
    assert!(
      decode_plain_json::<_, Empty>(500, b"err", &codec)
        .unwrap_err()
        .is_http_status()
    );

    // decode_rewards_response: ok, 200 error, 200 missing data, 200 bad json, non-2xx.
    assert_eq!(
      decode_rewards_response::<_, Empty>(200, br#"{"data":{}}"#, &codec).unwrap(),
      Empty
    );
    assert!(
      decode_rewards_response::<_, Empty>(200, br#"{"error":"bad"}"#, &codec)
        .unwrap_err()
        .is_api()
    );
    assert!(
      decode_rewards_response::<_, Empty>(200, br#"{}"#, &codec)
        .unwrap_err()
        .is_envelope()
    );
    assert!(
      decode_rewards_response::<_, Empty>(200, b"{bad", &codec)
        .unwrap_err()
        .is_json()
    );
    assert!(
      decode_rewards_response::<_, Empty>(404, br#"{"error":"missing"}"#, &codec)
        .unwrap_err()
        .is_api()
    );

    // EncodeError::Json & DecodeError::Json.
    let enc_json = EncodeError::from(JsonError::new("bad"));
    assert!(enc_json.is_json());
    assert!(!enc_json.to_string().is_empty());
    let dec_json = DecodeError::from(JsonError::new("bad"));
    assert!(dec_json.is_json());
    assert!(!dec_json.to_string().is_empty());
  }

  #[test]
  fn gateway_v1_all_25_query_operations_and_edge_coverage() {
    let codec = SerdeJson;
    let addr = EvmAddress::MAINNET_ENDPOINT;
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);
    let digest = OrderDigest::from_hex(DIGEST_HEX).unwrap();

    // EdgeQuery inner / into_inner / encode err.
    let edge = EdgeQuery::new(GetStatus::new());
    assert_eq!(edge.inner(), &GetStatus);
    assert_eq!(edge.into_inner(), GetStatus);
    assert!(
      EdgeQuery::new(GetMarketLiquidity::new(MarketLiquidityQuery::new(pid, 0)))
        .encode(&codec)
        .is_err()
    );

    // 1-2: GetStatus, GetContracts
    assert_eq!(GetStatus::new().encode(&codec).unwrap().weight(), 1);
    assert_eq!(
      GetStatus
        .decode(200, br#"{"status":"success","data":"active"}"#, &codec)
        .unwrap(),
      SequencerStatus::Active
    );
    assert_eq!(GetContracts::new().encode(&codec).unwrap().weight(), 1);
    assert_eq!(
      GetContracts
        .decode(
          200,
          format!(
            r#"{{"status":"success","data":{{"chain_id":"57073","endpoint_addr":"{ADDR_HEX}"}}}}"#
          )
          .as_bytes(),
          &codec,
        )
        .unwrap()
        .endpoint_addr(),
      addr
    );

    // 3: GetNonces
    let nonces_op = GetNonces::from(NoncesQuery::new(addr));
    assert_eq!(nonces_op.query().address(), addr);
    assert_eq!(nonces_op.encode(&codec).unwrap().weight(), 2);
    assert_eq!(
      nonces_op
        .decode(
          200,
          br#"{"status":"success","data":{"tx_nonce":"5","order_nonce":"9"}}"#,
          &codec,
        )
        .unwrap()
        .tx_nonce(),
      5
    );

    // 4: GetSymbols
    let sym_op = GetSymbols::from(SymbolsQuery::default());
    assert_eq!(sym_op.query(), &SymbolsQuery::default());
    assert_eq!(sym_op.encode(&codec).unwrap().weight(), 2);
    assert!(
      sym_op
        .decode(
          200,
          br#"{"status":"success","data":{"symbols":{}}}"#,
          &codec
        )
        .unwrap()
        .symbols()
        .is_empty()
    );

    // 5-6: GetAllProducts, GetEdgeAllProducts
    assert_eq!(GetAllProducts::new().encode(&codec).unwrap().weight(), 5);
    assert!(
      GetAllProducts
        .decode(
          200,
          br#"{"status":"success","data":{"spot_products":[],"perp_products":[]}}"#,
          &codec,
        )
        .unwrap()
        .spot_products()
        .is_empty()
    );
    assert_eq!(
      GetEdgeAllProducts::new().encode(&codec).unwrap().weight(),
      5
    );
    assert!(
      GetEdgeAllProducts
        .decode(
          200,
          br#"{"status":"success","data":{"edge_all_products":{}}}"#,
          &codec,
        )
        .unwrap()
        .edge_all_products()
        .is_empty()
    );

    // 7: GetMarketLiquidity
    let ml_op = GetMarketLiquidity::from(MarketLiquidityQuery::new(pid, 10));
    assert_eq!(ml_op.query().depth(), 10);
    assert_eq!(ml_op.encode(&codec).unwrap().weight(), 1);
    assert_eq!(
      ml_op
        .decode(
          200,
          br#"{"status":"success","data":{"bids":[],"asks":[],"timestamp":"100"}}"#,
          &codec,
        )
        .unwrap()
        .timestamp(),
      TimestampNs::new(100)
    );

    // 8-9: GetMarketPrice, GetMarketPrices
    let mp_op = GetMarketPrice::from(MarketPriceQuery::new(pid));
    assert_eq!(mp_op.query().product_id(), pid);
    assert_eq!(mp_op.encode(&codec).unwrap().weight(), 1);
    assert_eq!(
      mp_op
        .decode(
          200,
          br#"{"status":"success","data":{"product_id":2,"bid_x18":"10","ask_x18":"11"}}"#,
          &codec,
        )
        .unwrap()
        .product_id(),
      pid
    );

    let mps_op = GetMarketPrices::from(MarketPricesQuery::new(ThinVec::from_slice(&[pid])));
    assert_eq!(mps_op.query().product_ids(), &[pid]);
    assert_eq!(mps_op.encode(&codec).unwrap().weight(), 1);
    assert!(
      mps_op
        .decode(
          200,
          br#"{"status":"success","data":{"market_prices":[]}}"#,
          &codec,
        )
        .unwrap()
        .market_prices()
        .is_empty()
    );

    // 10-11: GetOrder, GetOrders (none, empty, 2 ids)
    let order_op = GetOrder::from(OrderQuery::new(pid, digest));
    assert_eq!(order_op.query().digest(), digest);
    assert_eq!(order_op.encode(&codec).unwrap().weight(), 1);
    assert_eq!(
      order_op
        .decode(
          200,
          format!(
            r#"{{"status":"success","data":{{"product_id":2,"sender":"{SUB_HEX}","price_x18":"10","amount":"5","expiration":"999","nonce":"1","unfilled_amount":"5","digest":"{DIGEST_HEX}","placed_at":100}}}}"#
          )
          .as_bytes(),
          &codec,
        )
        .unwrap()
        .digest(),
      digest
    );

    let orders_none = GetOrders::from(OrdersQuery::new(sub));
    assert_eq!(orders_none.query().sender(), sub);
    assert_eq!(orders_none.encode(&codec).unwrap().weight(), 2);
    let orders_empty = GetOrders::new(OrdersQuery::new(sub).with_product_ids(ThinVec::empty()));
    assert_eq!(orders_empty.encode(&codec).unwrap().weight(), 2);
    assert!(
      orders_none
        .decode(
          200,
          format!(r#"{{"status":"success","data":{{"sender":"{SUB_HEX}","product_orders":[]}}}}"#)
            .as_bytes(),
          &codec,
        )
        .unwrap()
        .product_orders()
        .is_empty()
    );

    // 12: GetSubaccountInfo (0 txns -> 2, 1 or more txns -> 10)
    let si0 = GetSubaccountInfo::from(SubaccountInfoQuery::new(sub));
    assert_eq!(si0.query().subaccount(), sub);
    assert_eq!(si0.encode(&codec).unwrap().weight(), 2);
    let si2 = GetSubaccountInfo::new(SubaccountInfoQuery::new(sub).with_txns(ThinVec::from_slice(
      &[Utf8Bytes::from_static("{}"), Utf8Bytes::from_static("{}")],
    )));
    assert_eq!(si2.encode(&codec).unwrap().weight(), 10);
    assert!(
      !si0
        .decode(
          200,
          format!(
            r#"{{"status":"success","data":{{"subaccount":"{SUB_HEX}","exists":false,"healths":[{{"assets":"0","liabilities":"0","health":"0"}},{{"assets":"0","liabilities":"0","health":"0"}},{{"assets":"0","liabilities":"0","health":"0"}}],"spot_count":0,"perp_count":0,"spot_balances":[],"perp_balances":[],"spot_products":[],"perp_products":[]}}}}"#
          )
          .as_bytes(),
          &codec,
        )
        .unwrap()
        .exists()
    );

    // 13-25: remaining Gateway query ops.
    let iso_op = GetIsolatedPositions::from(IsolatedPositionsQuery::new(sub));
    assert_eq!(iso_op.query().subaccount(), sub);
    assert_eq!(iso_op.encode(&codec).unwrap().weight(), 10);
    assert!(
      iso_op
        .decode(
          200,
          br#"{"status":"success","data":{"isolated_positions":[]}}"#,
          &codec,
        )
        .unwrap()
        .isolated_positions()
        .is_empty()
    );

    let mos_op = GetMaxOrderSize::from(MaxOrderSizeQuery::new(
      sub,
      pid,
      I128X18::ONE,
      PositionDirection::Long,
    ));
    assert_eq!(mos_op.query().product_id(), pid);
    assert_eq!(mos_op.encode(&codec).unwrap().weight(), 5);
    assert_eq!(
      mos_op
        .decode(
          200,
          br#"{"status":"success","data":{"max_order_size":"10"}}"#,
          &codec
        )
        .unwrap()
        .max_order_size()
        .raw(),
      10
    );

    let mw_op = GetMaxWithdrawable::from(MaxWithdrawableQuery::new(sub, ProductId::QUOTE));
    assert_eq!(mw_op.query().product_id(), ProductId::QUOTE);
    assert_eq!(mw_op.encode(&codec).unwrap().weight(), 5);
    assert_eq!(
      mw_op
        .decode(
          200,
          br#"{"status":"success","data":{"max_withdrawable":"20"}}"#,
          &codec,
        )
        .unwrap()
        .max_withdrawable()
        .raw(),
      20
    );

    let mnm_op = GetMaxNlpMintable::from(MaxNlpQuery::new(sub));
    assert_eq!(mnm_op.query().sender(), sub);
    assert_eq!(mnm_op.encode(&codec).unwrap().weight(), 20);
    assert_eq!(
      mnm_op
        .decode(
          200,
          br#"{"status":"success","data":{"max_quote_amount":"30"}}"#,
          &codec,
        )
        .unwrap()
        .max_quote_amount(),
      Some(I128X18::from_raw(30))
    );

    let mnb_op = GetMaxNlpBurnable::from(MaxNlpQuery::new(sub));
    assert_eq!(mnb_op.query().sender(), sub);
    assert_eq!(mnb_op.encode(&codec).unwrap().weight(), 20);
    assert_eq!(
      mnb_op
        .decode(
          200,
          br#"{"status":"success","data":{"max_nlp_amount":"40"}}"#,
          &codec,
        )
        .unwrap()
        .max_nlp_amount(),
      Some(I128X18::from_raw(40))
    );

    assert_eq!(GetNlpPoolInfo::new().encode(&codec).unwrap().weight(), 20);
    assert!(
      GetNlpPoolInfo
        .decode(
          200,
          br#"{"status":"success","data":{"nlp_pools":[]}}"#,
          &codec
        )
        .unwrap()
        .nlp_pools()
        .is_empty()
    );

    let nlb_op = GetNlpLockedBalances::from(NlpLockedBalancesQuery::new(sub));
    assert_eq!(nlb_op.query().subaccount(), sub);
    assert_eq!(nlb_op.encode(&codec).unwrap().weight(), 20);
    assert_eq!(
      nlb_op
        .decode(
          200,
          br#"{"status":"success","data":{"balance_locked":{"product_id":11,"balance":{"amount":"0"}},"balance_unlocked":{"product_id":11,"balance":{"amount":"0"}},"locked_balances":[]}}"#,
          &codec,
        )
        .unwrap()
        .balance_locked()
        .balance()
        .amount(),
      I128X18::ZERO
    );

    let fr_op = GetFeeRates::from(FeeRatesQuery::new(sub));
    assert_eq!(fr_op.query().sender(), sub);
    assert_eq!(fr_op.encode(&codec).unwrap().weight(), 2);
    assert_eq!(
      fr_op
        .decode(
          200,
          br#"{"status":"success","data":{"taker_fee_rates_x18":[],"maker_fee_rates_x18":[],"liquidation_sequencer_fee":"0","health_check_sequencer_fee":"0","taker_sequencer_fee":"0","withdraw_sequencer_fees":[]}}"#,
          &codec,
        )
        .unwrap()
        .fee_tier(),
      None
    );

    let dfq_op = GetDynamicFeeQuote::from(DynamicFeeQuoteQuery::withdrawal(sub, ProductId::QUOTE));
    assert_eq!(dfq_op.query().product_id(), Some(ProductId::QUOTE));
    assert_eq!(dfq_op.encode(&codec).unwrap().weight(), 2);
    assert_eq!(
      dfq_op
        .decode(
          200,
          br#"{"status":"success","data":{"required_fee_x18":"1","fee_cap_x18":"2","pressure_x18":"3"}}"#,
          &codec,
        )
        .unwrap()
        .required_fee_x18()
        .raw(),
      1
    );

    assert_eq!(GetHealthGroups::new().encode(&codec).unwrap().weight(), 2);
    assert!(
      GetHealthGroups
        .decode(
          200,
          br#"{"status":"success","data":{"health_groups":[]}}"#,
          &codec,
        )
        .unwrap()
        .health_groups()
        .is_empty()
    );

    let ls_op = GetLinkedSigner::from(LinkedSignerQuery::new(sub));
    assert_eq!(ls_op.query().subaccount(), sub);
    assert_eq!(ls_op.encode(&codec).unwrap().weight(), 5);
    assert_eq!(
      ls_op
        .decode(
          200,
          format!(r#"{{"status":"success","data":{{"linked_signer":"{ADDR_HEX}"}}}}"#).as_bytes(),
          &codec,
        )
        .unwrap()
        .linked_signer(),
      addr
    );

    let os_op = GetOrderSigners::from(OrderSignersQuery::new(sub));
    assert_eq!(os_op.query().subaccount(), sub);
    assert_eq!(os_op.encode(&codec).unwrap().weight(), 5);
    assert!(
      os_op
        .decode(
          200,
          br#"{"status":"success","data":{"order_signers":[]}}"#,
          &codec,
        )
        .unwrap()
        .order_signers()
        .is_empty()
    );

    assert_eq!(GetInsurance::new().encode(&codec).unwrap().weight(), 2);
    assert_eq!(
      GetInsurance
        .decode(
          200,
          br#"{"status":"success","data":{"insurance":"7"}}"#,
          &codec
        )
        .unwrap()
        .insurance()
        .raw(),
      7
    );
  }

  #[test]
  fn gateway_v1_all_15_execute_operations_coverage() {
    let codec = SerdeJson;
    let addr = EvmAddress::MAINNET_ENDPOINT;
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);
    let digest = OrderDigest::from_hex(DIGEST_HEX).unwrap();
    let nonce = OrderNonce::new(1);
    let sig = SignatureHex::from_static(VALID_SIG);
    let bad_sig = SignatureHex::from_static("not-hex");
    let order = Order::new(
      sub,
      I128X18::from_whole(50_000),
      I128X18::ONE,
      TimestampSec::new(1_800_000_000),
      nonce,
      OrderAppendix::DEFAULT_V1,
    );

    // PlaceOrder validation errors + From/getter.
    let po_exec = PlaceOrderExecute::new(pid, order, sig.clone());
    let po_op = PlaceOrder::from(po_exec.clone());
    assert_eq!(po_op.execute().product_id(), pid);
    assert!(
      PlaceOrder::new(PlaceOrderExecute::new(
        pid,
        Order::new(
          sub,
          I128X18::ONE,
          I128X18::ONE,
          TimestampSec::new(1),
          nonce,
          OrderAppendix::from_raw(2)
        ),
        sig.clone(),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_order_appendix()
    );
    assert!(
      PlaceOrder::new(PlaceOrderExecute::new(
        pid,
        Order::new(
          sub,
          I128X18::ZERO,
          I128X18::ONE,
          TimestampSec::new(1),
          nonce,
          OrderAppendix::DEFAULT_V1
        ),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      PlaceOrder::new(PlaceOrderExecute::new(
        pid,
        Order::new(
          sub,
          I128X18::ONE,
          I128X18::ZERO,
          TimestampSec::new(1),
          nonce,
          OrderAppendix::DEFAULT_V1
        ),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      PlaceOrder::new(PlaceOrderExecute::new(pid, order, bad_sig.clone()))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_signature_hex()
    );

    // PlaceOrders: valid combined weight (1 + 20 = 21) + decode + inner validation error.
    let po_no_lev = PlaceOrderExecute::new(pid, order, sig.clone()).with_spot_leverage(false);
    let batch = PlaceOrders::from(PlaceOrdersExecute::new(ThinVec::from_slice(&[
      po_exec.clone(),
      po_no_lev,
    ])));
    assert_eq!(batch.execute().orders().len(), 2);
    assert_eq!(batch.encode(&codec).unwrap().weight(), 21);
    let results = batch
      .decode(
        200,
        format!(
          r#"{{"status":"success","data":{{"place_orders":[{{"digest":"{DIGEST_HEX}"}}]}}}}"#
        )
        .as_bytes(),
        &codec,
      )
      .unwrap();
    assert_eq!(results.place_orders().len(), 2);
    assert_eq!(results.place_orders()[0].digest(), Some(digest));
    assert!(results.place_orders()[1].is_missing());
    assert!(
      PlaceOrders::new(PlaceOrdersExecute::new(ThinVec::from_slice(&[
        PlaceOrderExecute::new(pid, order, bad_sig.clone()),
      ])))
      .encode(&codec)
      .is_err()
    );

    // CancelOrders: valid + empty + mismatch + bad sig + decode.
    let cancel_tx = Cancellation::new(
      sub,
      ThinVec::from_slice(&[pid]),
      ThinVec::from_slice(&[digest]),
      nonce,
    );
    let cancel_op = CancelOrders::from(CancelOrdersExecute::new(cancel_tx.clone(), sig.clone()));
    assert_eq!(cancel_op.execute().tx().sender(), sub);
    assert!(
      cancel_op
        .decode(
          200,
          br#"{"status":"success","data":{"cancelled_orders":[]}}"#,
          &codec,
        )
        .unwrap()
        .cancelled_orders()
        .is_empty()
    );
    assert!(
      CancelOrders::new(CancelOrdersExecute::new(
        Cancellation::new(sub, ThinVec::empty(), ThinVec::empty(), nonce),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      CancelOrders::new(CancelOrdersExecute::new(
        Cancellation::new(
          sub,
          ThinVec::from_slice(&[pid]),
          ThinVec::from_slice(&[digest, digest]),
          nonce,
        ),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      CancelOrders::new(CancelOrdersExecute::new(cancel_tx.clone(), bad_sig.clone()))
        .encode(&codec)
        .is_err()
    );

    // CancelProductOrders: non-empty (2 -> weight 10) + bad sig + decode.
    let cpo_op = CancelProductOrders::from(CancelProductOrdersExecute::new(
      CancellationProducts::new(sub, ThinVec::from_slice(&[pid, ProductId::new(4)]), nonce),
      sig.clone(),
    ));
    assert_eq!(cpo_op.execute().tx().product_ids().len(), 2);
    assert_eq!(cpo_op.encode(&codec).unwrap().weight(), 10);
    assert!(
      cpo_op
        .decode(
          200,
          br#"{"status":"success","data":{"cancelled_orders":[]}}"#,
          &codec,
        )
        .unwrap()
        .cancelled_orders()
        .is_empty()
    );
    assert!(
      CancelProductOrders::new(CancelProductOrdersExecute::new(
        CancellationProducts::new(sub, ThinVec::empty(), nonce),
        bad_sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );

    // CancelAndPlace: valid + empty + mismatch + bad cancel sig + bad place order + decode.
    let cap_op = CancelAndPlace::from(CancelAndPlaceExecute::new(
      cancel_tx.clone(),
      sig.clone(),
      po_exec.clone(),
    ));
    assert_eq!(cap_op.execute().place_order().product_id(), pid);
    assert_eq!(
      cap_op
        .decode(
          200,
          format!(r#"{{"status":"success","data":{{"digest":"{DIGEST_HEX}"}}}}"#).as_bytes(),
          &codec,
        )
        .unwrap()
        .digest(),
      digest
    );
    assert!(
      CancelAndPlace::new(CancelAndPlaceExecute::new(
        Cancellation::new(sub, ThinVec::empty(), ThinVec::empty(), nonce),
        sig.clone(),
        po_exec.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      CancelAndPlace::new(CancelAndPlaceExecute::new(
        Cancellation::new(
          sub,
          ThinVec::from_slice(&[pid]),
          ThinVec::from_slice(&[digest, digest]),
          nonce,
        ),
        sig.clone(),
        po_exec.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      CancelAndPlace::new(CancelAndPlaceExecute::new(
        cancel_tx.clone(),
        bad_sig.clone(),
        po_exec,
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      CancelAndPlace::new(CancelAndPlaceExecute::new(
        cancel_tx,
        sig.clone(),
        PlaceOrderExecute::new(pid, order, bad_sig.clone()),
      ))
      .encode(&codec)
      .is_err()
    );

    // ALL 10 void execute ops (valid encode + decode + zero-amount err + bad-sig err).
    let wc = WithdrawCollateralOp::from(WithdrawCollateralExecute::new(
      WithdrawCollateral::new(
        sub,
        ProductId::QUOTE,
        TokenAmount::from_raw(1_000_000_000_000_000_000),
        1,
      ),
      sig.clone(),
    ));
    assert_eq!(wc.execute().tx().nonce(), 1);
    assert_eq!(wc.encode(&codec).unwrap().weight(), 10);
    assert_eq!(
      wc.decode(200, br#"{"status":"success"}"#, &codec).unwrap(),
      Empty
    );
    assert!(
      WithdrawCollateralOp::new(WithdrawCollateralExecute::new(
        WithdrawCollateral::new(sub, ProductId::QUOTE, TokenAmount::from_raw(0), 1),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );

    let wc2 = WithdrawCollateralV2Op::from(WithdrawCollateralV2Execute::new(
      WithdrawCollateralV2::new(
        sub,
        ProductId::QUOTE,
        TokenAmount::from_raw(1_000_000_000_000_000_000),
        2,
        EvmAddress::ZERO,
      ),
      sig.clone(),
    ));
    assert_eq!(wc2.execute().tx().nonce(), 2);
    assert_eq!(wc2.encode(&codec).unwrap().weight(), 10);
    assert_eq!(
      wc2.decode(200, br#"{"status":"success"}"#, &codec).unwrap(),
      Empty
    );
    assert!(
      WithdrawCollateralV2Op::new(WithdrawCollateralV2Execute::new(
        WithdrawCollateralV2::new(
          sub,
          ProductId::QUOTE,
          TokenAmount::from_raw(0),
          2,
          EvmAddress::ZERO
        ),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );

    let tq = TransferQuoteOp::from(TransferQuoteExecute::new(
      TransferQuote::new(sub, sub, U128X18::ONE, 3),
      sig.clone(),
    ));
    assert_eq!(tq.execute().tx().nonce(), 3);
    assert_eq!(tq.encode(&codec).unwrap().weight(), 10);
    assert_eq!(
      tq.decode(200, br#"{"status":"success"}"#, &codec).unwrap(),
      Empty
    );
    assert!(
      TransferQuoteOp::new(TransferQuoteExecute::new(
        TransferQuote::new(sub, sub, U128X18::ZERO, 3),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );

    let tq2 = TransferQuoteV2Op::from(TransferQuoteV2Execute::new(
      TransferQuoteV2::new(sub, sub, U128X18::ONE, 4),
      sig.clone(),
      U128X18::ZERO,
    ));
    assert_eq!(tq2.execute().tx().nonce(), 4);
    assert_eq!(tq2.encode(&codec).unwrap().weight(), 10);
    assert_eq!(
      tq2.decode(200, br#"{"status":"success"}"#, &codec).unwrap(),
      Empty
    );
    assert!(
      TransferQuoteV2Op::new(TransferQuoteV2Execute::new(
        TransferQuoteV2::new(sub, sub, U128X18::ZERO, 4),
        sig.clone(),
        U128X18::ZERO,
      ))
      .encode(&codec)
      .is_err()
    );

    let liq = LiquidateSubaccountOp::from(LiquidateSubaccountExecute::new(
      LiquidateSubaccount::new(sub, sub, pid, false, I128X18::ONE, 5),
      sig.clone(),
    ));
    assert_eq!(liq.execute().tx().nonce(), 5);
    assert_eq!(liq.encode(&codec).unwrap().weight(), 20);
    assert_eq!(
      liq.decode(200, br#"{"status":"success"}"#, &codec).unwrap(),
      Empty
    );
    assert!(
      LiquidateSubaccountOp::new(LiquidateSubaccountExecute::new(
        LiquidateSubaccount::new(sub, sub, pid, false, I128X18::ZERO, 5),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );

    let mint = MintNlpOp::from(MintNlpExecute::new(
      MintNlp::new(sub, U128X18::ONE, 6),
      sig.clone(),
    ));
    assert_eq!(mint.execute().tx().nonce(), 6);
    assert_eq!(mint.encode(&codec).unwrap().weight(), 10);
    assert_eq!(
      mint
        .decode(200, br#"{"status":"success"}"#, &codec)
        .unwrap(),
      Empty
    );
    assert!(
      MintNlpOp::new(MintNlpExecute::new(
        MintNlp::new(sub, U128X18::ZERO, 6),
        sig.clone()
      ))
      .encode(&codec)
      .is_err()
    );

    let burn = BurnNlpOp::from(BurnNlpExecute::new(
      BurnNlp::new(sub, U128X18::ONE, 7),
      sig.clone(),
    ));
    assert_eq!(burn.execute().tx().nonce(), 7);
    assert_eq!(burn.encode(&codec).unwrap().weight(), 10);
    assert_eq!(
      burn
        .decode(200, br#"{"status":"success"}"#, &codec)
        .unwrap(),
      Empty
    );
    assert!(
      BurnNlpOp::new(BurnNlpExecute::new(
        BurnNlp::new(sub, U128X18::ZERO, 7),
        sig.clone()
      ))
      .encode(&codec)
      .is_err()
    );

    let link = LinkSignerOp::from(LinkSignerExecute::new(
      LinkSigner::new(sub, sub, 8),
      sig.clone(),
    ));
    assert_eq!(link.execute().tx().nonce(), 8);
    assert_eq!(link.encode(&codec).unwrap().weight(), 30);
    assert_eq!(
      link
        .decode(200, br#"{"status":"success"}"#, &codec)
        .unwrap(),
      Empty
    );
    assert!(
      LinkSignerOp::new(LinkSignerExecute::new(
        LinkSigner::new(sub, sub, 8),
        bad_sig
      ))
      .encode(&codec)
      .is_err()
    );

    let add_os = AddOrderSignerOp::from(AddOrderSignerExecute::new(
      AddOrderSigner::new(sub, addr, 9),
      sig.clone(),
    ));
    assert_eq!(add_os.execute().tx().nonce(), 9);
    assert_eq!(add_os.encode(&codec).unwrap().weight(), 30);
    assert_eq!(
      add_os
        .decode(200, br#"{"status":"success"}"#, &codec)
        .unwrap(),
      Empty
    );

    let del_os = DeleteOrderSignerOp::from(DeleteOrderSignerExecute::new(
      DeleteOrderSigner::new(sub, addr, 10),
      sig,
    ));
    assert_eq!(del_os.execute().tx().nonce(), 10);
    assert_eq!(del_os.encode(&codec).unwrap().weight(), 30);
    assert_eq!(
      del_os
        .decode(200, br#"{"status":"success"}"#, &codec)
        .unwrap(),
      Empty
    );
  }

  #[test]
  fn archive_v1_all_15_operations_coverage() {
    let codec = SerdeJson;
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);

    // 1-2: Candlesticks & EdgeCandlesticks (valid + limit 0 error + decode).
    let c_op = GetArchiveCandlesticks::from(
      CandlesticksQuery::new(pid, CandlestickGranularity::OneHour).with_limit(5),
    );
    assert_eq!(c_op.query().product_id(), pid);
    assert_eq!(c_op.encode(&codec).unwrap().weight(), 2);
    assert!(
      c_op
        .decode(200, br#"{"candlesticks":[]}"#, &codec)
        .unwrap()
        .candlesticks()
        .is_empty()
    );
    assert!(
      GetArchiveCandlesticks::new(
        CandlesticksQuery::new(pid, CandlestickGranularity::OneHour).with_limit(0),
      )
      .encode(&codec)
      .is_err()
    );

    let ec_op = GetArchiveEdgeCandlesticks::from(
      CandlesticksQuery::new(pid, CandlestickGranularity::OneMinute).with_limit(5),
    );
    assert_eq!(ec_op.query().product_id(), pid);
    assert_eq!(
      ec_op.encode(&codec).unwrap().bucket(),
      RateLimitBucket::EdgeIp
    );
    assert!(
      ec_op
        .decode(200, br#"{"candlesticks":[]}"#, &codec)
        .unwrap()
        .candlesticks()
        .is_empty()
    );
    assert!(
      GetArchiveEdgeCandlesticks::new(
        CandlesticksQuery::new(pid, CandlestickGranularity::OneMinute).with_limit(0),
      )
      .encode(&codec)
      .is_err()
    );

    // 3-5: Orders, Matches, Events.
    let ord_op = GetArchiveOrders::from(HistoricalOrdersQuery::default());
    assert_eq!(ord_op.query(), &HistoricalOrdersQuery::default());
    assert_eq!(
      ord_op.encode(&codec).unwrap().service(),
      EndpointService::ArchiveV1
    );
    assert!(
      ord_op
        .decode(200, br#"{"orders":[]}"#, &codec)
        .unwrap()
        .orders()
        .is_empty()
    );

    let mat_op = GetArchiveMatches::from(MatchesQuery::default());
    assert_eq!(mat_op.query(), &MatchesQuery::default());
    assert_eq!(mat_op.encode(&codec).unwrap().weight(), 2);
    assert!(
      mat_op
        .decode(200, br#"{"matches":[],"txs":[]}"#, &codec)
        .unwrap()
        .matches()
        .is_empty()
    );

    let ev_op = GetArchiveEvents::from(EventsQuery::default());
    assert_eq!(ev_op.query(), &EventsQuery::default());
    assert_eq!(ev_op.encode(&codec).unwrap().weight(), 2);
    assert!(
      ev_op
        .decode(200, br#"{"events":[],"txs":[]}"#, &codec)
        .unwrap()
        .events()
        .is_empty()
    );

    // 6-9: FundingRate, FundingRates, OraclePrices, PerpPrices.
    let fr_op = GetArchiveFundingRate::from(ArchiveProductQuery::new(pid));
    assert_eq!(fr_op.query().product_id(), pid);
    assert_eq!(fr_op.encode(&codec).unwrap().weight(), 1);
    assert_eq!(
      fr_op
        .decode(
          200,
          br#"{"product_id":2,"funding_rate_x18":"1","update_time":"100"}"#,
          &codec,
        )
        .unwrap()
        .product_id(),
      pid
    );

    let frs_op =
      GetArchiveFundingRates::from(ArchiveProductsQuery::new(ThinVec::from_slice(&[pid])));
    assert_eq!(frs_op.query().product_ids(), &[pid]);
    assert_eq!(frs_op.encode(&codec).unwrap().weight(), 1);
    assert!(
      frs_op
        .decode(200, b"{}", &codec)
        .unwrap()
        .funding_rates()
        .is_empty()
    );
    assert!(
      GetArchiveFundingRates::new(ArchiveProductsQuery::new(ThinVec::empty()))
        .encode(&codec)
        .is_err()
    );

    let op_op =
      GetArchiveOraclePrices::from(ArchiveProductsQuery::new(ThinVec::from_slice(&[pid])));
    assert_eq!(op_op.query().product_ids(), &[pid]);
    assert_eq!(
      op_op.encode(&codec).unwrap().bucket(),
      RateLimitBucket::EdgeIp
    );
    assert!(
      op_op
        .decode(200, br#"{"prices":[]}"#, &codec)
        .unwrap()
        .prices()
        .is_empty()
    );
    assert!(
      GetArchiveOraclePrices::new(ArchiveProductsQuery::new(ThinVec::empty()))
        .encode(&codec)
        .is_err()
    );

    let pp_op = GetArchivePerpPrices::from(ArchiveProductsQuery::new(ThinVec::from_slice(&[pid])));
    assert_eq!(pp_op.query().product_ids(), &[pid]);
    assert_eq!(
      pp_op.encode(&codec).unwrap().bucket(),
      RateLimitBucket::EdgeIp
    );
    assert!(
      pp_op
        .decode(200, b"{}", &codec)
        .unwrap()
        .perp_prices()
        .is_empty()
    );
    assert!(
      GetArchivePerpPrices::new(ArchiveProductsQuery::new(ThinVec::empty()))
        .encode(&codec)
        .is_err()
    );

    // 10-15: MarketSnapshots, NlpSnapshots, Portfolio, IsolatedSubaccounts, QuotePrice, SequencerBacklog.
    let ms_op =
      GetArchiveMarketSnapshots::from(MarketSnapshotsQuery::new(ArchiveSnapshotsQuery::new(3_600)));
    assert_eq!(ms_op.query().interval().granularity(), 3_600);
    assert_eq!(ms_op.encode(&codec).unwrap().weight(), 2);
    assert!(
      ms_op
        .decode(200, br#"{"snapshots":[]}"#, &codec)
        .unwrap()
        .snapshots()
        .is_empty()
    );

    let nlp_op = GetArchiveNlpSnapshots::from(ArchiveSnapshotsQuery::new(3_600));
    assert_eq!(nlp_op.query().granularity(), 3_600);
    assert_eq!(nlp_op.encode(&codec).unwrap().weight(), 2);
    assert!(
      nlp_op
        .decode(200, br#"{"snapshots":[]}"#, &codec)
        .unwrap()
        .snapshots()
        .is_empty()
    );
    assert!(
      GetArchiveNlpSnapshots::new(ArchiveSnapshotsQuery::new(0))
        .encode(&codec)
        .is_err()
    );

    let port_op = GetArchivePortfolio::from(ArchiveSubaccountQuery::new(sub));
    assert_eq!(port_op.query().subaccount(), sub);
    assert_eq!(port_op.encode(&codec).unwrap().weight(), 5);
    assert!(
      port_op
        .decode(200, b"[]", &codec)
        .unwrap()
        .periods()
        .is_empty()
    );

    let iso_op = GetArchiveIsolatedSubaccounts::from(ArchiveSubaccountQuery::new(sub));
    assert_eq!(iso_op.query().subaccount(), sub);
    assert_eq!(iso_op.encode(&codec).unwrap().weight(), 2);
    assert!(
      iso_op
        .decode(200, br#"{"isolated_subaccounts":[]}"#, &codec)
        .unwrap()
        .isolated_subaccounts()
        .is_empty()
    );

    assert_eq!(
      GetArchiveQuotePrice::new().encode(&codec).unwrap().bucket(),
      RateLimitBucket::EdgeIp
    );
    assert_eq!(
      GetArchiveQuotePrice
        .decode(200, br#"{"price_x18":"1000000000000000000"}"#, &codec)
        .unwrap()
        .price_x18(),
      I128X18::ONE
    );

    assert_eq!(
      GetArchiveSequencerBacklog::new()
        .encode(&codec)
        .unwrap()
        .weight(),
      1
    );
    assert_eq!(
      GetArchiveSequencerBacklog
        .decode(
          200,
          br#"{"total_txs":10,"total_submissions":9,"backlog_size":1,"updated_at":"100"}"#,
          &codec,
        )
        .unwrap()
        .backlog_size(),
      1
    );
  }

  #[test]
  fn trigger_v1_v2_and_rewards_all_operations_coverage() {
    let codec = SerdeJson;
    let addr = EvmAddress::MAINNET_ENDPOINT;
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let pid = ProductId::new(2);
    let digest = OrderDigest::from_hex(DIGEST_HEX).unwrap();
    let nonce = OrderNonce::new(1);
    let sig = SignatureHex::from_static(VALID_SIG);
    let bad_sig = SignatureHex::from_static("bad");

    let price_app = OrderAppendix::builder()
      .trigger_kind(TriggerKind::Price)
      .try_build()
      .unwrap();
    let twap_app = OrderAppendix::builder()
      .twap(true, TwapAppendixParams::new(4, 1_000))
      .try_build()
      .unwrap();
    let mk_order = |price: I128X18, amt: I128X18, app: OrderAppendix| {
      Order::new(
        sub,
        price,
        amt,
        TimestampSec::new(1_800_000_000),
        nonce,
        app,
      )
    };

    // PlaceTriggerOrder: valid price trigger + valid RandomizedTwap + all validation errors.
    let valid_price_trig = PlaceTriggerOrder::from(PlaceTriggerOrderExecute::new(
      pid,
      mk_order(I128X18::from_whole(50_000), I128X18::ONE, price_app),
      TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
        PriceRequirement::OraclePriceAbove(I128X18::from_whole(51_000)),
      )),
      sig.clone(),
    ));
    assert_eq!(valid_price_trig.execute().product_id(), pid);
    assert_eq!(valid_price_trig.encode(&codec).unwrap().weight(), 1);
    assert_eq!(
      valid_price_trig
        .decode(
          200,
          format!(r#"{{"status":"success","data":{{"digest":"{DIGEST_HEX}"}}}}"#).as_bytes(),
          &codec
        )
        .unwrap()
        .digest(),
      digest
    );

    // Validation errors on PlaceTriggerOrder:
    // 1) bad appendix, 2) TriggerKind::None, 3) interval == 0, 4) TimeTrigger + Price appendix,
    // 5) TWAP appendix + PriceAbove, 6) price <= 0, 7) amount == 0, 8) invalid sig.
    assert!(
      PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
        pid,
        mk_order(I128X18::ONE, I128X18::ONE, OrderAppendix::from_raw(2)),
        TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
          PriceRequirement::OraclePriceAbove(I128X18::ONE)
        )),
        sig.clone(),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_order_appendix()
    );
    assert!(
      PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
        pid,
        mk_order(I128X18::ONE, I128X18::ONE, OrderAppendix::DEFAULT_V1),
        TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
          PriceRequirement::OraclePriceAbove(I128X18::ONE)
        )),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
        pid,
        mk_order(I128X18::ONE, I128X18::ONE, twap_app),
        TriggerCriteria::TimeTrigger(TimeTriggerCriteria::new(0)),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
        pid,
        mk_order(I128X18::ONE, I128X18::ONE, price_app),
        TriggerCriteria::TimeTrigger(TimeTriggerCriteria::new(60)),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
        pid,
        mk_order(I128X18::ONE, I128X18::ONE, twap_app),
        TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
          PriceRequirement::OraclePriceAbove(I128X18::ONE)
        )),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
        pid,
        mk_order(I128X18::ZERO, I128X18::ONE, price_app),
        TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
          PriceRequirement::OraclePriceAbove(I128X18::ONE)
        )),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
        pid,
        mk_order(I128X18::ONE, I128X18::ZERO, price_app),
        TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
          PriceRequirement::OraclePriceAbove(I128X18::ONE)
        )),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      PlaceTriggerOrder::new(PlaceTriggerOrderExecute::new(
        pid,
        mk_order(I128X18::ONE, I128X18::ONE, price_app),
        TriggerCriteria::PriceTrigger(PriceTriggerCriteria::new(
          PriceRequirement::OraclePriceAbove(I128X18::ONE)
        )),
        bad_sig.clone(),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_signature_hex()
    );

    // CancelTriggerOrders, CancelProductTriggerOrders, UpdateTriggerDependency, ListTriggerOrders, ListTwapExecutions.
    let cto = CancelTriggerOrders::from(CancelOrdersExecute::new(
      Cancellation::new(
        sub,
        ThinVec::from_slice(&[pid]),
        ThinVec::from_slice(&[digest]),
        nonce,
      ),
      sig.clone(),
    ));
    assert_eq!(cto.execute().tx().sender(), sub);
    assert_eq!(cto.encode(&codec).unwrap().weight(), 1);
    assert!(
      cto
        .decode(
          200,
          br#"{"status":"success","data":{"cancelled_orders":[]}}"#,
          &codec,
        )
        .unwrap()
        .unwrap()
        .cancelled_orders()
        .unwrap()
        .is_empty()
    );
    assert!(
      CancelTriggerOrders::new(CancelOrdersExecute::new(
        Cancellation::new(sub, ThinVec::empty(), ThinVec::empty(), nonce),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      CancelTriggerOrders::new(CancelOrdersExecute::new(
        Cancellation::new(
          sub,
          ThinVec::from_slice(&[pid]),
          ThinVec::from_slice(&[digest, digest]),
          nonce,
        ),
        sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      CancelTriggerOrders::new(CancelOrdersExecute::new(
        Cancellation::new(
          sub,
          ThinVec::from_slice(&[pid]),
          ThinVec::from_slice(&[digest]),
          nonce,
        ),
        bad_sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );

    let cpto_all = CancelProductTriggerOrders::from(CancelProductOrdersExecute::new(
      CancellationProducts::new(sub, ThinVec::empty(), nonce),
      sig.clone(),
    ));
    assert_eq!(cpto_all.execute().tx().sender(), sub);
    assert_eq!(cpto_all.encode(&codec).unwrap().weight(), 50);
    let cpto_one = CancelProductTriggerOrders::new(CancelProductOrdersExecute::new(
      CancellationProducts::new(sub, ThinVec::from_slice(&[pid]), nonce),
      sig.clone(),
    ));
    assert_eq!(cpto_one.encode(&codec).unwrap().weight(), 5);
    assert!(
      cpto_one
        .decode(
          200,
          br#"{"status":"success","data":{"cancelled_orders":[]}}"#,
          &codec,
        )
        .unwrap()
        .unwrap()
        .cancelled_orders()
        .unwrap()
        .is_empty()
    );
    assert!(
      CancelProductTriggerOrders::new(CancelProductOrdersExecute::new(
        CancellationProducts::new(sub, ThinVec::empty(), nonce),
        bad_sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );

    let utd = UpdateTriggerDependency::from(UpdateDependencyExecute::new(
      DependencyUpdate::new(sub, digest, OrderDigest::new([0x22; 32]), nonce),
      sig.clone(),
    ));
    assert_eq!(utd.execute().tx().old_digest(), digest);
    assert_eq!(utd.encode(&codec).unwrap().weight(), 1);
    assert_eq!(
      utd.decode(200, br#"{"status":"success"}"#, &codec).unwrap(),
      Empty
    );
    assert!(
      UpdateTriggerDependency::new(UpdateDependencyExecute::new(
        DependencyUpdate::new(sub, digest, OrderDigest::new([0x22; 32]), nonce),
        bad_sig.clone(),
      ))
      .encode(&codec)
      .is_err()
    );

    let lto = ListTriggerOrders::from(ListTriggerOrdersQuery::new(
      ListTriggerOrdersTx::new(sub, TimestampMs::new(1_700_000_000_000)),
      sig,
    ));
    assert_eq!(lto.query().tx().sender(), sub);
    assert!(
      lto
        .decode(200, br#"{"status":"success","data":{"orders":[]}}"#, &codec)
        .unwrap()
        .orders()
        .is_empty()
    );
    assert!(
      ListTriggerOrders::new(ListTriggerOrdersQuery::new(
        ListTriggerOrdersTx::new(sub, TimestampMs::new(1)),
        bad_sig,
      ))
      .encode(&codec)
      .is_err()
    );

    let lte = ListTwapExecutions::from(ListTwapExecutionsQuery::new(digest));
    assert_eq!(lte.query().digest(), digest);
    assert!(
      lte
        .decode(
          200,
          br#"{"status":"success","data":{"executions":[]}}"#,
          &codec,
        )
        .unwrap()
        .executions()
        .is_empty()
    );

    // Gateway v2 ops (all 5 + validation errors + decode).
    assert_eq!(
      GetV2Assets::new().encode(&codec).unwrap().method(),
      HttpMethod::Get
    );
    assert!(GetV2Assets.decode(200, b"[]", &codec).unwrap().is_empty());

    let ob_op = GetV2OrderBook::new(Symbol::from_static("BTC-PERP_USDT0"), 10).with_depth(25);
    assert_eq!(ob_op.ticker_id().as_str(), "BTC-PERP_USDT0");
    assert_eq!(ob_op.depth(), 25);
    assert!(
      GetV2OrderBook::new(Symbol::from_static(""), 10)
        .encode(&codec)
        .is_err()
    );
    assert!(
      GetV2OrderBook::new(Symbol::from_static("BTC-PERP_USDT0"), 0)
        .encode(&codec)
        .is_err()
    );
    assert_eq!(
      ob_op
        .decode(
          200,
          br#"{"ticker_id":"BTC-PERP_USDT0","bids":[],"asks":[],"timestamp":100}"#,
          &codec,
        )
        .unwrap()
        .ticker_id()
        .as_str(),
      "BTC-PERP_USDT0"
    );

    let t_all = GetV2Tickers::default();
    assert_eq!(t_all.market(), None);
    assert_eq!(t_all.encode(&codec).unwrap().path_and_query(), "/tickers");
    assert!(t_all.decode(200, b"{}", &codec).unwrap().is_empty());
    let t_spot = GetV2Tickers::new().with_market(ProductType::Spot);
    assert_eq!(t_spot.market(), Some(ProductType::Spot));
    assert_eq!(
      t_spot.encode(&codec).unwrap().path_and_query(),
      "/tickers?market=spot"
    );

    let tr_min = GetV2Trades::new(Symbol::from_static("BTC-PERP_USDT0"));
    assert_eq!(
      (
        tr_min.ticker_id().as_str(),
        tr_min.limit(),
        tr_min.max_trade_id()
      ),
      ("BTC-PERP_USDT0", None, None)
    );
    assert_eq!(
      tr_min.encode(&codec).unwrap().path_and_query(),
      "/trades?ticker_id=BTC-PERP_USDT0"
    );
    assert!(tr_min.decode(200, b"[]", &codec).unwrap().is_empty());
    assert!(
      GetV2Trades::new(Symbol::from_static(""))
        .encode(&codec)
        .is_err()
    );
    assert!(
      GetV2Trades::new(Symbol::from_static("BTC-PERP_USDT0"))
        .with_limit(0)
        .encode(&codec)
        .is_err()
    );

    assert_eq!(
      GetV2Contracts::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/contracts"
    );
    assert!(
      GetV2Contracts
        .decode(200, b"{}", &codec)
        .unwrap()
        .is_empty()
    );

    // Rewards v1 ops (all 3 + validation error + decode).
    let rs = GetRewardsSummary::new(addr);
    assert_eq!(rs.address(), addr);
    let lb_min = GetPointsLeaderboard::from(
      PointsLeaderboardQuery::new(1).with_rank_type(LeaderboardRankType::Roi),
    );
    assert_eq!(lb_min.query().contest_id(), 1);
    assert_eq!(lb_min.encode(&codec).unwrap().method(), HttpMethod::Post);
    assert!(
      lb_min
        .decode(200, br#"{"positions":[]}"#, &codec)
        .unwrap()
        .positions()
        .is_empty()
    );
    assert!(
      GetPointsLeaderboard::new(PointsLeaderboardQuery::new(1).with_limit(0))
        .encode(&codec)
        .is_err()
    );
    assert_eq!(
      GetXStocksMetadata::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/xstocks/markets"
    );
    assert!(
      GetXStocksMetadata
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );
  }

  #[test]
  fn l2_book_state_and_ws_sessions_full_coverage() {
    let codec = SerdeJson;
    let pid = ProductId::new(2);
    let sub = Subaccount::from_hex(SUB_HEX).unwrap();
    let sig = SignatureHex::from_static(VALID_SIG);

    // L2BookState: every branch of apply_snapshot, apply_delta, apply_event, accessors.
    let mut book = L2BookState::new(pid);
    let wrong_snap: OrderBook = codec
      .decode_slice(br#"{"bids":[],"asks":[],"product_id":99,"timestamp":"100"}"#)
      .unwrap();
    assert_eq!(
      book.apply_snapshot(&wrong_snap),
      BookApplyOutcome::IgnoredOther
    );

    // Snapshot without product_id (accepted) + zero-size level filtered out.
    let snap_no_pid: OrderBook = codec
      .decode_slice(
        br#"{"bids":[["100","5"],["99","0"]],"asks":[["102","3"],["104","2"]],"timestamp":"150"}"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_snapshot(&snap_no_pid),
      BookApplyOutcome::AppliedSnapshot
    );
    assert_eq!(
      book.top_bids(5),
      vec![(I128X18::from_raw(100), I128X18::from_raw(5))]
    );
    assert_eq!(
      book.top_asks(1),
      vec![(I128X18::from_raw(102), I128X18::from_raw(3))]
    );
    assert_eq!(
      book.best_ask(),
      Some((I128X18::from_raw(102), I128X18::from_raw(3)))
    );

    // Wrong product delta -> IgnoredOther.
    let other_delta: WsBookDepthEvent = codec
      .decode_slice(
        br#"{"min_timestamp":"140","max_timestamp":"200","last_max_timestamp":"130","product_id":99,"bids":[],"asks":[]}"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_delta(&other_delta),
      BookApplyOutcome::IgnoredOther
    );

    // Stale delta (max_timestamp <= last_ts) -> IgnoredStale.
    let stale_delta: WsBookDepthEvent = codec
      .decode_slice(
        br#"{"min_timestamp":"100","max_timestamp":"150","last_max_timestamp":"90","product_id":2,"bids":[],"asks":[]}"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_delta(&stale_delta),
      BookApplyOutcome::IgnoredStale
    );

    // Bridge gap (min_timestamp > 150 AND last_max_timestamp > 150) -> TimestampGap + resets!
    let bridge_gap: WsBookDepthEvent = codec
      .decode_slice(
        br#"{"min_timestamp":"200","max_timestamp":"250","last_max_timestamp":"180","product_id":2,"bids":[],"asks":[]}"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_delta(&bridge_gap),
      BookApplyOutcome::TimestampGap {
        expected_prev: TimestampNs::new(150),
        received_prev: TimestampNs::new(180),
      }
    );
    assert!(!book.is_synced());

    // Re-snapshot and apply via apply_event (both BookDepth and non-BookDepth).
    assert_eq!(
      book.apply_snapshot(&snap_no_pid),
      BookApplyOutcome::AppliedSnapshot
    );
    let bbo_ev: WsEvent = codec
      .decode_slice(
        br#"{"type":"best_bid_offer","timestamp":"160","product_id":2,"bid_price":"100","bid_qty":"5","ask_price":"102","ask_qty":"3"}"#,
      )
      .unwrap();
    assert_eq!(book.apply_event(&bbo_ev), BookApplyOutcome::IgnoredOther);
    let depth_ev: WsEvent = codec
      .decode_slice(
        br#"{"type":"book_depth","min_timestamp":"160","max_timestamp":"200","last_max_timestamp":"140","product_id":2,"bids":[],"asks":[["102","0"]]}"#,
      )
      .unwrap();
    assert_eq!(book.apply_event(&depth_ev), BookApplyOutcome::AppliedDelta);
    assert_eq!(
      book.best_ask(),
      Some((I128X18::from_raw(104), I128X18::from_raw(2)))
    );

    // WsOutbound & WsSessionEvent predicates.
    assert!(WsOutbound::SendText(Utf8Bytes::from_static("{}")).is_send_text());
    assert!(WsOutbound::SendPing.is_send_ping());
    assert!(WsOutbound::SendPong(vec![1]).is_send_pong());
    assert!(WsOutbound::Reconnect.is_reconnect());
    assert!(WsSessionEvent::Connected.is_connected());
    assert!(WsSessionEvent::Disconnected.is_disconnected());
    assert!(
      WsSessionEvent::Authenticated {
        subaccount: sub,
        expiration: TimestampMs::new(1),
      }
      .is_authenticated()
    );
    assert!(WsSessionEvent::ReauthenticationRequired.is_reauthentication_required());
    assert!(
      WsSessionEvent::BookDepthGap {
        product_id: pid,
        expected_prev: TimestampNs::new(1),
        received_prev: TimestampNs::new(2),
      }
      .is_book_depth_gap()
    );

    // WsSubscriptionConfig & WsSubscriptionSession full lifecycle & edge cases.
    let hb = HeartbeatConfig::new()
      .with_ping_interval_ms(100)
      .with_pong_timeout_ms(50);
    let sub_cfg = WsSubscriptionConfig::default()
      .with_heartbeat(hb)
      .with_require_permessage_deflate(false);
    assert_eq!(sub_cfg.heartbeat(), hb);
    assert!(!sub_cfg.require_permessage_deflate());

    let mut sess = WsSubscriptionSession::new(sub_cfg);
    assert_eq!(sess.config(), sub_cfg);
    assert!(!sess.is_connected());
    assert!(!sess.is_authenticated());
    assert_eq!(sess.authenticated_session(), None);
    assert!(sess.desired_subscriptions().is_empty());

    // Disconnected no-ops and NotConnected errors.
    sess.on_disconnected();
    sess.on_tick(500);
    assert!(sess.poll_event().is_none());
    assert!(sess.poll_outbound().is_none());
    assert!(
      sess
        .authenticate(
          StreamAuthenticationTx::new(sub, TimestampMs::new(1_000)),
          sig.clone(),
          &codec,
        )
        .unwrap_err()
        .is_not_connected()
    );
    assert!(
      sess
        .list_subscriptions(&codec)
        .unwrap_err()
        .is_not_connected()
    );

    // Queue + remove while disconnected.
    let bbo = WsStreamSpec::BestBidOffer(WsProductStream::new(pid));
    let depth = WsStreamSpec::BookDepth(WsProductStream::new(pid));
    let order_update = WsStreamSpec::OrderUpdate(WsSubaccountStream::new(sub));
    assert_eq!(sess.unsubscribe(bbo, &codec).unwrap(), None);
    assert_eq!(sess.subscribe(bbo, &codec).unwrap(), None);
    assert_eq!(sess.unsubscribe(bbo, &codec).unwrap(), None);
    assert_eq!(sess.subscribe(depth, &codec).unwrap(), None);

    // Connect without deflate (allowed since config disabled requirement).
    sess.on_connected(0, false, &codec).unwrap();
    assert!(sess.is_connected());
    assert!(sess.poll_event().unwrap().is_connected());
    assert!(sess.poll_outbound().unwrap().is_send_text());

    // Duplicate subscribe -> Ok(None); private subscribe while unauth -> AuthRequired.
    assert_eq!(sess.subscribe(depth, &codec).unwrap(), None);
    assert!(
      sess
        .subscribe(order_update, &codec)
        .unwrap_err()
        .is_auth_required()
    );

    // Connected public subscribe -> Ok(Some(id)).
    let bbo_id = sess.subscribe(bbo, &codec).unwrap().unwrap();
    assert_eq!(bbo_id, 2);
    assert!(sess.poll_outbound().unwrap().is_send_text());

    // Invalid signature on authenticate.
    assert!(
      sess
        .authenticate(
          StreamAuthenticationTx::new(sub, TimestampMs::new(1_000)),
          SignatureHex::from_static("bad"),
          &codec,
        )
        .unwrap_err()
        .is_encode()
    );

    // List subscriptions + ACK.
    let list_id = sess.list_subscriptions(&codec).unwrap();
    assert!(sess.poll_outbound().unwrap().is_send_text());
    sess
      .on_text_frame(10, &format!(r#"{{"result":null,"id":{list_id}}}"#), &codec)
      .unwrap();
    assert!(sess.poll_event().unwrap().is_ack());

    // Whitespace frame ignored, invalid JSON -> Decode, error ACK -> ServerError, unknown id ACK.
    sess.on_text_frame(15, "   ", &codec).unwrap();
    assert!(
      sess
        .on_text_frame(16, "{bad", &codec)
        .unwrap_err()
        .is_decode()
    );
    assert!(
      sess
        .on_text_frame(17, r#"{"error":"denied","id":99}"#, &codec)
        .unwrap_err()
        .is_server_error()
    );
    sess
      .on_text_frame(18, r#"{"result":null,"id":999}"#, &codec)
      .unwrap();
    assert!(sess.poll_event().unwrap().is_ack());

    // Push events: non-book_depth, then book_depth first, contiguous, and gap!
    sess
      .on_text_frame(
        20,
        r#"{"type":"best_bid_offer","timestamp":"1","product_id":2,"bid_price":"10","bid_qty":"1","ask_price":"11","ask_qty":"1"}"#,
        &codec,
      )
      .unwrap();
    assert!(sess.poll_event().unwrap().is_push());

    sess
      .on_text_frame(
        21,
        r#"{"type":"book_depth","min_timestamp":"10","max_timestamp":"20","last_max_timestamp":"5","product_id":2,"bids":[],"asks":[]}"#,
        &codec,
      )
      .unwrap();
    assert!(sess.poll_event().unwrap().is_push());

    sess
      .on_text_frame(
        22,
        r#"{"type":"book_depth","min_timestamp":"21","max_timestamp":"30","last_max_timestamp":"20","product_id":2,"bids":[],"asks":[]}"#,
        &codec,
      )
      .unwrap();
    assert!(sess.poll_event().unwrap().is_push());

    sess
      .on_text_frame(
        23,
        r#"{"type":"book_depth","min_timestamp":"40","max_timestamp":"50","last_max_timestamp":"35","product_id":2,"bids":[],"asks":[]}"#,
        &codec,
      )
      .unwrap();
    assert!(sess.poll_event().unwrap().is_book_depth_gap());
    assert!(sess.poll_event().unwrap().is_push());

    // Connected unsubscribe of BookDepth + ACK marks unconfirmed.
    let unsub_id = sess.unsubscribe(depth, &codec).unwrap().unwrap();
    assert!(sess.poll_outbound().unwrap().is_send_text());
    sess
      .on_text_frame(24, &format!(r#"{{"result":null,"id":{unsub_id}}}"#), &codec)
      .unwrap();
    assert!(sess.poll_event().unwrap().is_ack());

    // Authenticate, ACK, then subscribe private stream directly while authenticated.
    let auth_id = sess
      .authenticate(
        StreamAuthenticationTx::new(sub, TimestampMs::new(9_000)),
        sig.clone(),
        &codec,
      )
      .unwrap();
    let _ = sess.poll_outbound();
    sess
      .on_text_frame(25, &format!(r#"{{"result":null,"id":{auth_id}}}"#), &codec)
      .unwrap();
    assert_eq!(
      sess.authenticated_session(),
      Some((sub, TimestampMs::new(9_000)))
    );
    let _ = sess.poll_event();
    let _ = sess.poll_event();
    assert!(sess.subscribe(order_update, &codec).unwrap().is_some());
    let _ = sess.poll_outbound();

    // Codec error & non-UTF-8 error in enqueue_command.
    assert!(
      sess
        .list_subscriptions(&NonUtf8Codec)
        .unwrap_err()
        .is_decode()
    );
    assert!(
      sess
        .list_subscriptions(&FailingEncodeCodec)
        .unwrap_err()
        .is_encode()
    );

    // Ping/Pong/Tick heartbeat transitions (None -> SendPing -> Reconnect).
    sess.on_ping(30, b"hi");
    assert_eq!(
      sess.poll_outbound(),
      Some(WsOutbound::SendPong(b"hi".to_vec()))
    );
    sess.on_pong(40);
    sess.on_tick(100); // 60ms elapsed < 100ms -> None
    assert!(sess.poll_outbound().is_none());
    sess.on_tick(140); // 100ms elapsed -> SendPing
    assert_eq!(sess.poll_outbound(), Some(WsOutbound::SendPing));
    sess.on_tick(195); // 55ms waiting for pong >= 50ms -> Reconnect
    assert_eq!(sess.poll_outbound(), Some(WsOutbound::Reconnect));

    // Heartbeat expiry clears session state and emits Disconnected.
    assert!(!sess.is_connected());
    assert!(sess.poll_event().unwrap().is_disconnected());
    sess.on_disconnected();
    assert!(sess.poll_event().is_none());

    // GatewayWsVersion, WsGatewayConfig, WsGatewaySession (V1 & V2 full lifecycle).
    assert_eq!(GatewayWsVersion::default(), GatewayWsVersion::V2);
    assert!(GatewayWsVersion::V1.is_v1());
    assert!(GatewayWsVersion::V2.is_v2());
    assert_eq!(GatewayWsVersion::V1.as_str(), "v1");
    assert_eq!(GatewayWsVersion::V2.as_str(), "v2");

    let gw_cfg_v1 = WsGatewayConfig::default()
      .with_version(GatewayWsVersion::V1)
      .with_heartbeat(hb);
    assert_eq!(gw_cfg_v1.version(), GatewayWsVersion::V1);
    assert_eq!(gw_cfg_v1.heartbeat(), hb);

    let mut gw1 = WsGatewaySession::new(gw_cfg_v1);
    assert_eq!(gw1.config(), gw_cfg_v1);
    assert!(!gw1.is_connected());
    gw1.on_tick(500);
    assert!(gw1.poll_outbound().is_none());
    assert!(
      gw1
        .send_query(GatewayQuery::Status, &codec)
        .unwrap_err()
        .is_not_connected()
    );

    let cancel_exec = GatewayExecute::CancelProductOrders(CancelProductOrdersExecute::new(
      CancellationProducts::new(sub, ThinVec::empty(), OrderNonce::new(1)),
      sig,
    ));

    gw1.on_connected(0);
    assert!(gw1.is_connected());
    assert!(
      gw1
        .send_query(GatewayQuery::Status, &NonUtf8Codec)
        .unwrap_err()
        .is_decode()
    );
    assert!(
      gw1
        .send_query(GatewayQuery::Status, &FailingEncodeCodec)
        .unwrap_err()
        .is_encode()
    );
    assert_eq!(gw1.send_execute(cancel_exec.clone(), &codec).unwrap(), None);
    assert!(gw1.poll_outbound().unwrap().is_send_text());
    assert_eq!(gw1.in_flight_count(), 1);
    let _ = gw1
      .decode_response::<Empty, _>(10, r#"{"status":"success"}"#, &codec)
      .unwrap();
    assert_eq!(gw1.in_flight_count(), 0);
    gw1.on_ping(20, b"p");
    assert_eq!(
      gw1.poll_outbound(),
      Some(WsOutbound::SendPong(b"p".to_vec()))
    );
    gw1.on_pong(30);
    gw1.on_tick(80);
    assert!(gw1.poll_outbound().is_none());
    gw1.on_tick(130);
    assert_eq!(gw1.poll_outbound(), Some(WsOutbound::SendPing));
    gw1.on_tick(185);
    assert_eq!(gw1.poll_outbound(), Some(WsOutbound::Reconnect));
    gw1.on_disconnected();
    assert!(!gw1.is_connected());

    // V2: send_execute with embedded id, codec errors, decode with id=None, disconnect.
    let mut gw2 = WsGatewaySession::new(WsGatewayConfig::new());
    gw2.on_connected(0);
    assert!(
      gw2
        .send_query(GatewayQuery::Status, &NonUtf8Codec)
        .unwrap_err()
        .is_decode()
    );
    assert!(
      gw2
        .send_query(GatewayQuery::Status, &FailingEncodeCodec)
        .unwrap_err()
        .is_encode()
    );
    assert_eq!(gw2.in_flight_count(), 0);
    let cancel_exec_id = GatewayExecute::CancelProductOrders(
      CancelProductOrdersExecute::new(
        CancellationProducts::new(sub, ThinVec::empty(), OrderNonce::new(1)),
        SignatureHex::from_static(VALID_SIG),
      )
      .with_id(77),
    );
    let id = gw2.send_execute(cancel_exec_id, &codec).unwrap().unwrap();
    assert_eq!(id, 77);
    assert!(gw2.poll_outbound().unwrap().is_send_text());
    assert!(
      gw2
        .decode_response::<Empty, _>(10, r#"{"status":"success"}"#, &codec)
        .is_err()
    );
    assert_eq!(gw2.in_flight_count(), 1);
    let _ = gw2
      .decode_response::<Empty, _>(15, r#"{"status":"success","id":77}"#, &codec)
      .unwrap();
    assert_eq!(gw2.in_flight_count(), 0);
    gw2.on_disconnected();
    assert_eq!(gw2.in_flight_count(), 0);
    gw2.on_tick(20);
    assert!(gw2.poll_outbound().is_none());
  }
}
