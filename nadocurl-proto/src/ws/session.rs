//! Transport-blind Nado WebSocket session state machines for Subscriptions WS
//! (`/gateway/v1/subscribe`, with mandatory RFC 7692 `permessage-deflate` enforcement) and
//! Gateway Execution WS v1/v2 (`/gateway/v1/ws` & `/gateway/ws/v2`).

use std::{
  boxed::Box,
  collections::{BTreeMap, BTreeSet, VecDeque},
  vec::Vec,
};

use nadocurl_types::{
  GatewayResponse, InvalidSignatureHexError, ProductId, SignatureHex, Subaccount, TimestampMs,
  TimestampNs, Utf8Bytes,
  gateway::{execute::GatewayExecute, query::GatewayQuery},
  ws::{
    StreamAuthenticationTx, WsAck, WsAuthRequest, WsEvent, WsGatewayRequest,
    WsListSubscriptionsRequest, WsMessage, WsStreamSpec, WsSubscribeRequest, WsSubscriptionCommand,
    WsUnsubscribeRequest,
  },
};
use tidecurl_utils::{
  HeartbeatAction, HeartbeatConfig, HeartbeatTracker, JsonCodec, SubscriptionSet,
  http::trim_ascii_whitespace, utf8_from_string,
};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError, WsProtocolError, WsServerError},
  network::{PERMESSAGE_DEFLATE_EXTENSION, SEC_WEBSOCKET_EXTENSIONS_HEADER},
};

/// Outbound transport action emitted by [`WsSubscriptionSession`] or [`WsGatewaySession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsOutbound {
  /// Send a UTF-8 JSON WebSocket text frame.
  SendText(Utf8Bytes),
  /// Send a WebSocket protocol Ping frame.
  SendPing,
  /// Send a WebSocket protocol Pong frame echoing the server's Ping payload.
  SendPong(Vec<u8>),
  /// Close the current transport socket and reconnect (pong timeout).
  Reconnect,
}

/// Configuration for [`WsSubscriptionSession`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsSubscriptionConfig {
  /// Heartbeat ping/pong idle timeouts.
  #[view(new(init(value = HeartbeatConfig::new())))]
  heartbeat: HeartbeatConfig,
  /// Enforce RFC 7692 `permessage-deflate` negotiation on connect (defaults to `true`, matching
  /// Nado's live HTTP `403` rejection when omitted).
  #[view(new(init(value = true)))]
  require_permessage_deflate: bool,
}

impl Default for WsSubscriptionConfig {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Inbound protocol event emitted by [`WsSubscriptionSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsSessionEvent {
  /// Transport connected (with `permessage-deflate` verified when required) and public
  /// subscriptions queued for replay.
  Connected,
  /// Transport disconnected; desired subscriptions retained for reconnect replay.
  Disconnected,
  /// Private stream EIP-712 `StreamAuthentication` succeeded on the active socket.
  Authenticated {
    /// Authenticated 32-byte subaccount.
    subaccount: Subaccount,
    /// Authentication expiry in Unix milliseconds.
    expiration: TimestampMs,
  },
  /// Session connected with desired private streams that require a fresh `authenticate` call
  /// before automatic replay.
  ReauthenticationRequired,
  /// Server acknowledged a client command (`subscribe`, `unsubscribe`, `list`, or `authenticate`).
  Ack(WsAck),
  /// Decoded public or private real-time push event.
  Push(Box<WsEvent>),
  /// Nanosecond timestamp discontinuity observed on a subscribed `book_depth` product stream.
  BookDepthGap {
    /// Affected product ID.
    product_id: ProductId,
    /// Previous frame's `max_timestamp`.
    expected_prev: TimestampNs,
    /// Incoming frame's `last_max_timestamp`.
    received_prev: TimestampNs,
  },
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum PendingCommand {
  Subscribe(WsStreamSpec),
  Unsubscribe(WsStreamSpec),
  List,
  Authenticate {
    subaccount: Subaccount,
    expiration: TimestampMs,
  },
}

/// Deterministic, clock-free Sans-I/O session state machine for Nado Subscriptions WebSocket
/// (`/gateway/v1/subscribe`).
///
/// Enforces Nado's mandatory RFC 7692 `permessage-deflate` handshake requirement, tracks public
/// and private subscriptions across reconnects, auto-replays desired private streams after
/// `authenticate` succeeds, and detects `book_depth` nanosecond timestamp gaps.
#[derive(Debug, Clone)]
pub struct WsSubscriptionSession {
  config: WsSubscriptionConfig,
  connected: bool,
  authenticated: Option<(Subaccount, TimestampMs)>,
  heartbeat: HeartbeatTracker,
  subscriptions: SubscriptionSet<WsStreamSpec>,
  book_depth_max_ts: BTreeMap<ProductId, TimestampNs>,
  next_id: u64,
  pending: BTreeMap<u64, PendingCommand>,
  outbound: VecDeque<WsOutbound>,
  events: VecDeque<WsSessionEvent>,
}

impl WsSubscriptionSession {
  /// Returns the mandatory HTTP Upgrade extension header required by Nado `/gateway/v1/subscribe`.
  #[inline]
  pub const fn required_upgrade_headers() -> [(&'static str, &'static str); 1] {
    [(
      SEC_WEBSOCKET_EXTENSIONS_HEADER,
      PERMESSAGE_DEFLATE_EXTENSION,
    )]
  }

  /// Creates a new disconnected [`WsSubscriptionSession`] with `config`.
  #[inline]
  pub const fn new(config: WsSubscriptionConfig) -> Self {
    Self {
      config,
      connected: false,
      authenticated: None,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      subscriptions: SubscriptionSet::new(),
      book_depth_max_ts: BTreeMap::new(),
      next_id: 1,
      pending: BTreeMap::new(),
      outbound: VecDeque::new(),
      events: VecDeque::new(),
    }
  }

  /// Returns the active [`WsSubscriptionConfig`].
  #[inline]
  pub const fn config(&self) -> WsSubscriptionConfig {
    self.config
  }

  /// Returns `true` when the transport is marked connected.
  #[inline]
  pub const fn is_connected(&self) -> bool {
    self.connected
  }

  /// Returns `true` if `authenticate` has been acknowledged on the active connection.
  #[inline]
  pub const fn is_authenticated(&self) -> bool {
    self.authenticated.is_some()
  }

  /// Returns the currently authenticated `(subaccount, expiration)` pair, if any.
  #[inline]
  pub const fn authenticated_session(&self) -> Option<(Subaccount, TimestampMs)> {
    self.authenticated
  }

  /// Returns all desired stream subscriptions registered on this session.
  #[inline]
  pub fn desired_subscriptions(&self) -> &[WsStreamSpec] {
    self.subscriptions.desired()
  }

  /// Returns all server-confirmed subscriptions on the active connection.
  #[inline]
  pub fn confirmed_subscriptions(&self) -> &[WsStreamSpec] {
    self.subscriptions.confirmed()
  }

  /// Pops the next outbound transport action, if any.
  #[inline]
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    self.outbound.pop_front()
  }

  /// Pops the next decoded inbound protocol event, if any.
  #[inline]
  pub fn poll_event(&mut self) -> Option<WsSessionEvent> {
    self.events.pop_front()
  }

  fn alloc_id(&mut self) -> u64 {
    let id = self.next_id;
    self.next_id = self.next_id.saturating_add(1);
    id
  }

  fn enqueue_command<C: JsonCodec>(
    &mut self,
    cmd: &WsSubscriptionCommand,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    let bytes = codec.encode_vec(cmd).map_err(EncodeError::from)?;
    let text = std::string::String::from_utf8(bytes)
      .map_err(|_| DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 WS command")))?;
    self
      .outbound
      .push_back(WsOutbound::SendText(utf8_from_string(text)));
    Ok(())
  }

  /// Notifies the session that the WebSocket transport connected at `now_ms`.
  ///
  /// Fails with [`WsProtocolError::DeflateRequired`] if `config.require_permessage_deflate()` is
  /// `true` and `deflate_negotiated` is `false`. Replays desired public streams immediately and
  /// emits [`WsSessionEvent::ReauthenticationRequired`] if any desired private streams await
  /// authentication.
  pub fn on_connected<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    deflate_negotiated: bool,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.on_disconnected();
    if self.config.require_permessage_deflate() && !deflate_negotiated {
      return Err(WsProtocolError::DeflateRequired);
    }
    self.connected = true;
    self.authenticated = None;
    self.heartbeat.reset(now_ms);
    self.subscriptions.on_disconnected();
    self.book_depth_max_ts.clear();
    self.pending.clear();
    self.events.push_back(WsSessionEvent::Connected);

    let desired: Vec<WsStreamSpec> = self.subscriptions.desired().to_vec();
    let mut needs_auth = false;
    for spec in desired {
      if spec.requires_auth() {
        needs_auth = true;
        continue;
      }
      let id = self.alloc_id();
      let cmd = WsSubscriptionCommand::Subscribe(WsSubscribeRequest::new(spec, id));
      if let Err(error) = self.enqueue_command(&cmd, codec) {
        self.on_disconnected();
        return Err(error);
      }
      self.pending.insert(id, PendingCommand::Subscribe(spec));
    }
    if needs_auth {
      self
        .events
        .push_back(WsSessionEvent::ReauthenticationRequired);
    }
    Ok(())
  }

  /// Notifies the session that the underlying transport disconnected.
  pub fn on_disconnected(&mut self) {
    self.outbound.clear();
    self.pending.clear();
    if !self.connected {
      return;
    }
    self.connected = false;
    self.authenticated = None;
    self.subscriptions.on_disconnected();
    self.book_depth_max_ts.clear();
    self.events.push_back(WsSessionEvent::Disconnected);
  }

  /// Authenticates private streams on the active connection using an EIP-712 signed
  /// [`StreamAuthenticationTx`].
  ///
  /// Upon server ACK, any desired private subscriptions are automatically replayed.
  pub fn authenticate<C: JsonCodec>(
    &mut self,
    tx: StreamAuthenticationTx,
    signature: SignatureHex,
    codec: &C,
  ) -> Result<u64, WsProtocolError> {
    if !self.connected {
      return Err(WsProtocolError::NotConnected);
    }
    if !signature.is_valid() {
      return Err(WsProtocolError::Encode(EncodeError::InvalidSignatureHex(
        InvalidSignatureHexError::new(),
      )));
    }
    let id = self.alloc_id();
    let cmd = WsSubscriptionCommand::Authenticate(WsAuthRequest::new(tx, signature, id));
    self.enqueue_command(&cmd, codec)?;
    self.pending.insert(
      id,
      PendingCommand::Authenticate {
        subaccount: tx.sender(),
        expiration: tx.expiration(),
      },
    );
    Ok(id)
  }

  /// Registers `spec` as desired and sends a `subscribe` frame if connected (returning `Some(id)`
  /// when sent immediately, or `None` if already desired or queued for connect).
  ///
  /// When connected and unauthenticated, subscribing to `order_update` returns
  /// [`WsProtocolError::AuthRequired`].
  pub fn subscribe<C: JsonCodec>(
    &mut self,
    spec: WsStreamSpec,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    if self.connected && spec.requires_auth() && !self.is_authenticated() {
      return Err(WsProtocolError::AuthRequired(spec));
    }
    let inserted = self.subscriptions.add_desired(spec);
    if !inserted || !self.connected {
      return Ok(None);
    }
    let id = self.alloc_id();
    let cmd = WsSubscriptionCommand::Subscribe(WsSubscribeRequest::new(spec, id));
    self.enqueue_command(&cmd, codec)?;
    self.pending.insert(id, PendingCommand::Subscribe(spec));
    Ok(Some(id))
  }

  /// Removes `spec` from desired subscriptions and sends an `unsubscribe` frame if connected.
  pub fn unsubscribe<C: JsonCodec>(
    &mut self,
    spec: WsStreamSpec,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    if self.subscriptions.remove_desired(&spec).is_none() {
      return Ok(None);
    }
    if let WsStreamSpec::BookDepth(stream) = spec {
      self.book_depth_max_ts.remove(&stream.product_id());
    }
    if !self.connected {
      return Ok(None);
    }
    let id = self.alloc_id();
    let cmd = WsSubscriptionCommand::Unsubscribe(WsUnsubscribeRequest::new(spec, id));
    self.enqueue_command(&cmd, codec)?;
    self.pending.insert(id, PendingCommand::Unsubscribe(spec));
    Ok(Some(id))
  }

  /// Sends a `method: "list"` query on the active connection, returning its correlation `id`.
  pub fn list_subscriptions<C: JsonCodec>(&mut self, codec: &C) -> Result<u64, WsProtocolError> {
    if !self.connected {
      return Err(WsProtocolError::NotConnected);
    }
    let id = self.alloc_id();
    let cmd = WsSubscriptionCommand::List(WsListSubscriptionsRequest::new(id));
    self.enqueue_command(&cmd, codec)?;
    self.pending.insert(id, PendingCommand::List);
    Ok(id)
  }

  /// Processes an inbound UTF-8 JSON text frame received at `now_ms`.
  pub fn on_text_frame<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    text: &str,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.heartbeat.on_activity(now_ms);
    let trimmed = trim_ascii_whitespace(text.as_bytes());
    if trimmed.is_empty() {
      return Ok(());
    }
    let msg: WsMessage = codec.decode_slice(trimmed).map_err(DecodeError::from)?;
    match msg {
      WsMessage::Ack(ack) => {
        let pending = ack.id().and_then(|id| self.pending.remove(&id));
        if let Some(err_msg) = ack.error() {
          return Err(WsProtocolError::ServerError(WsServerError::new(
            ack.id(),
            Utf8Bytes::copy_from_str(err_msg),
          )));
        }
        match pending {
          Some(PendingCommand::Subscribe(spec)) => {
            self.subscriptions.mark_confirmed(spec);
          }
          Some(PendingCommand::Unsubscribe(spec)) => {
            self.subscriptions.mark_unconfirmed(&spec);
          }
          Some(PendingCommand::Authenticate {
            subaccount,
            expiration,
          }) => {
            self.authenticated = Some((subaccount, expiration));
            self.events.push_back(WsSessionEvent::Authenticated {
              subaccount,
              expiration,
            });
            let private_desired: Vec<WsStreamSpec> = self
              .subscriptions
              .desired()
              .iter()
              .copied()
              .filter(|s| {
                s.requires_auth()
                  && !self.subscriptions.is_confirmed(s)
                  && !self
                    .pending
                    .values()
                    .any(|pending| matches!(pending, PendingCommand::Subscribe(spec) if spec == s))
              })
              .collect();
            for spec in private_desired {
              let id = self.alloc_id();
              let cmd = WsSubscriptionCommand::Subscribe(WsSubscribeRequest::new(spec, id));
              self.enqueue_command(&cmd, codec)?;
              self.pending.insert(id, PendingCommand::Subscribe(spec));
            }
          }
          Some(PendingCommand::List) | None => {}
        }
        self.events.push_back(WsSessionEvent::Ack(ack));
      }
      WsMessage::Event(ev) => {
        if let WsEvent::BookDepth(depth) = ev.as_ref() {
          let pid = depth.product_id();
          if let Some(&prev_max) = self.book_depth_max_ts.get(&pid)
            && depth.last_max_timestamp() != prev_max
          {
            self.events.push_back(WsSessionEvent::BookDepthGap {
              product_id: pid,
              expected_prev: prev_max,
              received_prev: depth.last_max_timestamp(),
            });
          }
          self.book_depth_max_ts.insert(pid, depth.max_timestamp());
        }
        self.events.push_back(WsSessionEvent::Push(ev));
      }
      _ => {}
    }
    Ok(())
  }

  /// Processes an inbound WebSocket Ping frame at `now_ms`, queuing a matching Pong reply.
  pub fn on_ping(&mut self, now_ms: u64, payload: &[u8]) {
    self.heartbeat.on_activity(now_ms);
    self
      .outbound
      .push_back(WsOutbound::SendPong(payload.to_vec()));
  }

  /// Processes an inbound WebSocket Pong frame at `now_ms`.
  #[inline]
  pub fn on_pong(&mut self, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
  }

  /// Advances heartbeat timers at `now_ms`, queuing `SendPing` or `Reconnect` as needed.
  pub fn on_tick(&mut self, now_ms: u64) {
    if !self.connected {
      return;
    }
    match self.heartbeat.tick(now_ms) {
      HeartbeatAction::None => {}
      HeartbeatAction::SendPing => self.outbound.push_back(WsOutbound::SendPing),
      HeartbeatAction::Reconnect => self.outbound.push_back(WsOutbound::Reconnect),
    }
  }
}

/// Protocol version selector for [`WsGatewaySession`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum GatewayWsVersion {
  /// Sequential `/gateway/v1/ws` (one in-flight request at a time, no `id` envelope).
  #[view(str = "v1")]
  V1,
  /// Concurrent multiplexed `/gateway/ws/v2` (correlated by client-supplied `id`).
  #[default]
  #[view(str = "v2")]
  V2,
}

/// Configuration for [`WsGatewaySession`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsGatewayConfig {
  /// Gateway Execution WS version (`V1` sequential or `V2` concurrent).
  #[view(new(init(value = GatewayWsVersion::V2)))]
  version: GatewayWsVersion,
  /// Heartbeat ping/pong idle timeouts.
  #[view(new(init(value = HeartbeatConfig::new())))]
  heartbeat: HeartbeatConfig,
}

impl Default for WsGatewayConfig {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Deterministic, clock-free Sans-I/O session state machine for Nado Gateway Execution WebSocket
/// (`/gateway/v1/ws` sequential and `/gateway/ws/v2` concurrent dispatch).
#[derive(Debug, Clone)]
pub struct WsGatewaySession {
  config: WsGatewayConfig,
  connected: bool,
  heartbeat: HeartbeatTracker,
  v1_in_flight: bool,
  v2_in_flight: BTreeSet<u64>,
  v2_uncorrelated_in_flight: usize,
  outbound: VecDeque<WsOutbound>,
}

impl WsGatewaySession {
  /// Creates a new disconnected [`WsGatewaySession`] with `config`.
  #[inline]
  pub const fn new(config: WsGatewayConfig) -> Self {
    Self {
      config,
      connected: false,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      v1_in_flight: false,
      v2_in_flight: BTreeSet::new(),
      v2_uncorrelated_in_flight: 0,
      outbound: VecDeque::new(),
    }
  }

  /// Returns the active [`WsGatewayConfig`].
  #[inline]
  pub const fn config(&self) -> WsGatewayConfig {
    self.config
  }

  /// Returns `true` when the transport is connected.
  #[inline]
  pub const fn is_connected(&self) -> bool {
    self.connected
  }

  /// Returns the number of currently in-flight Gateway requests awaiting responses.
  #[inline]
  pub fn in_flight_count(&self) -> usize {
    match self.config.version() {
      GatewayWsVersion::V1 => usize::from(self.v1_in_flight),
      GatewayWsVersion::V2 => self
        .v2_in_flight
        .len()
        .saturating_add(self.v2_uncorrelated_in_flight),
    }
  }

  /// Pops the next outbound transport action, if any.
  #[inline]
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    self.outbound.pop_front()
  }

  /// Marks the transport connected at `now_ms`, clearing stale in-flight request tracking.
  pub fn on_connected(&mut self, now_ms: u64) {
    self.connected = true;
    self.heartbeat.reset(now_ms);
    self.v1_in_flight = false;
    self.v2_in_flight.clear();
    self.v2_uncorrelated_in_flight = 0;
  }

  /// Marks the transport disconnected and clears in-flight tracking.
  pub fn on_disconnected(&mut self) {
    self.connected = false;
    self.v1_in_flight = false;
    self.v2_in_flight.clear();
    self.v2_uncorrelated_in_flight = 0;
  }

  fn enqueue_request<C: JsonCodec>(
    &mut self,
    request: WsGatewayRequest,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    if !self.connected {
      return Err(WsProtocolError::NotConnected);
    }
    match self.config.version() {
      GatewayWsVersion::V1 => {
        if self.v1_in_flight {
          return Err(WsProtocolError::SequentialRequestInFlight);
        }
        let bytes = codec.encode_vec(&request).map_err(EncodeError::from)?;
        let text = std::string::String::from_utf8(bytes).map_err(|_| {
          DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 Gateway WS v1 frame"))
        })?;
        self.v1_in_flight = true;
        self
          .outbound
          .push_back(WsOutbound::SendText(utf8_from_string(text)));
        Ok(None)
      }
      GatewayWsVersion::V2 => {
        let corr_id = request.correlation_id();
        let bytes = codec.encode_vec(&request).map_err(EncodeError::from)?;
        let text = std::string::String::from_utf8(bytes).map_err(|_| {
          DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 Gateway WS v2 frame"))
        })?;
        if let Some(id) = corr_id {
          self.v2_in_flight.insert(id);
        } else {
          self.v2_uncorrelated_in_flight = self.v2_uncorrelated_in_flight.saturating_add(1);
        }
        self
          .outbound
          .push_back(WsOutbound::SendText(utf8_from_string(text)));
        Ok(corr_id)
      }
    }
  }

  /// Encodes and queues a [`GatewayQuery`] over Gateway Execution WS (`Ok(None)` on both v1 and
  /// v2, as Nado Gateway queries do not carry a request `id`).
  pub fn send_query<C: JsonCodec>(
    &mut self,
    query: GatewayQuery,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    self.enqueue_request(WsGatewayRequest::Query(query), codec)
  }

  /// Encodes and queues a signed [`GatewayExecute`] over Gateway Execution WS (`Ok(None)` on v1,
  /// or `Ok(Some(id))` on v2 when the execute carries an embedded `id`).
  pub fn send_execute<C: JsonCodec>(
    &mut self,
    execute: GatewayExecute,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    self.enqueue_request(WsGatewayRequest::Execute(Box::new(execute)), codec)
  }

  /// Decodes an inbound typed `GatewayResponse<T>` frame received at `now_ms` and retires its
  /// in-flight tracker entry.
  pub fn decode_response<T, C>(
    &mut self,
    now_ms: u64,
    text: &str,
    codec: &C,
  ) -> Result<GatewayResponse<T>, WsProtocolError>
  where
    T: serde::de::DeserializeOwned,
    C: JsonCodec,
  {
    self.heartbeat.on_activity(now_ms);
    let trimmed = trim_ascii_whitespace(text.as_bytes());
    let resp: GatewayResponse<T> = codec.decode_slice(trimmed).map_err(DecodeError::from)?;
    match self.config.version() {
      GatewayWsVersion::V1 => {
        self.v1_in_flight = false;
      }
      GatewayWsVersion::V2 => {
        if let Some(id) = resp.id() {
          if !self.v2_in_flight.remove(&id) {
            self.v2_uncorrelated_in_flight = self.v2_uncorrelated_in_flight.saturating_sub(1);
          }
        } else {
          self.v2_uncorrelated_in_flight = self.v2_uncorrelated_in_flight.saturating_sub(1);
        }
      }
    }
    Ok(resp)
  }

  /// Processes an inbound Ping frame at `now_ms`, queuing a matching Pong.
  pub fn on_ping(&mut self, now_ms: u64, payload: &[u8]) {
    self.heartbeat.on_activity(now_ms);
    self
      .outbound
      .push_back(WsOutbound::SendPong(payload.to_vec()));
  }

  /// Processes an inbound Pong frame at `now_ms`.
  #[inline]
  pub fn on_pong(&mut self, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
  }

  /// Advances heartbeat timers at `now_ms`, queuing `SendPing` or `Reconnect` as needed.
  pub fn on_tick(&mut self, now_ms: u64) {
    if !self.connected {
      return;
    }
    match self.heartbeat.tick(now_ms) {
      HeartbeatAction::None => {}
      HeartbeatAction::SendPing => self.outbound.push_back(WsOutbound::SendPing),
      HeartbeatAction::Reconnect => self.outbound.push_back(WsOutbound::Reconnect),
    }
  }
}
