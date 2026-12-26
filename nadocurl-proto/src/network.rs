//! Nado deployment environments, multi-tier Ink L2 service endpoints, EIP-712 constants, and
//! protocol rate-limit parameters.

use nadocurl_types::{ChainId, EvmAddress};
use vitrina::View;

/// Canonical EIP-712 domain name used across Nado orders, executes, and stream authentication.
pub const EIP712_DOMAIN_NAME: &str = "Nado";

/// Canonical EIP-712 domain version used across Nado orders, executes, and stream authentication.
pub const EIP712_DOMAIN_VERSION: &str = "0.0.1";

/// Ink Mainnet (`chain_id = 57073`) Clearinghouse contract
/// (`0xD218103918C19D0A10cf35300E4CfAfbD444c5fE`).
pub const MAINNET_CLEARINGHOUSE: EvmAddress = EvmAddress::new([
  0xd2, 0x18, 0x10, 0x39, 0x18, 0xc1, 0x9d, 0x0a, 0x10, 0xcf, 0x35, 0x30, 0x0e, 0x4c, 0xfa, 0xfb,
  0xd4, 0x44, 0xc5, 0xfe,
]);

/// Ink Mainnet (`chain_id = 57073`) SpotEngine contract
/// (`0xFcD94770B95fd9Cc67143132BB172EB17A0907fE`).
pub const MAINNET_SPOT_ENGINE: EvmAddress = EvmAddress::new([
  0xfc, 0xd9, 0x47, 0x70, 0xb9, 0x5f, 0xd9, 0xcc, 0x67, 0x14, 0x31, 0x32, 0xbb, 0x17, 0x2e, 0xb1,
  0x7a, 0x09, 0x07, 0xfe,
]);

/// Ink Mainnet (`chain_id = 57073`) PerpEngine contract
/// (`0xF8599D58d1137fC56EcDd9C16ee139C8BDf96da1`).
pub const MAINNET_PERP_ENGINE: EvmAddress = EvmAddress::new([
  0xf8, 0x59, 0x9d, 0x58, 0xd1, 0x13, 0x7f, 0xc5, 0x6e, 0xcd, 0xd9, 0xc1, 0x6e, 0xe1, 0x39, 0xc8,
  0xbd, 0xf9, 0x6d, 0xa1,
]);

/// Ink Mainnet (`chain_id = 57073`) Querier contract
/// (`0x68798229F88251b31D534733D6C4098318c9dff8`).
pub const MAINNET_QUERIER: EvmAddress = EvmAddress::new([
  0x68, 0x79, 0x82, 0x29, 0xf8, 0x82, 0x51, 0xb3, 0x1d, 0x53, 0x47, 0x33, 0xd6, 0xc4, 0x09, 0x83,
  0x18, 0xc9, 0xdf, 0xf8,
]);

/// Rolling 1-minute rate-limit window duration in milliseconds (`60_000` ms).
pub const ONE_MINUTE_WINDOW_MS: u64 = 60_000;

/// Rolling 10-second burst rate-limit window duration in milliseconds (`10_000` ms).
pub const TEN_SECOND_WINDOW_MS: u64 = 10_000;

/// Standard Gateway v1 / Archive v1 IP weight limit per minute (`2_400`).
pub const STANDARD_IP_RATE_LIMIT_PER_MIN: u32 = 2_400;

/// Standard Gateway v1 / Archive v1 IP weight burst limit per 10 seconds (`400`).
pub const STANDARD_IP_RATE_LIMIT_PER_10S: u32 = 400;

/// Cached Edge (`/v1/edge/*`) and cached Archive price IP weight limit per minute (`12_000`).
pub const EDGE_IP_RATE_LIMIT_PER_MIN: u32 = 12_000;

/// Cached Edge (`/v1/edge/*`) and cached Archive price IP weight burst limit per 10 seconds
/// (`2_000`).
pub const EDGE_IP_RATE_LIMIT_PER_10S: u32 = 2_000;

/// Authenticated wallet execute weight limit per minute (`600`).
pub const WALLET_RATE_LIMIT_PER_MIN: u32 = 600;

/// Authenticated wallet execute weight burst limit per 10 seconds (`100`).
pub const WALLET_RATE_LIMIT_PER_10S: u32 = 100;

/// Maximum open resting orders allowed per product per subaccount (`500`).
pub const MAX_OPEN_ORDERS_PER_PRODUCT: usize = 500;

/// Maximum pending trigger orders allowed per product per subaccount (`25`).
pub const MAX_PENDING_TRIGGERS_PER_PRODUCT: usize = 25;

/// Sequencer latency penalty incurred by batch `place_orders` executes in milliseconds (`50` ms).
pub const PLACE_ORDERS_BATCH_PENALTY_MS: u64 = 50;

/// HTTP header name carrying WebSocket extension offers (`Sec-WebSocket-Extensions`).
pub const SEC_WEBSOCKET_EXTENSIONS_HEADER: &str = "Sec-WebSocket-Extensions";

/// Mandatory RFC 7692 extension token required by Nado `/gateway/v1/subscribe`
/// (`permessage-deflate`; omitting it triggers HTTP `403 Forbidden`).
pub const PERMESSAGE_DEFLATE_EXTENSION: &str = "permessage-deflate";

/// Standard HTTP `Retry-After` response header name.
pub const RETRY_AFTER_HEADER: &str = "Retry-After";

/// Server-reported remaining rate-limit allowance header name.
pub const X_RATELIMIT_REMAINING_HEADER: &str = "X-RateLimit-Remaining";

/// Server-reported rate-limit reset window header name.
pub const X_RATELIMIT_RESET_HEADER: &str = "X-RateLimit-Reset";

/// Target Nado Ink L2 deployment environment.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum Environment {
  /// Ink L2 Mainnet (`chain_id = 57073`).
  #[default]
  #[view(str = "mainnet")]
  Mainnet,
  /// Ink Sepolia Testnet (`chain_id = 763373`).
  #[view(str = "testnet")]
  Testnet,
}

impl Environment {
  /// Returns the canonical Ink L2 [`ChainId`] for this environment.
  #[inline]
  pub const fn chain_id(self) -> ChainId {
    match self {
      Self::Mainnet => ChainId::INK_MAINNET,
      Self::Testnet => ChainId::INK_SEPOLIA,
    }
  }

  /// Returns the canonical Nado Endpoint contract [`EvmAddress`] (EIP-712 `verifyingContract` for
  /// non-order executes and `StreamAuthentication`).
  #[inline]
  pub const fn endpoint_addr(self) -> EvmAddress {
    match self {
      Self::Mainnet => EvmAddress::MAINNET_ENDPOINT,
      Self::Testnet => EvmAddress::TESTNET_ENDPOINT,
    }
  }

  /// Resolves an [`Environment`] from a known Ink L2 [`ChainId`], returning `None` for unknown
  /// chain IDs.
  #[inline]
  pub const fn from_chain_id(chain_id: ChainId) -> Option<Self> {
    match chain_id.get() {
      57_073 => Some(Self::Mainnet),
      763_373 => Some(Self::Testnet),
      _ => None,
    }
  }
}

impl core::fmt::Display for Environment {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Official Nado service routing tier.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointTier {
  /// Recommended unified API host (`api.{prod|test}.nado.xyz`).
  #[default]
  #[view(str = "unified")]
  Unified,
  /// Legacy per-service hosts (`{gateway,archive,trigger}.{prod|test}.nado.xyz`).
  #[view(str = "legacy")]
  Legacy,
  /// Low-latency direct Tokyo backend hosts (`direct-{gateway,archive,trigger}.{prod|test}.nado-backend.xyz`).
  #[view(str = "direct-tokyo")]
  DirectTokyo,
}

impl core::fmt::Display for EndpointTier {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Logical Nado REST or WebSocket service surface.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointService {
  /// Gateway v1 REST (`/gateway/v1`, queries, edge queries, and signed executes).
  #[view(str = "gateway_v1")]
  GatewayV1,
  /// Gateway v2 human-readable `Decimal` REST (`/gateway/v2`).
  #[view(str = "gateway_v2")]
  GatewayV2,
  /// Archive (Indexer) v1 REST (`/archive/v1`).
  #[view(str = "archive_v1")]
  ArchiveV1,
  /// Archive (Indexer) v2 REST (`/archive/v2`).
  #[view(str = "archive_v2")]
  ArchiveV2,
  /// Conditional & TWAP Trigger Service v1 REST (`/trigger/v1`).
  #[view(str = "trigger_v1")]
  TriggerV1,
  /// Points, epochs, leaderboard, and xStocks Rewards Service v1 REST (`/rewards/v1`).
  #[view(str = "rewards_v1")]
  RewardsV1,
  /// Sequential Gateway Execution WebSocket v1 (`/gateway/v1/ws`).
  #[view(str = "gateway_ws_v1")]
  GatewayWsV1,
  /// Concurrent multiplexed Gateway Execution WebSocket v2 (`/gateway/ws/v2`).
  #[view(str = "gateway_ws_v2")]
  GatewayWsV2,
  /// Market data & private stream Subscriptions WebSocket (`/gateway/v1/subscribe`; requires
  /// `permessage-deflate`).
  #[view(str = "subscriptions_ws")]
  SubscriptionsWs,
}

impl EndpointService {
  /// Returns `true` if this service uses a WebSocket scheme (`ws://` / `wss://`).
  #[inline]
  pub const fn is_websocket(self) -> bool {
    matches!(
      self,
      Self::GatewayWsV1 | Self::GatewayWsV2 | Self::SubscriptionsWs
    )
  }

  /// Returns `true` if the server strictly requires RFC 7692
  /// `Sec-WebSocket-Extensions: permessage-deflate` on the HTTP Upgrade handshake.
  #[inline]
  pub const fn requires_permessage_deflate(self) -> bool {
    matches!(self, Self::SubscriptionsWs)
  }

  /// Returns the canonical official base URL for `(environment, tier)`.
  #[inline]
  pub const fn default_url(self, environment: Environment, tier: EndpointTier) -> &'static str {
    match (environment, tier, self) {
      // Unified Mainnet
      (Environment::Mainnet, EndpointTier::Unified, Self::GatewayV1) => {
        "https://api.prod.nado.xyz/gateway/v1"
      }
      (Environment::Mainnet, EndpointTier::Unified, Self::GatewayV2) => {
        "https://api.prod.nado.xyz/gateway/v2"
      }
      (Environment::Mainnet, EndpointTier::Unified, Self::ArchiveV1) => {
        "https://api.prod.nado.xyz/archive/v1"
      }
      (Environment::Mainnet, EndpointTier::Unified, Self::ArchiveV2) => {
        "https://api.prod.nado.xyz/archive/v2"
      }
      (Environment::Mainnet, EndpointTier::Unified, Self::TriggerV1) => {
        "https://api.prod.nado.xyz/trigger/v1"
      }
      (Environment::Mainnet, EndpointTier::Unified, Self::RewardsV1) => {
        "https://api.prod.nado.xyz/rewards/v1"
      }
      (Environment::Mainnet, EndpointTier::Unified, Self::GatewayWsV1) => {
        "wss://api.prod.nado.xyz/gateway/v1/ws"
      }
      (Environment::Mainnet, EndpointTier::Unified, Self::GatewayWsV2) => {
        "wss://api.prod.nado.xyz/gateway/ws/v2"
      }
      (Environment::Mainnet, EndpointTier::Unified, Self::SubscriptionsWs) => {
        "wss://api.prod.nado.xyz/gateway/v1/subscribe"
      }

      // Unified Testnet
      (Environment::Testnet, EndpointTier::Unified, Self::GatewayV1) => {
        "https://api.test.nado.xyz/gateway/v1"
      }
      (Environment::Testnet, EndpointTier::Unified, Self::GatewayV2) => {
        "https://api.test.nado.xyz/gateway/v2"
      }
      (Environment::Testnet, EndpointTier::Unified, Self::ArchiveV1) => {
        "https://api.test.nado.xyz/archive/v1"
      }
      (Environment::Testnet, EndpointTier::Unified, Self::ArchiveV2) => {
        "https://api.test.nado.xyz/archive/v2"
      }
      (Environment::Testnet, EndpointTier::Unified, Self::TriggerV1) => {
        "https://api.test.nado.xyz/trigger/v1"
      }
      (Environment::Testnet, EndpointTier::Unified, Self::RewardsV1) => {
        "https://api.test.nado.xyz/rewards/v1"
      }
      (Environment::Testnet, EndpointTier::Unified, Self::GatewayWsV1) => {
        "wss://api.test.nado.xyz/gateway/v1/ws"
      }
      (Environment::Testnet, EndpointTier::Unified, Self::GatewayWsV2) => {
        "wss://api.test.nado.xyz/gateway/ws/v2"
      }
      (Environment::Testnet, EndpointTier::Unified, Self::SubscriptionsWs) => {
        "wss://api.test.nado.xyz/gateway/v1/subscribe"
      }

      // Legacy per-service Mainnet
      (Environment::Mainnet, EndpointTier::Legacy, Self::GatewayV1) => {
        "https://gateway.prod.nado.xyz/v1"
      }
      (Environment::Mainnet, EndpointTier::Legacy, Self::GatewayV2) => {
        "https://gateway.prod.nado.xyz/v2"
      }
      (Environment::Mainnet, EndpointTier::Legacy, Self::ArchiveV1) => {
        "https://archive.prod.nado.xyz/v1"
      }
      (Environment::Mainnet, EndpointTier::Legacy, Self::ArchiveV2) => {
        "https://archive.prod.nado.xyz/v2"
      }
      (Environment::Mainnet, EndpointTier::Legacy, Self::TriggerV1) => {
        "https://trigger.prod.nado.xyz/v1"
      }
      (Environment::Mainnet, EndpointTier::Legacy, Self::RewardsV1) => {
        "https://archive.prod.nado.xyz/rewards/v1"
      }
      (Environment::Mainnet, EndpointTier::Legacy, Self::GatewayWsV1) => {
        "wss://gateway.prod.nado.xyz/v1/ws"
      }
      (Environment::Mainnet, EndpointTier::Legacy, Self::GatewayWsV2) => {
        "wss://gateway.prod.nado.xyz/ws/v2"
      }
      (Environment::Mainnet, EndpointTier::Legacy, Self::SubscriptionsWs) => {
        "wss://gateway.prod.nado.xyz/v1/subscribe"
      }

      // Legacy per-service Testnet
      (Environment::Testnet, EndpointTier::Legacy, Self::GatewayV1) => {
        "https://gateway.test.nado.xyz/v1"
      }
      (Environment::Testnet, EndpointTier::Legacy, Self::GatewayV2) => {
        "https://gateway.test.nado.xyz/v2"
      }
      (Environment::Testnet, EndpointTier::Legacy, Self::ArchiveV1) => {
        "https://archive.test.nado.xyz/v1"
      }
      (Environment::Testnet, EndpointTier::Legacy, Self::ArchiveV2) => {
        "https://archive.test.nado.xyz/v2"
      }
      (Environment::Testnet, EndpointTier::Legacy, Self::TriggerV1) => {
        "https://trigger.test.nado.xyz/v1"
      }
      (Environment::Testnet, EndpointTier::Legacy, Self::RewardsV1) => {
        "https://archive.test.nado.xyz/rewards/v1"
      }
      (Environment::Testnet, EndpointTier::Legacy, Self::GatewayWsV1) => {
        "wss://gateway.test.nado.xyz/v1/ws"
      }
      (Environment::Testnet, EndpointTier::Legacy, Self::GatewayWsV2) => {
        "wss://gateway.test.nado.xyz/ws/v2"
      }
      (Environment::Testnet, EndpointTier::Legacy, Self::SubscriptionsWs) => {
        "wss://gateway.test.nado.xyz/v1/subscribe"
      }

      // Direct Tokyo Mainnet
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::GatewayV1) => {
        "https://direct-gateway.prod.nado-backend.xyz/v1"
      }
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::GatewayV2) => {
        "https://direct-gateway.prod.nado-backend.xyz/v2"
      }
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::ArchiveV1) => {
        "https://direct-archive.prod.nado-backend.xyz/v1"
      }
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::ArchiveV2) => {
        "https://direct-archive.prod.nado-backend.xyz/v2"
      }
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::TriggerV1) => {
        "https://direct-trigger.prod.nado-backend.xyz/v1"
      }
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::RewardsV1) => {
        "https://direct-archive.prod.nado-backend.xyz/rewards/v1"
      }
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::GatewayWsV1) => {
        "wss://direct-gateway.prod.nado-backend.xyz/v1/ws"
      }
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::GatewayWsV2) => {
        "wss://direct-gateway.prod.nado-backend.xyz/ws/v2"
      }
      (Environment::Mainnet, EndpointTier::DirectTokyo, Self::SubscriptionsWs) => {
        "wss://direct-gateway.prod.nado-backend.xyz/v1/subscribe"
      }

      // Direct Tokyo Testnet
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::GatewayV1) => {
        "https://direct-gateway.test.nado-backend.xyz/v1"
      }
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::GatewayV2) => {
        "https://direct-gateway.test.nado-backend.xyz/v2"
      }
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::ArchiveV1) => {
        "https://direct-archive.test.nado-backend.xyz/v1"
      }
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::ArchiveV2) => {
        "https://direct-archive.test.nado-backend.xyz/v2"
      }
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::TriggerV1) => {
        "https://direct-trigger.test.nado-backend.xyz/v1"
      }
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::RewardsV1) => {
        "https://direct-archive.test.nado-backend.xyz/rewards/v1"
      }
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::GatewayWsV1) => {
        "wss://direct-gateway.test.nado-backend.xyz/v1/ws"
      }
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::GatewayWsV2) => {
        "wss://direct-gateway.test.nado-backend.xyz/ws/v2"
      }
      (Environment::Testnet, EndpointTier::DirectTokyo, Self::SubscriptionsWs) => {
        "wss://direct-gateway.test.nado-backend.xyz/v1/subscribe"
      }
    }
  }
}

impl core::fmt::Display for EndpointService {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}
