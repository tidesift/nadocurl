//! Transport-blind Nado WebSocket session state machines for Subscriptions WS
//! (`/gateway/v1/subscribe`, with mandatory RFC 7692 `permessage-deflate` enforcement) and
//! Gateway Execution WS v1/v2 (`/gateway/v1/ws` & `/gateway/ws/v2`).

use std::{
  boxed::Box,
  collections::{BTreeMap, BTreeSet, VecDeque},
  vec::Vec,
};

use nadocurl_types::{
  EnvelopeError, GatewayResponse, InvalidSignatureHexError, ProductId, SignatureHex, Subaccount,
  TimestampMs, TimestampNs, Utf8Bytes,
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
      HeartbeatAction::Reconnect => {
        self.on_disconnected();
        self.outbound.push_back(WsOutbound::Reconnect);
      }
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

/// The caller's identifiers and request type for one Gateway request.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WsGatewayRequestInfo {
  caller_ids: Vec<Option<u64>>,
  correlation_id: Option<u64>,
  request_type: Option<&'static str>,
  batch: bool,
}

impl WsGatewayRequestInfo {
  /// Returns caller IDs in order. A query has none; a batch has one per submitted order.
  pub fn caller_ids(&self) -> &[Option<u64>] {
    &self.caller_ids
  }

  /// Returns the ID guaranteed to be echoed by this v2 operation, when supplied.
  pub const fn correlation_id(&self) -> Option<u64> {
    self.correlation_id
  }

  /// Returns the expected response `request_type`, when known.
  pub const fn request_type(&self) -> Option<&'static str> {
    self.request_type
  }

  /// Returns whether this request contains a placement batch.
  pub const fn is_batch(&self) -> bool {
    self.batch
  }
}

/// The outcome of a Gateway request whose connection ended without a matching answer.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
#[non_exhaustive]
pub enum WsGatewayDisposition {
  /// The request was queued and was never handed to the transport.
  NotSent,
  /// The request was handed to the transport and its effect is unknown.
  Unknown,
}

/// An unresolved request and its disposition after a Gateway connection ends.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WsGatewayOutcome {
  request: WsGatewayRequestInfo,
  disposition: WsGatewayDisposition,
}

impl WsGatewayOutcome {
  /// Returns the request's caller IDs and correlation information.
  pub const fn request(&self) -> &WsGatewayRequestInfo {
    &self.request
  }

  /// Returns whether the request was not sent or its effect is unknown.
  pub const fn disposition(&self) -> WsGatewayDisposition {
    self.disposition
  }

  /// Returns the disposition and caller ID for each execute position in request order.
  pub fn positions(&self) -> impl Iterator<Item = (usize, Option<u64>, WsGatewayDisposition)> + '_ {
    self
      .request
      .caller_ids
      .iter()
      .copied()
      .enumerate()
      .map(|(index, id)| (index, id, self.disposition))
  }
}

/// A raw Gateway frame, with its matched request when its envelope was identifiable.
///
/// Unmatched frames, including invalid UTF-8 and malformed JSON, retain their original bytes and
/// do not retire any request. Decode the matched answer using the type for that request.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WsGatewayReply {
  id: Option<u64>,
  request: Option<WsGatewayRequestInfo>,
  raw: Vec<u8>,
}

/// Why a raw Gateway frame could not be projected as a typed answer.
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsGatewayProjectionError {
  /// The response did not match an already handed-off request.
  #[error("response did not match a handed-off request")]
  Unmatched,
  /// Batch responses must be decoded positionally with [`WsGatewayReply::decode_batch`].
  #[error("batch response requires decode_batch")]
  UseDecodeBatch,
  /// The matched response did not decode into the requested type.
  #[error("{0}")]
  Decode(#[from] DecodeError),
}

impl WsGatewayReply {
  /// Returns the ID found in the response envelope, if it could be decoded.
  pub const fn id(&self) -> Option<u64> {
    self.id
  }

  /// Returns the matching request, or `None` for an unmatched or malformed frame.
  pub const fn request(&self) -> Option<&WsGatewayRequestInfo> {
    self.request.as_ref()
  }

  /// Returns the exact received frame bytes.
  pub fn raw(&self) -> &[u8] {
    &self.raw
  }

  /// Decodes this frame as the selected response type without discarding its bytes.
  pub fn decode<T: serde::de::DeserializeOwned, C: JsonCodec>(
    &self,
    codec: &C,
  ) -> Result<GatewayResponse<T>, WsGatewayProjectionError> {
    let request = self
      .request
      .as_ref()
      .ok_or(WsGatewayProjectionError::Unmatched)?;
    if request.is_batch() {
      return Err(WsGatewayProjectionError::UseDecodeBatch);
    }
    let response: GatewayResponse<T> = codec
      .decode_slice(&self.raw)
      .map_err(DecodeError::from)
      .map_err(WsGatewayProjectionError::from)?;
    if response.is_success()
      && matches!(
        request.request_type(),
        Some("execute_place_order" | "execute_cancel_and_place")
      )
      && response.data().is_none()
    {
      return Err(DecodeError::Envelope(EnvelopeError::MissingData).into());
    }
    Ok(response)
  }

  /// Consumes this frame and retains it in the error if the typed projection fails.
  pub fn into_response<T: serde::de::DeserializeOwned, C: JsonCodec>(
    self,
    codec: &C,
  ) -> Result<GatewayResponse<T>, Box<WsGatewayDecodeFailure>> {
    match self.decode(codec) {
      Ok(response) => Ok(response),
      Err(error) => Err(Box::new(WsGatewayDecodeFailure { reply: self, error })),
    }
  }

  /// Decodes a matched placement batch and marks missing tail positions unresolved.
  ///
  /// Returns `None` if the frame did not match a placement batch request.
  pub fn decode_batch<C: JsonCodec>(
    &self,
    codec: &C,
  ) -> Option<Result<nadocurl_types::gateway::execute::PlaceOrdersResponse, WsGatewayProjectionError>>
  {
    let request = self.request.as_ref().filter(|request| request.is_batch())?;
    Some((|| {
      let response: GatewayResponse<nadocurl_types::gateway::execute::PlaceOrdersResponse> = codec
        .decode_slice(&self.raw)
        .map_err(DecodeError::from)
        .map_err(WsGatewayProjectionError::from)?;
      let mut data = response
        .into_data()
        .map_err(DecodeError::from)
        .map_err(WsGatewayProjectionError::from)?;
      data.reconcile(request.caller_ids.len());
      Ok(data)
    })())
  }
}

/// A typed projection failure, retaining the matched request and original frame.
#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
#[error("{error}")]
pub struct WsGatewayDecodeFailure {
  reply: WsGatewayReply,
  #[source]
  error: WsGatewayProjectionError,
}

impl WsGatewayDecodeFailure {
  /// Returns the original frame and its matching request, if any.
  pub const fn reply(&self) -> &WsGatewayReply {
    &self.reply
  }

  /// Returns the typed decoding error.
  pub const fn error(&self) -> &WsGatewayProjectionError {
    &self.error
  }

  /// Returns `Unknown` for an unrepresentable matched answer, or `None` when the reply can still
  /// be decoded with [`WsGatewayReply::decode_batch`].
  pub fn disposition(&self) -> Option<WsGatewayDisposition> {
    if self.error.is_use_decode_batch() {
      return None;
    }
    self
      .reply
      .request
      .as_ref()
      .map(|_| WsGatewayDisposition::Unknown)
  }

  /// Consumes the failure, returning its original frame and decoding error.
  pub fn into_parts(self) -> (WsGatewayReply, WsGatewayProjectionError) {
    (self.reply, self.error)
  }
}

#[derive(Debug, Clone)]
struct PendingGatewayRequest {
  info: WsGatewayRequestInfo,
  handed_off: bool,
}

#[derive(serde::Deserialize)]
struct GatewayResponseHeader {
  status: nadocurl_types::ResponseStatus,
  #[serde(default)]
  id: Option<u64>,
  #[serde(default)]
  request_type: Option<Utf8Bytes>,
}

const GATEWAY_OUTCOME_CAPACITY: usize = 1024;

fn gateway_request_type(request: &WsGatewayRequest) -> Option<&'static str> {
  Some(match request {
    WsGatewayRequest::Query(query) => match query {
      GatewayQuery::Status => "query_status",
      GatewayQuery::Contracts => "query_contracts",
      GatewayQuery::Nonces(_) => "query_nonces",
      GatewayQuery::Symbols(_) => "query_symbols",
      GatewayQuery::AllProducts => "query_all_products",
      GatewayQuery::EdgeAllProducts => "query_edge_all_products",
      GatewayQuery::MarketLiquidity(_) => "query_market_liquidity",
      GatewayQuery::MarketPrice(_) => "query_market_price",
      GatewayQuery::MarketPrices(_) => "query_market_prices",
      GatewayQuery::Order(_) => "query_order",
      GatewayQuery::Orders(_) => "query_orders",
      GatewayQuery::SubaccountInfo(_) => "query_subaccount_info",
      GatewayQuery::IsolatedPositions(_) => "query_isolated_positions",
      GatewayQuery::MaxOrderSize(_) => "query_max_order_size",
      GatewayQuery::MaxWithdrawable(_) => "query_max_withdrawable",
      GatewayQuery::MaxNlpMintable(_) => "query_max_nlp_mintable",
      GatewayQuery::MaxNlpBurnable(_) => "query_max_nlp_burnable",
      GatewayQuery::NlpPoolInfo => "query_nlp_pool_info",
      GatewayQuery::NlpLockedBalances(_) => "query_nlp_locked_balances",
      GatewayQuery::FeeRates(_) => "query_fee_rates",
      GatewayQuery::DynamicFeeQuote(_) => "query_dynamic_fee_quote",
      GatewayQuery::HealthGroups => "query_health_groups",
      GatewayQuery::LinkedSigner(_) => "query_linked_signer",
      GatewayQuery::OrderSigners(_) => "query_order_signers",
      GatewayQuery::Insurance => "query_insurance",
      _ => return None,
    },
    WsGatewayRequest::Execute(execute) => match execute.as_ref() {
      GatewayExecute::PlaceOrder(_) => "execute_place_order",
      GatewayExecute::PlaceOrders(_) => "execute_place_orders",
      GatewayExecute::CancelOrders(_) => "execute_cancel_orders",
      GatewayExecute::CancelProductOrders(_) => "execute_cancel_product_orders",
      GatewayExecute::CancelAndPlace(_) => "execute_cancel_and_place",
      GatewayExecute::WithdrawCollateral(_) => "execute_withdraw_collateral",
      GatewayExecute::WithdrawCollateralV2(_) => "execute_withdraw_collateral_v2",
      GatewayExecute::TransferQuote(_) => "execute_transfer_quote",
      GatewayExecute::TransferQuoteV2(_) => "execute_transfer_quote_v2",
      GatewayExecute::LiquidateSubaccount(_) => "execute_liquidate_subaccount",
      GatewayExecute::MintNlp(_) => "execute_mint_nlp",
      GatewayExecute::BurnNlp(_) => "execute_burn_nlp",
      GatewayExecute::LinkSigner(_) => "execute_link_signer",
      GatewayExecute::AddOrderSigner(_) => "execute_add_order_signer",
      GatewayExecute::DeleteOrderSigner(_) => "execute_delete_order_signer",
      _ => return None,
    },
    _ => return None,
  })
}

fn gateway_caller_ids(request: &WsGatewayRequest) -> (Vec<Option<u64>>, bool) {
  match request {
    WsGatewayRequest::Query(_) => (Vec::new(), false),
    WsGatewayRequest::Execute(execute) => match execute.as_ref() {
      GatewayExecute::PlaceOrder(order) => (Vec::from([order.id()]), false),
      GatewayExecute::PlaceOrders(batch) => (
        batch.orders().iter().map(|order| order.id()).collect(),
        true,
      ),
      GatewayExecute::CancelOrders(cancel) => (Vec::from([cancel.id()]), false),
      GatewayExecute::CancelProductOrders(cancel) => (Vec::from([cancel.id()]), false),
      GatewayExecute::CancelAndPlace(replace) => (Vec::from([replace.place_order().id()]), false),
      _ => (Vec::from([None]), false),
    },
    _ => (Vec::new(), false),
  }
}

/// Deterministic, clock-free Sans-I/O session for Gateway Execution WebSocket v1 and v2.
///
/// Calling [`Self::poll_outbound`] hands the returned frame to the transport. A caller must drain
/// [`Self::poll_outcome`] after a connection loss. At most 1024 outstanding requests and undrained
/// outcomes are retained together.
#[derive(Debug)]
pub struct WsGatewaySession {
  config: WsGatewayConfig,
  connected: bool,
  heartbeat: HeartbeatTracker,
  pending: VecDeque<PendingGatewayRequest>,
  outcomes: VecDeque<WsGatewayOutcome>,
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
      pending: VecDeque::new(),
      outcomes: VecDeque::new(),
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

  /// Returns the number of queued or handed-off requests awaiting answers.
  #[inline]
  pub fn in_flight_count(&self) -> usize {
    self.pending.len()
  }

  /// Pops a frame for transport handoff, marking an associated request as handed off.
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    let action = self.outbound.pop_front()?;
    if matches!(action, WsOutbound::SendText(_))
      && let Some(request) = self.pending.iter_mut().find(|request| !request.handed_off)
    {
      request.handed_off = true;
    }
    Some(action)
  }

  /// Pops an unresolved request outcome retained after a connection loss.
  pub fn poll_outcome(&mut self) -> Option<WsGatewayOutcome> {
    self.outcomes.pop_front()
  }

  /// Returns whether a connection-loss outcome is waiting to be drained.
  pub fn has_outcomes(&self) -> bool {
    !self.outcomes.is_empty()
  }

  /// Marks the transport connected at `now_ms`, settling and clearing any old work first.
  pub fn on_connected(&mut self, now_ms: u64) {
    self.on_disconnected();
    self.connected = true;
    self.heartbeat.reset(now_ms);
  }

  /// Marks the transport disconnected and settles each request exactly once.
  pub fn on_disconnected(&mut self) {
    self.connected = false;
    self.outbound.clear();
    for request in self.pending.drain(..) {
      self.outcomes.push_back(WsGatewayOutcome {
        request: request.info,
        disposition: if request.handed_off {
          WsGatewayDisposition::Unknown
        } else {
          WsGatewayDisposition::NotSent
        },
      });
    }
  }

  fn enqueue_request<C: JsonCodec>(
    &mut self,
    request: WsGatewayRequest,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    if !self.connected {
      return Err(WsProtocolError::NotConnected);
    }
    if self.pending.len() + self.outcomes.len() >= GATEWAY_OUTCOME_CAPACITY {
      return Err(WsProtocolError::OutcomeCapacity);
    }
    if self.config.version() == GatewayWsVersion::V1 && !self.pending.is_empty() {
      return Err(WsProtocolError::SequentialRequestInFlight);
    }

    let (caller_ids, batch) = gateway_caller_ids(&request);
    let mut ids = BTreeSet::new();
    for id in caller_ids.iter().flatten().copied() {
      if !ids.insert(id)
        || self
          .pending
          .iter()
          .any(|pending| pending.info.caller_ids.contains(&Some(id)))
        || self
          .outcomes
          .iter()
          .any(|outcome| outcome.request.caller_ids.contains(&Some(id)))
      {
        return Err(WsProtocolError::DuplicateRequestId(id));
      }
    }
    let correlation_id = if self.config.version() == GatewayWsVersion::V2 {
      request.correlation_id()
    } else {
      None
    };
    let request_type = gateway_request_type(&request);
    if self.pending.iter().any(|pending| {
      (correlation_id.is_none() || pending.info.correlation_id.is_none())
        && ((correlation_id.is_none()
          && pending.info.correlation_id.is_none()
          && !caller_ids.is_empty()
          && !pending.info.caller_ids.is_empty())
          || request_type.is_none()
          || pending.info.request_type.is_none()
          || pending.info.request_type == request_type)
    }) {
      return Err(WsProtocolError::AmbiguousRequest);
    }

    let bytes = codec.encode_vec(&request).map_err(EncodeError::from)?;
    let text = std::string::String::from_utf8(bytes).map_err(|_| {
      DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 Gateway WebSocket frame"))
    })?;
    self.pending.push_back(PendingGatewayRequest {
      info: WsGatewayRequestInfo {
        caller_ids,
        correlation_id,
        request_type,
        batch,
      },
      handed_off: false,
    });
    self
      .outbound
      .push_back(WsOutbound::SendText(utf8_from_string(text)));
    Ok(correlation_id)
  }

  /// Encodes and queues a Gateway query. Queries have no echoed caller ID.
  pub fn send_query<C: JsonCodec>(
    &mut self,
    query: GatewayQuery,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    if !self.connected {
      return Err(WsProtocolError::NotConnected);
    }
    crate::http::gateway::validate_gateway_query(&query)?;
    self.enqueue_request(WsGatewayRequest::Query(query), codec)
  }

  /// Validates, encodes and queues a Gateway execute.
  ///
  /// On v2 the return value is its guaranteed echoed ID, when present. Caller IDs are also
  /// retained for v1 and for each batch position in request outcomes and matched replies.
  pub fn send_execute<C: JsonCodec>(
    &mut self,
    execute: GatewayExecute,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    if !self.connected {
      return Err(WsProtocolError::NotConnected);
    }
    crate::http::execute::validate_gateway_execute(&execute)?;
    self.enqueue_request(WsGatewayRequest::Execute(Box::new(execute)), codec)
  }

  /// Matches a raw frame to a handed-off request before decoding any operation-specific body.
  ///
  /// Unknown IDs, malformed envelopes and ambiguous untagged frames never retire a request.
  pub fn receive_response<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    raw: &[u8],
    codec: &C,
  ) -> WsGatewayReply {
    self.heartbeat.on_activity(now_ms);
    let header: Option<GatewayResponseHeader> = codec.decode_slice(trim_ascii_whitespace(raw)).ok();
    let id = header.as_ref().and_then(|header| header.id);
    let index = header.as_ref().and_then(|header| {
      if let Some(id) = header.id {
        self.pending.iter().position(|pending| {
          pending.handed_off
            && header
              .request_type
              .as_ref()
              .is_none_or(|kind| pending.info.request_type == Some(kind.as_str()))
            && if self.config.version() == GatewayWsVersion::V1 {
              pending.info.caller_ids.contains(&Some(id))
            } else {
              pending.info.correlation_id == Some(id)
            }
        })
      } else {
        if header.request_type.is_none()
          && self
            .pending
            .iter()
            .filter(|pending| pending.handed_off)
            .count()
            != 1
        {
          return None;
        }
        let mut matches = self.pending.iter().enumerate().filter(|(_, pending)| {
          pending.handed_off
            && (self.config.version() == GatewayWsVersion::V1
              || pending.info.correlation_id.is_none()
              || (header.status.is_failure() && header.request_type.is_some()))
            && match header.request_type.as_ref() {
              Some(kind) => pending.info.request_type == Some(kind.as_str()),
              None => true,
            }
        });
        let first = matches.next().map(|(index, _)| index);
        if matches.next().is_none() {
          first
        } else {
          None
        }
      }
    });
    let request = index
      .and_then(|index| self.pending.remove(index))
      .map(|pending| pending.info);
    WsGatewayReply {
      id,
      request,
      raw: raw.to_vec(),
    }
  }

  /// Decodes an inbound typed response, retaining the raw frame on projection failure.
  ///
  /// For concurrent requests prefer [`Self::receive_response`] and choose the projection after
  /// inspecting the matched request.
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
    let reply = self.receive_response(now_ms, text.as_bytes(), codec);
    reply
      .into_response(codec)
      .map_err(WsProtocolError::GatewayResponse)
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
      HeartbeatAction::Reconnect => {
        self.on_disconnected();
        self.outbound.push_back(WsOutbound::Reconnect);
      }
    }
  }
}
