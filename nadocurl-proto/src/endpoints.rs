//! Validated Nado multi-tier REST and WebSocket endpoint configuration built on
//! `tidecurl_utils::ValidatedEndpoint`.

use std::string::String;

use nadocurl_types::Utf8Bytes;
use tidecurl_utils::ValidatedEndpoint;
use vitrina::View;

use crate::{
  error::{EndpointConfigError, EndpointUrlField},
  network::{
    EndpointService, EndpointTier, Environment, PERMESSAGE_DEFLATE_EXTENSION,
    SEC_WEBSOCKET_EXTENSIONS_HEADER,
  },
};

fn validate_rest(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_http_base(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

fn validate_ws(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_ws(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

/// WebSocket HTTP Upgrade handshake requirement for a Nado WebSocket service.
///
/// Nado's Subscriptions WS (`/gateway/v1/subscribe`) hard-rejects connections with HTTP `403
/// Forbidden` unless `Sec-WebSocket-Extensions: permessage-deflate` is offered on the upgrade
/// handshake.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsHandshakeRequirement {
  /// Target WebSocket service.
  service: EndpointService,
  /// Whether RFC 7692 `permessage-deflate` MUST be negotiated during the upgrade.
  require_permessage_deflate: bool,
}

impl WsHandshakeRequirement {
  /// Builds the canonical handshake requirement for `service`.
  #[inline]
  pub const fn for_service(service: EndpointService) -> Self {
    Self {
      service,
      require_permessage_deflate: service.requires_permessage_deflate(),
    }
  }

  /// Returns the required `(header_name, header_value)` pair when `permessage-deflate` is
  /// mandatory, or `None` otherwise.
  #[inline]
  pub const fn required_extension_header(self) -> Option<(&'static str, &'static str)> {
    if self.require_permessage_deflate {
      Some((
        SEC_WEBSOCKET_EXTENSIONS_HEADER,
        PERMESSAGE_DEFLATE_EXTENSION,
      ))
    } else {
      None
    }
  }
}

/// Optional per-service URL overrides used to construct [`Endpoints`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(attrs(inline)))]
pub struct EndpointOptions {
  /// Target Ink L2 deployment environment supplying canonical defaults.
  #[view(get(const), with(attrs(inline)))]
  environment: Environment,
  /// Official endpoint routing tier (`Unified`, `Legacy`, or `DirectTokyo`).
  #[view(get(const), with(attrs(inline)))]
  tier: EndpointTier,
  /// Optional override for Gateway v1 REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  gateway_v1_url: Option<String>,
  /// Optional override for Gateway v2 REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  gateway_v2_url: Option<String>,
  /// Optional override for Archive v1 REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  archive_v1_url: Option<String>,
  /// Optional override for Archive v2 REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  archive_v2_url: Option<String>,
  /// Optional override for Trigger Service v1 REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  trigger_v1_url: Option<String>,
  /// Optional override for Rewards Service v1 REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  rewards_v1_url: Option<String>,
  /// Optional override for Gateway Execution WebSocket v1 URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  gateway_ws_v1_url: Option<String>,
  /// Optional override for Gateway Execution WebSocket v2 URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  gateway_ws_v2_url: Option<String>,
  /// Optional override for Subscriptions WebSocket URL (`/gateway/v1/subscribe`).
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  subscriptions_ws_url: Option<String>,
}

impl Default for EndpointOptions {
  #[inline]
  fn default() -> Self {
    Self::official(Environment::Mainnet)
  }
}

impl EndpointOptions {
  /// Creates options targeting canonical Unified Nado URLs for `environment`.
  #[inline]
  pub const fn official(environment: Environment) -> Self {
    Self::official_with_tier(environment, EndpointTier::Unified)
  }

  /// Creates options targeting canonical Nado URLs for `(environment, tier)`.
  #[inline]
  pub const fn official_with_tier(environment: Environment, tier: EndpointTier) -> Self {
    Self {
      environment,
      tier,
      gateway_v1_url: None,
      gateway_v2_url: None,
      archive_v1_url: None,
      archive_v2_url: None,
      trigger_v1_url: None,
      rewards_v1_url: None,
      gateway_ws_v1_url: None,
      gateway_ws_v2_url: None,
      subscriptions_ws_url: None,
    }
  }

  /// Validates all overrides and constructs resolved [`Endpoints`].
  #[inline]
  pub fn resolve(&self) -> Result<Endpoints, EndpointConfigError> {
    Endpoints::from_options(self)
  }
}

/// Validated multi-service base URLs for Nado Gateway, Archive, Trigger, Rewards, and WebSocket
/// services.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Endpoints {
  environment: Environment,
  tier: EndpointTier,
  gateway_v1: ValidatedEndpoint,
  gateway_v2: ValidatedEndpoint,
  archive_v1: ValidatedEndpoint,
  archive_v2: ValidatedEndpoint,
  trigger_v1: ValidatedEndpoint,
  rewards_v1: ValidatedEndpoint,
  gateway_ws_v1: ValidatedEndpoint,
  gateway_ws_v2: ValidatedEndpoint,
  subscriptions_ws: ValidatedEndpoint,
}

impl Endpoints {
  /// Returns canonical Unified Ink Mainnet endpoints.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Returns canonical Unified Ink Sepolia Testnet endpoints.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Returns canonical Unified endpoints for `environment`.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::for_environment_and_tier(environment, EndpointTier::Unified)
  }

  /// Returns canonical endpoints for `(environment, tier)`.
  pub fn for_environment_and_tier(environment: Environment, tier: EndpointTier) -> Self {
    Self {
      environment,
      tier,
      gateway_v1: ValidatedEndpoint::parse_http_base(
        EndpointService::GatewayV1.default_url(environment, tier),
      )
      .expect("canonical gateway v1 URL is valid"),
      gateway_v2: ValidatedEndpoint::parse_http_base(
        EndpointService::GatewayV2.default_url(environment, tier),
      )
      .expect("canonical gateway v2 URL is valid"),
      archive_v1: ValidatedEndpoint::parse_http_base(
        EndpointService::ArchiveV1.default_url(environment, tier),
      )
      .expect("canonical archive v1 URL is valid"),
      archive_v2: ValidatedEndpoint::parse_http_base(
        EndpointService::ArchiveV2.default_url(environment, tier),
      )
      .expect("canonical archive v2 URL is valid"),
      trigger_v1: ValidatedEndpoint::parse_http_base(
        EndpointService::TriggerV1.default_url(environment, tier),
      )
      .expect("canonical trigger v1 URL is valid"),
      rewards_v1: ValidatedEndpoint::parse_http_base(
        EndpointService::RewardsV1.default_url(environment, tier),
      )
      .expect("canonical rewards v1 URL is valid"),
      gateway_ws_v1: ValidatedEndpoint::parse_ws(
        EndpointService::GatewayWsV1.default_url(environment, tier),
      )
      .expect("canonical gateway WS v1 URL is valid"),
      gateway_ws_v2: ValidatedEndpoint::parse_ws(
        EndpointService::GatewayWsV2.default_url(environment, tier),
      )
      .expect("canonical gateway WS v2 URL is valid"),
      subscriptions_ws: ValidatedEndpoint::parse_ws(
        EndpointService::SubscriptionsWs.default_url(environment, tier),
      )
      .expect("canonical subscriptions WS URL is valid"),
    }
  }

  /// Validates and constructs [`Endpoints`] from [`EndpointOptions`].
  pub fn from_options(options: &EndpointOptions) -> Result<Self, EndpointConfigError> {
    let env = options.environment();
    let tier = options.tier();
    let gateway_v1 = match options.gateway_v1_url() {
      Some(url) => validate_rest(EndpointUrlField::GatewayV1, url)?,
      None => validate_rest(
        EndpointUrlField::GatewayV1,
        EndpointService::GatewayV1.default_url(env, tier),
      )?,
    };
    let gateway_v2 = match options.gateway_v2_url() {
      Some(url) => validate_rest(EndpointUrlField::GatewayV2, url)?,
      None => validate_rest(
        EndpointUrlField::GatewayV2,
        EndpointService::GatewayV2.default_url(env, tier),
      )?,
    };
    let archive_v1 = match options.archive_v1_url() {
      Some(url) => validate_rest(EndpointUrlField::ArchiveV1, url)?,
      None => validate_rest(
        EndpointUrlField::ArchiveV1,
        EndpointService::ArchiveV1.default_url(env, tier),
      )?,
    };
    let archive_v2 = match options.archive_v2_url() {
      Some(url) => validate_rest(EndpointUrlField::ArchiveV2, url)?,
      None => validate_rest(
        EndpointUrlField::ArchiveV2,
        EndpointService::ArchiveV2.default_url(env, tier),
      )?,
    };
    let trigger_v1 = match options.trigger_v1_url() {
      Some(url) => validate_rest(EndpointUrlField::TriggerV1, url)?,
      None => validate_rest(
        EndpointUrlField::TriggerV1,
        EndpointService::TriggerV1.default_url(env, tier),
      )?,
    };
    let rewards_v1 = match options.rewards_v1_url() {
      Some(url) => validate_rest(EndpointUrlField::RewardsV1, url)?,
      None => validate_rest(
        EndpointUrlField::RewardsV1,
        EndpointService::RewardsV1.default_url(env, tier),
      )?,
    };
    let gateway_ws_v1 = match options.gateway_ws_v1_url() {
      Some(url) => validate_ws(EndpointUrlField::GatewayWsV1, url)?,
      None => validate_ws(
        EndpointUrlField::GatewayWsV1,
        EndpointService::GatewayWsV1.default_url(env, tier),
      )?,
    };
    let gateway_ws_v2 = match options.gateway_ws_v2_url() {
      Some(url) => validate_ws(EndpointUrlField::GatewayWsV2, url)?,
      None => validate_ws(
        EndpointUrlField::GatewayWsV2,
        EndpointService::GatewayWsV2.default_url(env, tier),
      )?,
    };
    let subscriptions_ws = match options.subscriptions_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::SubscriptionsWs, url)?,
      None => validate_ws(
        EndpointUrlField::SubscriptionsWs,
        EndpointService::SubscriptionsWs.default_url(env, tier),
      )?,
    };
    Ok(Self {
      environment: env,
      tier,
      gateway_v1,
      gateway_v2,
      archive_v1,
      archive_v2,
      trigger_v1,
      rewards_v1,
      gateway_ws_v1,
      gateway_ws_v2,
      subscriptions_ws,
    })
  }

  /// Returns the target Ink L2 [`Environment`].
  #[inline]
  pub const fn environment(&self) -> Environment {
    self.environment
  }

  /// Returns the selected [`EndpointTier`].
  #[inline]
  pub const fn tier(&self) -> EndpointTier {
    self.tier
  }

  /// Returns the validated endpoint for `service`.
  #[inline]
  pub const fn endpoint_for(&self, service: EndpointService) -> &ValidatedEndpoint {
    match service {
      EndpointService::GatewayV1 => &self.gateway_v1,
      EndpointService::GatewayV2 => &self.gateway_v2,
      EndpointService::ArchiveV1 => &self.archive_v1,
      EndpointService::ArchiveV2 => &self.archive_v2,
      EndpointService::TriggerV1 => &self.trigger_v1,
      EndpointService::RewardsV1 => &self.rewards_v1,
      EndpointService::GatewayWsV1 => &self.gateway_ws_v1,
      EndpointService::GatewayWsV2 => &self.gateway_ws_v2,
      EndpointService::SubscriptionsWs => &self.subscriptions_ws,
    }
  }

  /// Returns the normalized base URL string for `service`.
  #[inline]
  pub fn base_url_for(&self, service: EndpointService) -> &str {
    self.endpoint_for(service).as_str()
  }

  /// Joins the validated base URL for `service` with a relative `path_and_query`.
  #[inline]
  pub fn resolve_url(&self, service: EndpointService, path_and_query: &str) -> Utf8Bytes {
    self
      .endpoint_for(service)
      .join_path_and_query(path_and_query)
  }

  /// Returns the WebSocket HTTP Upgrade handshake requirement (including mandatory RFC 7692
  /// `permessage-deflate` for `/gateway/v1/subscribe`).
  #[inline]
  pub const fn ws_handshake_requirement(&self, service: EndpointService) -> WsHandshakeRequirement {
    WsHandshakeRequirement::for_service(service)
  }
}

impl Default for Endpoints {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}
