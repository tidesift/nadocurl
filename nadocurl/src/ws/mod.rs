//! Synchronous and asynchronous WebSocket clients for Nado Subscriptions
//! (`/gateway/v1/subscribe`) and Gateway Execution (`/gateway/v1/ws`, `/gateway/ws/v2`) APIs built
//! on [`tidecurl_transport`] and [`nadocurl_proto::ws`].

use core::{
  future::{Future, poll_fn},
  task::Poll,
  time::Duration,
};
use std::time::Instant;

use nadocurl_proto::{
  DecodeError, DefaultJsonCodec, EndpointConfigError, EndpointOptions, EndpointService,
  EndpointTier, Endpoints, Environment, GatewayWsVersion, JsonCodec, WsGatewayConfig,
  WsGatewayReply, WsGatewaySession, WsOutbound, WsProtocolError, WsSessionEvent,
  WsSubscriptionConfig, WsSubscriptionSession,
  network::{PERMESSAGE_DEFLATE_EXTENSION, SEC_WEBSOCKET_EXTENSIONS_HEADER},
};
use nadocurl_types::{
  GatewayResponse, SignatureHex, Utf8Bytes,
  gateway::{execute::GatewayExecute, query::GatewayQuery},
  ws::{StreamAuthenticationTx, WsStreamSpec},
};
use serde::de::DeserializeOwned;
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, ResolvedWsConnectOptions, SyncWsConnector, SyncWsTransport,
  WsConnectOptions, WsFrame, WsOptionsError,
};
#[cfg(feature = "tokio-tungstenite")]
use tidecurl_transport::{TokioTungsteniteConnector, TokioTungsteniteTransport};
#[cfg(feature = "tungstenite")]
use tidecurl_transport::{TungsteniteConnector, TungsteniteTransport};
use vitrina::View;

/// Error returned by Nado Subscriptions and Gateway Execution WebSocket clients.
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientError<E> {
  /// Nado endpoint configuration validation failed.
  #[error("invalid Nado endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// WebSocket connection option validation failed.
  #[error("invalid WebSocket connection options: {0}")]
  Options(#[from] WsOptionsError),

  /// Nado WebSocket protocol error (encode, decode, server rejection, auth, deflate, or state).
  #[error("Nado WebSocket protocol error: {0}")]
  Protocol(#[from] WsProtocolError),

  /// The backing WebSocket transport failed.
  #[error("WebSocket transport failed: {0}")]
  Transport(#[source] E),

  /// Heartbeat pong timeout elapsed; the session has been marked disconnected and must be
  /// reconnected.
  #[error("WebSocket heartbeat pong timeout; reconnect required")]
  HeartbeatTimeout,

  /// The WebSocket stream closed cleanly or reached EOF.
  #[error("WebSocket connection closed")]
  Closed,

  /// Concurrent Gateway requests require inspecting the matched raw reply first.
  #[error("multiple Gateway requests are outstanding; use next_raw_response")]
  RawResponseRequired,
}

/// Configuration bundle shared by Nado Subscriptions and Gateway Execution WebSocket clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsClientOptions {
  endpoints: EndpointOptions,
  connect: WsConnectOptions,
  subscription: WsSubscriptionConfig,
  gateway: WsGatewayConfig,
}

impl Default for WsClientOptions {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}

impl WsClientOptions {
  /// Creates WebSocket client options targeting Nado Ink Mainnet (Unified tier).
  #[inline]
  pub fn mainnet() -> Self {
    Self::official(Environment::Mainnet)
  }

  /// Creates WebSocket client options targeting Nado Ink Sepolia Testnet (Unified tier).
  #[inline]
  pub fn testnet() -> Self {
    Self::official(Environment::Testnet)
  }

  /// Creates WebSocket client options targeting `environment` (Unified tier).
  #[inline]
  pub fn official(environment: Environment) -> Self {
    Self::official_with_tier(environment, EndpointTier::Unified)
  }

  /// Creates WebSocket client options targeting `(environment, tier)`.
  #[inline]
  pub fn official_with_tier(environment: Environment, tier: EndpointTier) -> Self {
    Self {
      endpoints: EndpointOptions::official_with_tier(environment, tier),
      connect: WsConnectOptions::new(
        EndpointService::SubscriptionsWs.default_url(environment, tier),
      ),
      subscription: WsSubscriptionConfig::default(),
      gateway: WsGatewayConfig::default(),
    }
  }

  /// Replaces the Nado endpoint options.
  #[must_use]
  #[inline]
  pub fn with_endpoints(mut self, endpoints: EndpointOptions) -> Self {
    self.endpoints = endpoints;
    self
  }

  /// Replaces the underlying [`WsConnectOptions`] (timeouts, extra handshake headers, reconnect
  /// policy).
  ///
  /// The target URL is resolved from `endpoints` for the selected WebSocket service during
  /// connection setup, and `Sec-WebSocket-Extensions: permessage-deflate` is attached automatically
  /// for Subscriptions WS when required and not already specified.
  #[must_use]
  #[inline]
  pub fn with_connect_options(mut self, connect: WsConnectOptions) -> Self {
    self.connect = connect;
    self
  }

  /// Replaces the Sans-I/O [`WsSubscriptionConfig`] used by [`SyncWsClient`] and [`AsyncWsClient`].
  #[must_use]
  #[inline]
  pub const fn with_subscription_config(mut self, subscription: WsSubscriptionConfig) -> Self {
    self.subscription = subscription;
    self
  }

  /// Replaces the Sans-I/O [`WsGatewayConfig`] used by [`SyncGatewayWsClient`] and
  /// [`AsyncGatewayWsClient`].
  #[must_use]
  #[inline]
  pub const fn with_gateway_config(mut self, gateway: WsGatewayConfig) -> Self {
    self.gateway = gateway;
    self
  }

  /// Returns the endpoint options.
  #[inline]
  pub const fn endpoints(&self) -> &EndpointOptions {
    &self.endpoints
  }

  /// Returns the base transport connection options.
  #[inline]
  pub const fn connect_options(&self) -> &WsConnectOptions {
    &self.connect
  }

  /// Returns the Sans-I/O Subscriptions WebSocket session configuration.
  #[inline]
  pub const fn subscription_config(&self) -> WsSubscriptionConfig {
    self.subscription
  }

  /// Returns the Sans-I/O Gateway Execution WebSocket session configuration.
  #[inline]
  pub const fn gateway_config(&self) -> WsGatewayConfig {
    self.gateway
  }
}

/// Builds validated [`ResolvedWsConnectOptions`] targeting `service` on `endpoints`.
///
/// When `service` requires RFC 7692 `permessage-deflate` (Nado Subscriptions WS) and `base` does
/// not already declare a `Sec-WebSocket-Extensions` header, this attaches
/// `Sec-WebSocket-Extensions: permessage-deflate` automatically.
pub fn build_connect_options(
  endpoints: &Endpoints,
  service: EndpointService,
  base: &WsConnectOptions,
) -> Result<ResolvedWsConnectOptions, WsOptionsError> {
  let mut opts = base.clone().with_url(endpoints.base_url_for(service));
  if let Some((name, value)) = endpoints
    .ws_handshake_requirement(service)
    .required_extension_header()
    && !opts.default_headers().contains_key(name)
  {
    opts = opts.try_with_header(name, value)?;
  }
  opts.resolve()
}

fn build_subscription_connect_options(
  endpoints: &Endpoints,
  require_permessage_deflate: bool,
  base: &WsConnectOptions,
) -> Result<ResolvedWsConnectOptions, WsOptionsError> {
  if require_permessage_deflate {
    build_connect_options(endpoints, EndpointService::SubscriptionsWs, base)
  } else {
    base
      .clone()
      .with_url(endpoints.base_url_for(EndpointService::SubscriptionsWs))
      .resolve()
  }
}

fn has_permessage_deflate(resolved: &ResolvedWsConnectOptions) -> bool {
  resolved
    .default_headers()
    .get_all(SEC_WEBSOCKET_EXTENSIONS_HEADER)
    .iter()
    .filter_map(|v| v.to_str().ok())
    .any(|header| {
      header.split(',').any(|offer| {
        offer.split(';').next().is_some_and(|token| {
          token
            .trim()
            .eq_ignore_ascii_case(PERMESSAGE_DEFLATE_EXTENSION)
        })
      })
    })
}

#[inline]
const fn gateway_ws_service(version: GatewayWsVersion) -> EndpointService {
  match version {
    GatewayWsVersion::V1 => EndpointService::GatewayWsV1,
    _ => EndpointService::GatewayWsV2,
  }
}

#[inline]
fn combine_timeout(user: Option<Duration>, session: Option<Duration>) -> Option<Duration> {
  match (user, session) {
    (Some(u), Some(s)) => Some(u.min(s)),
    (Some(u), None) => Some(u),
    (None, Some(s)) => Some(s),
    (None, None) => None,
  }
}

fn text_from_bytes(bytes: Vec<u8>) -> Result<String, WsProtocolError> {
  String::from_utf8(bytes).map_err(|_| {
    WsProtocolError::Decode(DecodeError::InvalidUtf8(Utf8Bytes::from_static(
      "non-UTF-8 WebSocket frame",
    )))
  })
}

#[derive(Debug, Clone)]
struct HeartbeatClock {
  started_at: Instant,
  last_activity_ms: u64,
  awaiting_pong_since_ms: Option<u64>,
  ping_interval_ms: u64,
  pong_timeout_ms: u64,
  #[cfg(test)]
  test_now_ms: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
}

impl HeartbeatClock {
  fn new(ping_interval_ms: u64, pong_timeout_ms: u64) -> Self {
    Self {
      started_at: Instant::now(),
      last_activity_ms: 0,
      awaiting_pong_since_ms: None,
      ping_interval_ms,
      pong_timeout_ms,
      #[cfg(test)]
      test_now_ms: None,
    }
  }

  #[inline]
  fn now_ms(&self) -> u64 {
    #[cfg(test)]
    if let Some(now) = &self.test_now_ms {
      return now.load(std::sync::atomic::Ordering::SeqCst);
    }
    u64::try_from(self.started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
  }

  #[inline]
  const fn on_activity(&mut self, now_ms: u64) {
    self.last_activity_ms = now_ms;
    self.awaiting_pong_since_ms = None;
  }

  #[inline]
  const fn on_ping_sent(&mut self, now_ms: u64) {
    self.awaiting_pong_since_ms = Some(now_ms);
  }

  #[inline]
  fn next_timeout_delay(&self, connected: bool) -> Option<Duration> {
    if !connected {
      return None;
    }
    let deadline_ms = if let Some(sent_at) = self.awaiting_pong_since_ms {
      sent_at.saturating_add(self.pong_timeout_ms)
    } else if self.ping_interval_ms > 0 {
      self.last_activity_ms.saturating_add(self.ping_interval_ms)
    } else {
      return None;
    };
    Some(Duration::from_millis(
      deadline_ms.saturating_sub(self.now_ms()),
    ))
  }
}

trait DisconnectSession {
  fn disconnect(&mut self);
}

impl DisconnectSession for WsSubscriptionSession {
  fn disconnect(&mut self) {
    self.on_disconnected();
  }
}

impl DisconnectSession for WsGatewaySession {
  fn disconnect(&mut self) {
    self.on_disconnected();
  }
}

struct WriteGuard<'a, S: DisconnectSession> {
  session: &'a mut S,
  armed: bool,
}

impl<S: DisconnectSession> WriteGuard<'_, S> {
  fn complete(mut self) {
    self.armed = false;
  }
}

impl<S: DisconnectSession> Drop for WriteGuard<'_, S> {
  fn drop(&mut self) {
    if self.armed {
      self.session.disconnect();
    }
  }
}

fn send_sync<S: DisconnectSession, T: SyncWsTransport>(
  session: &mut S,
  transport: &mut T,
  frame: WsFrame,
) -> Result<(), WsClientError<T::Error>> {
  transport.send_frame(frame).map_err(|error| {
    session.disconnect();
    WsClientError::Transport(error)
  })
}

async fn send_async<S: DisconnectSession, T: AsyncWsTransport>(
  session: &mut S,
  transport: &mut T,
  frame: WsFrame,
) -> Result<(), WsClientError<T::Error>> {
  let guard = WriteGuard {
    session,
    armed: true,
  };
  match transport.send_frame(frame).await {
    Ok(()) => {
      guard.complete();
      Ok(())
    }
    Err(error) => Err(WsClientError::Transport(error)),
  }
}

enum DeadlineResult<T> {
  Ready(T),
  Elapsed,
}

async fn before_deadline<F: Future>(
  future: F,
  timeout: Duration,
  clock: &HeartbeatClock,
) -> DeadlineResult<F::Output> {
  let mut future = Box::pin(future);
  let delay_ms = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
  let deadline = clock.now_ms().saturating_add(delay_ms);
  #[cfg(test)]
  if let Some(now) = &clock.test_now_ms {
    return poll_fn(|cx| {
      if let Poll::Ready(value) = future.as_mut().poll(cx) {
        return Poll::Ready(DeadlineResult::Ready(value));
      }
      if now.load(std::sync::atomic::Ordering::SeqCst) >= deadline {
        Poll::Ready(DeadlineResult::Elapsed)
      } else {
        Poll::Pending
      }
    })
    .await;
  }
  loop {
    let remaining = deadline.saturating_sub(clock.now_ms());
    // Bound each timer so constructing it cannot overflow Instant.
    let mut timer = Box::pin(futures_timer::Delay::new(Duration::from_millis(
      remaining.min(86_400_000),
    )));
    let result = poll_fn(|cx| {
      if let Poll::Ready(value) = future.as_mut().poll(cx) {
        return Poll::Ready(Some(value));
      }
      if timer.as_mut().poll(cx).is_ready() {
        Poll::Ready(None)
      } else {
        Poll::Pending
      }
    })
    .await;
    if let Some(value) = result {
      return DeadlineResult::Ready(value);
    }
    if clock.now_ms() >= deadline {
      return DeadlineResult::Elapsed;
    }
  }
}

async fn send_async_control<S: DisconnectSession, T: AsyncWsTransport>(
  session: &mut S,
  transport: &mut T,
  frame: WsFrame,
  clock: &HeartbeatClock,
) -> Result<(), WsClientError<T::Error>> {
  let limit = Duration::from_millis(clock.pong_timeout_ms);
  let timeout = clock
    .next_timeout_delay(true)
    .map_or(limit, |remaining| remaining.min(limit));
  let guard = WriteGuard {
    session,
    armed: true,
  };
  match before_deadline(transport.send_frame(frame), timeout, clock).await {
    DeadlineResult::Ready(Ok(())) => {
      guard.complete();
      Ok(())
    }
    DeadlineResult::Ready(Err(error)) => Err(WsClientError::Transport(error)),
    DeadlineResult::Elapsed => Err(WsClientError::HeartbeatTimeout),
  }
}

enum TimedRead<E> {
  Frame(Result<Option<WsFrame>, E>),
  Elapsed,
}

async fn read_before_deadline<T: AsyncWsTransport>(
  transport: &mut T,
  timeout: Option<Duration>,
  clock: &HeartbeatClock,
) -> TimedRead<T::Error> {
  match timeout {
    Some(timeout) => match before_deadline(transport.read_frame(), timeout, clock).await {
      DeadlineResult::Ready(frame) => TimedRead::Frame(frame),
      DeadlineResult::Elapsed => TimedRead::Elapsed,
    },
    None => TimedRead::Frame(transport.read_frame().await),
  }
}

// ── Subscriptions WebSocket Clients (`/gateway/v1/subscribe`) ────────────────

/// Synchronous Nado Subscriptions WebSocket client driving [`WsSubscriptionSession`] over any
/// [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsClient<T> {
  endpoints: Endpoints,
  session: WsSubscriptionSession,
  transport: T,
  clock: HeartbeatClock,
}

impl<T> SyncWsClient<T> {
  /// Returns the resolved Nado [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsSubscriptionSession`].
  #[inline]
  pub const fn session(&self) -> &WsSubscriptionSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsSubscriptionSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsSubscriptionSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Consumes this client and returns `(session, transport)` so desired subscriptions can be
  /// replayed on a subsequent [`connect_with_session`](Self::connect_with_session) call.
  #[inline]
  pub fn into_parts(self) -> (WsSubscriptionSession, T) {
    (self.session, self.transport)
  }

  /// Returns the duration until the next heartbeat ping or pong-timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    self.clock.next_timeout_delay(self.session.is_connected())
  }
}

impl<T: SyncWsTransport> SyncWsClient<T> {
  /// Connects synchronously to Nado Subscriptions WS (`/gateway/v1/subscribe`) using `connector`
  /// and `options`.
  pub fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    Self::connect_with_session(
      connector,
      WsSubscriptionSession::new(options.subscription),
      options,
    )
  }

  /// Connects synchronously to Nado Subscriptions WS reusing an existing [`WsSubscriptionSession`]
  /// so desired public streams replay automatically and private streams signal
  /// [`WsSessionEvent::ReauthenticationRequired`].
  pub fn connect_with_session<C>(
    connector: &C,
    mut session: WsSubscriptionSession,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let require_deflate = session.config().require_permessage_deflate();
    let endpoints = options.endpoints.resolve()?;
    let resolved =
      build_subscription_connect_options(&endpoints, require_deflate, &options.connect)?;
    let deflate_offered = has_permessage_deflate(&resolved);
    if require_deflate && !deflate_offered {
      return Err(WsClientError::Protocol(WsProtocolError::DeflateRequired));
    }
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let hb = session.config().heartbeat();
    let clock = HeartbeatClock::new(hb.ping_interval_ms(), hb.pong_timeout_ms());
    session.on_connected(0, deflate_offered, &DefaultJsonCodec::default())?;
    let mut client = Self {
      endpoints,
      session,
      transport,
      clock,
    };
    client.flush_outbound()?;
    Ok(client)
  }

  /// Flushes all queued outbound frames from [`WsSubscriptionSession`] through the transport.
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          send_sync(
            &mut self.session,
            &mut self.transport,
            WsFrame::Text(text.as_str().to_owned()),
          )?;
          sent += 1;
        }
        WsOutbound::SendPing => {
          self.clock.on_ping_sent(self.clock.now_ms());
          send_sync(
            &mut self.session,
            &mut self.transport,
            WsFrame::Ping(Vec::new()),
          )?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          send_sync(
            &mut self.session,
            &mut self.transport,
            WsFrame::Pong(payload),
          )?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Sends an EIP-712 signed `authenticate` command for private streams using the default JSON
  /// codec.
  pub fn authenticate(
    &mut self,
    tx: StreamAuthenticationTx,
    signature: SignatureHex,
  ) -> Result<u64, WsClientError<T::Error>> {
    self.authenticate_with_codec(tx, signature, &DefaultJsonCodec::default())
  }

  /// Sends an EIP-712 signed `authenticate` command for private streams using a custom
  /// [`JsonCodec`].
  pub fn authenticate_with_codec<C: JsonCodec>(
    &mut self,
    tx: StreamAuthenticationTx,
    signature: SignatureHex,
    codec: &C,
  ) -> Result<u64, WsClientError<T::Error>> {
    let id = self.session.authenticate(tx, signature, codec)?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Registers `spec` as desired and flushes its outbound `subscribe` frame using the default JSON
  /// codec.
  pub fn subscribe(&mut self, spec: WsStreamSpec) -> Result<Option<u64>, WsClientError<T::Error>> {
    self.subscribe_with_codec(spec, &DefaultJsonCodec::default())
  }

  /// Registers `spec` as desired and flushes its outbound `subscribe` frame using a custom
  /// [`JsonCodec`].
  pub fn subscribe_with_codec<C: JsonCodec>(
    &mut self,
    spec: WsStreamSpec,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.subscribe(spec, codec)?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Removes `spec` from desired subscriptions and flushes its outbound `unsubscribe` frame using
  /// the default JSON codec.
  pub fn unsubscribe(
    &mut self,
    spec: WsStreamSpec,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self.unsubscribe_with_codec(spec, &DefaultJsonCodec::default())
  }

  /// Removes `spec` from desired subscriptions and flushes its outbound `unsubscribe` frame using
  /// a custom [`JsonCodec`].
  pub fn unsubscribe_with_codec<C: JsonCodec>(
    &mut self,
    spec: WsStreamSpec,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.unsubscribe(spec, codec)?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Sends a `method: "list"` inspection command using the default JSON codec.
  pub fn list_subscriptions(&mut self) -> Result<u64, WsClientError<T::Error>> {
    self.list_subscriptions_with_codec(&DefaultJsonCodec::default())
  }

  /// Sends a `method: "list"` inspection command using a custom [`JsonCodec`].
  pub fn list_subscriptions_with_codec<C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<u64, WsClientError<T::Error>> {
    let id = self.session.list_subscriptions(codec)?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Advances heartbeat timers, flushes outbound frames, and waits up to `read_timeout` for the
  /// next [`WsSessionEvent`] using the default JSON codec.
  pub fn next_event(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsSessionEvent>, WsClientError<T::Error>> {
    self.next_event_with_codec(read_timeout, &DefaultJsonCodec::default())
  }

  /// Advances heartbeat timers, flushes outbound frames, and waits up to `read_timeout` for the
  /// next [`WsSessionEvent`] using a custom [`JsonCodec`].
  pub fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    read_timeout: Option<Duration>,
    codec: &C,
  ) -> Result<Option<WsSessionEvent>, WsClientError<T::Error>> {
    let deadline = read_timeout.and_then(|timeout| Instant::now().checked_add(timeout));
    loop {
      if !self.session.is_connected() {
        self.flush_outbound()?;
        return self
          .session
          .poll_event()
          .map(Some)
          .ok_or(WsClientError::Closed);
      }
      if let Some(ev) = self.session.poll_event() {
        return Ok(Some(ev));
      }
      if deadline.is_some_and(|at| Instant::now() >= at) {
        return Ok(None);
      }
      self.session.on_tick(self.clock.now_ms());
      self.flush_outbound()?;
      if let Some(ev) = self.session.poll_event() {
        return Ok(Some(ev));
      }

      let remaining = deadline.map(|at| at.saturating_duration_since(Instant::now()));
      let heartbeat_timeout = self.next_timeout_delay();
      if remaining.is_some_and(|duration| duration.is_zero()) {
        return Ok(None);
      }
      if heartbeat_timeout.is_some_and(|duration| duration.is_zero()) {
        continue;
      }
      let effective_timeout = combine_timeout(remaining, heartbeat_timeout);
      let started = Instant::now();
      let started_ms = self.clock.now_ms();
      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(|error| {
          self.session.on_disconnected();
          WsClientError::Transport(error)
        })? {
        Some(WsFrame::Text(text)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_text_frame(now, &text, codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          let text = text_from_bytes(bytes)?;
          self.session.on_text_frame(now, &text, codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Ping(payload)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_ping(now, &payload);
          self.flush_outbound()?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          self.session.on_tick(self.clock.now_ms());
          self.flush_outbound()?;
          if let Some(event) = self.session.poll_event() {
            return Ok(Some(event));
          }
          if deadline.is_some_and(|at| Instant::now() >= at)
            || heartbeat_timeout.is_none()
            || (effective_timeout.is_some_and(|timeout| started.elapsed() < timeout)
              && !heartbeat_timeout.is_some_and(|timeout| {
                u128::from(self.clock.now_ms().saturating_sub(started_ms)) >= timeout.as_millis()
              }))
          {
            return Ok(None);
          }
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous Nado Subscriptions WebSocket client driving [`WsSubscriptionSession`] over any
/// [`AsyncWsTransport`].
///
/// The transport's pending `read_frame` future must be cancellation-safe: heartbeat deadlines
/// drop it before sending a ping or closing the connection.
#[derive(Debug)]
pub struct AsyncWsClient<T> {
  endpoints: Endpoints,
  session: WsSubscriptionSession,
  transport: T,
  clock: HeartbeatClock,
}

impl<T> AsyncWsClient<T> {
  /// Returns the resolved Nado [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsSubscriptionSession`].
  #[inline]
  pub const fn session(&self) -> &WsSubscriptionSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsSubscriptionSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsSubscriptionSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Consumes this client and returns `(session, transport)` so desired subscriptions can be
  /// replayed on a subsequent [`connect_with_session`](Self::connect_with_session) call.
  #[inline]
  pub fn into_parts(self) -> (WsSubscriptionSession, T) {
    (self.session, self.transport)
  }

  /// Returns the duration until the next heartbeat ping or pong-timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    self.clock.next_timeout_delay(self.session.is_connected())
  }
}

impl<T: AsyncWsTransport> AsyncWsClient<T> {
  /// Connects asynchronously to Nado Subscriptions WS (`/gateway/v1/subscribe`) using `connector`
  /// and `options`.
  pub async fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    Self::connect_with_session(
      connector,
      WsSubscriptionSession::new(options.subscription),
      options,
    )
    .await
  }

  /// Connects asynchronously to Nado Subscriptions WS reusing an existing
  /// [`WsSubscriptionSession`].
  pub async fn connect_with_session<C>(
    connector: &C,
    mut session: WsSubscriptionSession,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let require_deflate = session.config().require_permessage_deflate();
    let endpoints = options.endpoints.resolve()?;
    let resolved =
      build_subscription_connect_options(&endpoints, require_deflate, &options.connect)?;
    let deflate_offered = has_permessage_deflate(&resolved);
    if require_deflate && !deflate_offered {
      return Err(WsClientError::Protocol(WsProtocolError::DeflateRequired));
    }
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let hb = session.config().heartbeat();
    let clock = HeartbeatClock::new(hb.ping_interval_ms(), hb.pong_timeout_ms());
    session.on_connected(0, deflate_offered, &DefaultJsonCodec::default())?;
    let mut client = Self {
      endpoints,
      session,
      transport,
      clock,
    };
    client.flush_outbound().await?;
    Ok(client)
  }

  /// Flushes all queued outbound frames from [`WsSubscriptionSession`] through the transport
  /// asynchronously.
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          send_async(
            &mut self.session,
            &mut self.transport,
            WsFrame::Text(text.as_str().to_owned()),
          )
          .await?;
          sent += 1;
        }
        WsOutbound::SendPing => {
          self.clock.on_ping_sent(self.clock.now_ms());
          send_async_control(
            &mut self.session,
            &mut self.transport,
            WsFrame::Ping(Vec::new()),
            &self.clock,
          )
          .await?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          send_async_control(
            &mut self.session,
            &mut self.transport,
            WsFrame::Pong(payload),
            &self.clock,
          )
          .await?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances heartbeat timers asynchronously, flushing any scheduled Ping frame and returning any
  /// buffered [`WsSessionEvent`].
  pub async fn tick_timeout(&mut self) -> Result<Option<WsSessionEvent>, WsClientError<T::Error>> {
    self.session.on_tick(self.clock.now_ms());
    self.flush_outbound().await?;
    Ok(self.session.poll_event())
  }

  /// Sends an EIP-712 signed `authenticate` command for private streams asynchronously using the
  /// default JSON codec.
  pub async fn authenticate(
    &mut self,
    tx: StreamAuthenticationTx,
    signature: SignatureHex,
  ) -> Result<u64, WsClientError<T::Error>> {
    self
      .authenticate_with_codec(tx, signature, &DefaultJsonCodec::default())
      .await
  }

  /// Sends an EIP-712 signed `authenticate` command for private streams asynchronously using a
  /// custom [`JsonCodec`].
  pub async fn authenticate_with_codec<C: JsonCodec>(
    &mut self,
    tx: StreamAuthenticationTx,
    signature: SignatureHex,
    codec: &C,
  ) -> Result<u64, WsClientError<T::Error>> {
    let id = self.session.authenticate(tx, signature, codec)?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Registers `spec` as desired and flushes its outbound `subscribe` frame asynchronously using
  /// the default JSON codec.
  pub async fn subscribe(
    &mut self,
    spec: WsStreamSpec,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self
      .subscribe_with_codec(spec, &DefaultJsonCodec::default())
      .await
  }

  /// Registers `spec` as desired and flushes its outbound `subscribe` frame asynchronously using a
  /// custom [`JsonCodec`].
  pub async fn subscribe_with_codec<C: JsonCodec>(
    &mut self,
    spec: WsStreamSpec,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.subscribe(spec, codec)?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Removes `spec` from desired subscriptions and flushes its outbound `unsubscribe` frame
  /// asynchronously using the default JSON codec.
  pub async fn unsubscribe(
    &mut self,
    spec: WsStreamSpec,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self
      .unsubscribe_with_codec(spec, &DefaultJsonCodec::default())
      .await
  }

  /// Removes `spec` from desired subscriptions and flushes its outbound `unsubscribe` frame
  /// asynchronously using a custom [`JsonCodec`].
  pub async fn unsubscribe_with_codec<C: JsonCodec>(
    &mut self,
    spec: WsStreamSpec,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.unsubscribe(spec, codec)?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Sends a `method: "list"` inspection command asynchronously using the default JSON codec.
  pub async fn list_subscriptions(&mut self) -> Result<u64, WsClientError<T::Error>> {
    self
      .list_subscriptions_with_codec(&DefaultJsonCodec::default())
      .await
  }

  /// Sends a `method: "list"` inspection command asynchronously using a custom [`JsonCodec`].
  pub async fn list_subscriptions_with_codec<C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<u64, WsClientError<T::Error>> {
    let id = self.session.list_subscriptions(codec)?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Awaits the next [`WsSessionEvent`] using the default JSON codec, automatically replying to
  /// RFC 6455 Ping frames.
  pub async fn next_event(&mut self) -> Result<WsSessionEvent, WsClientError<T::Error>> {
    self
      .next_event_with_codec(&DefaultJsonCodec::default())
      .await
  }

  /// Awaits the next [`WsSessionEvent`] using a custom [`JsonCodec`], automatically replying to
  /// RFC 6455 Ping frames.
  pub async fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<WsSessionEvent, WsClientError<T::Error>> {
    loop {
      if !self.session.is_connected() {
        self.flush_outbound().await?;
        return self.session.poll_event().ok_or(WsClientError::Closed);
      }
      if let Some(ev) = self.session.poll_event() {
        return Ok(ev);
      }
      if let Some(ev) = self.tick_timeout().await? {
        return Ok(ev);
      }
      let timeout = self.next_timeout_delay();
      let frame = match read_before_deadline(&mut self.transport, timeout, &self.clock).await {
        TimedRead::Elapsed => continue,
        TimedRead::Frame(Ok(frame)) => frame,
        TimedRead::Frame(Err(error)) => {
          self.session.on_disconnected();
          return Err(WsClientError::Transport(error));
        }
      };
      match frame {
        Some(WsFrame::Text(text)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_text_frame(now, &text, codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          let text = text_from_bytes(bytes)?;
          self.session.on_text_frame(now, &text, codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Ping(payload)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_ping(now, &payload);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

// ── Gateway Execution WebSocket Clients (`/gateway/v1/ws` & `/gateway/ws/v2`) ─

/// Synchronous Nado Gateway Execution WebSocket client driving [`WsGatewaySession`] over any
/// [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncGatewayWsClient<T> {
  endpoints: Endpoints,
  session: WsGatewaySession,
  transport: T,
  clock: HeartbeatClock,
}

impl<T> SyncGatewayWsClient<T> {
  /// Returns the resolved Nado [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsGatewaySession`].
  #[inline]
  pub const fn session(&self) -> &WsGatewaySession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsGatewaySession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsGatewaySession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Returns the transport only when no request or undrained outcome would be lost.
  ///
  /// On refusal, the original client is returned. Use [`Self::into_parts`] to retain the session.
  pub fn into_transport(self) -> Result<T, Box<Self>> {
    if self.session.in_flight_count() != 0 || self.session.has_outcomes() {
      Err(Box::new(self))
    } else {
      Ok(self.transport)
    }
  }

  /// Consumes the client, settling pending requests and retaining the session and transport.
  pub fn into_parts(mut self) -> (WsGatewaySession, T) {
    self.session.on_disconnected();
    (self.session, self.transport)
  }

  /// Returns the duration until the next heartbeat ping or pong-timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    self.clock.next_timeout_delay(self.session.is_connected())
  }
}

impl<T: SyncWsTransport> SyncGatewayWsClient<T> {
  /// Connects synchronously to Nado Gateway Execution WS (`/gateway/v1/ws` or `/gateway/ws/v2`
  /// according to `options.gateway_config().version()`).
  pub fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let endpoints = options.endpoints.resolve()?;
    let service = gateway_ws_service(options.gateway.version());
    let resolved = build_connect_options(&endpoints, service, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let mut session = WsGatewaySession::new(options.gateway);
    let hb = options.gateway.heartbeat();
    let clock = HeartbeatClock::new(hb.ping_interval_ms(), hb.pong_timeout_ms());
    session.on_connected(0);
    Ok(Self {
      endpoints,
      session,
      transport,
      clock,
    })
  }

  /// Flushes all queued outbound frames from [`WsGatewaySession`] through the transport.
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          send_sync(
            &mut self.session,
            &mut self.transport,
            WsFrame::Text(text.as_str().to_owned()),
          )?;
          sent += 1;
        }
        WsOutbound::SendPing => {
          self.clock.on_ping_sent(self.clock.now_ms());
          send_sync(
            &mut self.session,
            &mut self.transport,
            WsFrame::Ping(Vec::new()),
          )?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          send_sync(
            &mut self.session,
            &mut self.transport,
            WsFrame::Pong(payload),
          )?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Sends a [`GatewayQuery`] over Gateway Execution WS (`Ok(None)` on both v1 and v2, as Nado
  /// Gateway queries do not carry a request `id`) using the default JSON codec.
  pub fn send_query(
    &mut self,
    query: GatewayQuery,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self.send_query_with_codec(query, &DefaultJsonCodec::default())
  }

  /// Sends a [`GatewayQuery`] over Gateway Execution WS using a custom [`JsonCodec`].
  pub fn send_query_with_codec<C: JsonCodec>(
    &mut self,
    query: GatewayQuery,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.send_query(query, codec)?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Sends a signed [`GatewayExecute`] over Gateway Execution WS (`Ok(None)` on v1, or
  /// `Ok(Some(id))` on v2 when the execute carries an embedded `id`) using the default JSON codec.
  pub fn send_execute(
    &mut self,
    execute: GatewayExecute,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self.send_execute_with_codec(execute, &DefaultJsonCodec::default())
  }

  /// Sends a signed [`GatewayExecute`] over Gateway Execution WS using a custom [`JsonCodec`].
  pub fn send_execute_with_codec<C: JsonCodec>(
    &mut self,
    execute: GatewayExecute,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.send_execute(execute, codec)?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Advances heartbeat timers and reads the next typed Gateway response.
  ///
  /// A failed projection retains the raw frame and matched request in the protocol error.
  /// For concurrent requests, use [`Self::next_raw_response`] to select the correct type first.
  pub fn next_response<R: DeserializeOwned>(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<GatewayResponse<R>>, WsClientError<T::Error>> {
    self.next_response_with_codec(read_timeout, &DefaultJsonCodec::default())
  }

  /// Reads and projects the next Gateway response with a custom codec.
  pub fn next_response_with_codec<R: DeserializeOwned, C: JsonCodec>(
    &mut self,
    read_timeout: Option<Duration>,
    codec: &C,
  ) -> Result<Option<GatewayResponse<R>>, WsClientError<T::Error>> {
    if self.session.in_flight_count() > 1 {
      return Err(WsClientError::RawResponseRequired);
    }
    let Some(reply) = self.next_raw_response_with_codec(read_timeout, codec)? else {
      return Ok(None);
    };
    reply
      .into_response(codec)
      .map(Some)
      .map_err(|failure| WsClientError::Protocol(WsProtocolError::GatewayResponse(failure)))
  }

  /// Reads the next raw Gateway frame and its matching request, if any.
  pub fn next_raw_response(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsGatewayReply>, WsClientError<T::Error>> {
    self.next_raw_response_with_codec(read_timeout, &DefaultJsonCodec::default())
  }

  /// Reads the next raw Gateway frame, using `codec` to match its envelope.
  pub fn next_raw_response_with_codec<C: JsonCodec>(
    &mut self,
    read_timeout: Option<Duration>,
    codec: &C,
  ) -> Result<Option<WsGatewayReply>, WsClientError<T::Error>> {
    let deadline = read_timeout.and_then(|timeout| Instant::now().checked_add(timeout));
    loop {
      if !self.session.is_connected() {
        self.flush_outbound()?;
        return Err(WsClientError::Closed);
      }
      if deadline.is_some_and(|at| Instant::now() >= at) {
        return Ok(None);
      }
      self.session.on_tick(self.clock.now_ms());
      self.flush_outbound()?;

      let remaining = deadline.map(|at| at.saturating_duration_since(Instant::now()));
      let heartbeat_timeout = self.next_timeout_delay();
      if remaining.is_some_and(|duration| duration.is_zero()) {
        return Ok(None);
      }
      if heartbeat_timeout.is_some_and(|duration| duration.is_zero()) {
        continue;
      }
      let effective_timeout = combine_timeout(remaining, heartbeat_timeout);
      let started = Instant::now();
      let started_ms = self.clock.now_ms();
      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(|error| {
          self.session.on_disconnected();
          WsClientError::Transport(error)
        })? {
        Some(WsFrame::Text(text)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          return Ok(Some(self.session.receive_response(
            now,
            text.as_bytes(),
            codec,
          )));
        }
        Some(WsFrame::Binary(bytes)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          return Ok(Some(self.session.receive_response(now, &bytes, codec)));
        }
        Some(WsFrame::Ping(payload)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_ping(now, &payload);
          self.flush_outbound()?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          self.session.on_tick(self.clock.now_ms());
          self.flush_outbound()?;
          if deadline.is_some_and(|at| Instant::now() >= at)
            || heartbeat_timeout.is_none()
            || (effective_timeout.is_some_and(|timeout| started.elapsed() < timeout)
              && !heartbeat_timeout.is_some_and(|timeout| {
                u128::from(self.clock.now_ms().saturating_sub(started_ms)) >= timeout.as_millis()
              }))
          {
            return Ok(None);
          }
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous Nado Gateway Execution WebSocket client driving [`WsGatewaySession`] over any
/// [`AsyncWsTransport`].
///
/// The transport's pending `read_frame` future must be cancellation-safe: heartbeat deadlines
/// drop it before sending a ping or closing the connection.
#[derive(Debug)]
pub struct AsyncGatewayWsClient<T> {
  endpoints: Endpoints,
  session: WsGatewaySession,
  transport: T,
  clock: HeartbeatClock,
}

impl<T> AsyncGatewayWsClient<T> {
  /// Returns the resolved Nado [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsGatewaySession`].
  #[inline]
  pub const fn session(&self) -> &WsGatewaySession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsGatewaySession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsGatewaySession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Returns the transport only when no request or undrained outcome would be lost.
  ///
  /// On refusal, the original client is returned. Use [`Self::into_parts`] to retain the session.
  pub fn into_transport(self) -> Result<T, Box<Self>> {
    if self.session.in_flight_count() != 0 || self.session.has_outcomes() {
      Err(Box::new(self))
    } else {
      Ok(self.transport)
    }
  }

  /// Consumes the client, settling pending requests and retaining the session and transport.
  pub fn into_parts(mut self) -> (WsGatewaySession, T) {
    self.session.on_disconnected();
    (self.session, self.transport)
  }

  /// Returns the duration until the next heartbeat ping or pong-timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    self.clock.next_timeout_delay(self.session.is_connected())
  }
}

impl<T: AsyncWsTransport> AsyncGatewayWsClient<T> {
  /// Connects asynchronously to Nado Gateway Execution WS (`/gateway/v1/ws` or `/gateway/ws/v2`
  /// according to `options.gateway_config().version()`).
  pub async fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let endpoints = options.endpoints.resolve()?;
    let service = gateway_ws_service(options.gateway.version());
    let resolved = build_connect_options(&endpoints, service, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let mut session = WsGatewaySession::new(options.gateway);
    let hb = options.gateway.heartbeat();
    let clock = HeartbeatClock::new(hb.ping_interval_ms(), hb.pong_timeout_ms());
    session.on_connected(0);
    Ok(Self {
      endpoints,
      session,
      transport,
      clock,
    })
  }

  /// Flushes all queued outbound frames from [`WsGatewaySession`] through the transport
  /// asynchronously.
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          send_async(
            &mut self.session,
            &mut self.transport,
            WsFrame::Text(text.as_str().to_owned()),
          )
          .await?;
          sent += 1;
        }
        WsOutbound::SendPing => {
          self.clock.on_ping_sent(self.clock.now_ms());
          send_async_control(
            &mut self.session,
            &mut self.transport,
            WsFrame::Ping(Vec::new()),
            &self.clock,
          )
          .await?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          send_async_control(
            &mut self.session,
            &mut self.transport,
            WsFrame::Pong(payload),
            &self.clock,
          )
          .await?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances heartbeat timers asynchronously and flushes any scheduled Ping frame.
  pub async fn tick_timeout(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_tick(self.clock.now_ms());
    let _ = self.flush_outbound().await?;
    Ok(())
  }

  /// Sends a [`GatewayQuery`] over Gateway Execution WS asynchronously (`Ok(None)` on both v1 and
  /// v2, as Nado Gateway queries do not carry a request `id`) using the default JSON codec.
  pub async fn send_query(
    &mut self,
    query: GatewayQuery,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self
      .send_query_with_codec(query, &DefaultJsonCodec::default())
      .await
  }

  /// Sends a [`GatewayQuery`] over Gateway Execution WS asynchronously using a custom
  /// [`JsonCodec`].
  pub async fn send_query_with_codec<C: JsonCodec>(
    &mut self,
    query: GatewayQuery,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.send_query(query, codec)?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Sends a signed [`GatewayExecute`] over Gateway Execution WS asynchronously (`Ok(None)` on v1,
  /// or `Ok(Some(id))` on v2 when the execute carries an embedded `id`) using the default JSON
  /// codec.
  pub async fn send_execute(
    &mut self,
    execute: GatewayExecute,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self
      .send_execute_with_codec(execute, &DefaultJsonCodec::default())
      .await
  }

  /// Sends a signed [`GatewayExecute`] over Gateway Execution WS asynchronously using a custom
  /// [`JsonCodec`].
  pub async fn send_execute_with_codec<C: JsonCodec>(
    &mut self,
    execute: GatewayExecute,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.send_execute(execute, codec)?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Awaits the next typed Gateway response.
  ///
  /// A failed projection retains the raw frame and matched request in the protocol error. For
  /// concurrent requests, use [`Self::next_raw_response`] to select the correct type first.
  pub async fn next_response<R: DeserializeOwned>(
    &mut self,
  ) -> Result<GatewayResponse<R>, WsClientError<T::Error>> {
    self
      .next_response_with_codec(&DefaultJsonCodec::default())
      .await
  }

  /// Reads and projects the next Gateway response with a custom codec.
  pub async fn next_response_with_codec<R: DeserializeOwned, C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<GatewayResponse<R>, WsClientError<T::Error>> {
    if self.session.in_flight_count() > 1 {
      return Err(WsClientError::RawResponseRequired);
    }
    let reply = self.next_raw_response_with_codec(codec).await?;
    reply
      .into_response(codec)
      .map_err(|failure| WsClientError::Protocol(WsProtocolError::GatewayResponse(failure)))
  }

  /// Awaits the next raw Gateway frame and its matching request, if any.
  pub async fn next_raw_response(&mut self) -> Result<WsGatewayReply, WsClientError<T::Error>> {
    self
      .next_raw_response_with_codec(&DefaultJsonCodec::default())
      .await
  }

  /// Awaits the next raw Gateway frame, using `codec` to match its envelope.
  pub async fn next_raw_response_with_codec<C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<WsGatewayReply, WsClientError<T::Error>> {
    loop {
      if !self.session.is_connected() {
        self.flush_outbound().await?;
        return Err(WsClientError::Closed);
      }
      self.tick_timeout().await?;
      let timeout = self.next_timeout_delay();
      let frame = match read_before_deadline(&mut self.transport, timeout, &self.clock).await {
        TimedRead::Elapsed => continue,
        TimedRead::Frame(Ok(frame)) => frame,
        TimedRead::Frame(Err(error)) => {
          self.session.on_disconnected();
          return Err(WsClientError::Transport(error));
        }
      };
      match frame {
        Some(WsFrame::Text(text)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          return Ok(self.session.receive_response(now, text.as_bytes(), codec));
        }
        Some(WsFrame::Binary(bytes)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          return Ok(self.session.receive_response(now, &bytes, codec));
        }
        Some(WsFrame::Ping(payload)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_ping(now, &payload);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = self.clock.now_ms();
          self.clock.on_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

// ── Concrete Tungstenite & Tokio-Tungstenite Aliases ─────────────────────────

/// Blocking Nado Subscriptions WebSocket client backed by
/// [`tidecurl_transport::TungsteniteTransport`].
///
/// The upgrade handshake advertises `Sec-WebSocket-Extensions: permessage-deflate` when required;
/// deployments needing frame-level RFC 7692 payload decompression can plug a custom
/// [`SyncWsTransport`] into [`SyncWsClient`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsClient = SyncWsClient<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsClient {
  /// Connects synchronously to Nado Subscriptions WS (`/gateway/v1/subscribe`) using `tungstenite`
  /// and the shared default `rustls` configuration.
  pub fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, options)
  }
}

/// Asynchronous Nado Subscriptions WebSocket client backed by
/// [`tidecurl_transport::TokioTungsteniteTransport`].
///
/// The upgrade handshake advertises `Sec-WebSocket-Extensions: permessage-deflate` when required;
/// deployments needing frame-level RFC 7692 payload decompression can plug a custom
/// [`AsyncWsTransport`] into [`AsyncWsClient`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsClient = AsyncWsClient<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsClient {
  /// Connects asynchronously to Nado Subscriptions WS (`/gateway/v1/subscribe`) using
  /// `tokio-tungstenite` and the shared default `rustls` configuration.
  pub async fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, options).await
  }
}

/// Blocking Nado Gateway Execution WebSocket client backed by
/// [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteGatewayWsClient = SyncGatewayWsClient<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteGatewayWsClient {
  /// Connects synchronously to Nado Gateway Execution WS using `tungstenite` and the shared
  /// default `rustls` configuration.
  pub fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, options)
  }
}

/// Asynchronous Nado Gateway Execution WebSocket client backed by
/// [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteGatewayWsClient = AsyncGatewayWsClient<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteGatewayWsClient {
  /// Connects asynchronously to Nado Gateway Execution WS using `tokio-tungstenite` and the shared
  /// default `rustls` configuration.
  pub async fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, options).await
  }
}

#[cfg(test)]
mod tests;
