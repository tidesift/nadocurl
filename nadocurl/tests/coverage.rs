#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{collections::VecDeque, sync::Mutex};

#[cfg(any(feature = "ureq", feature = "reqwest"))]
use nadocurl::transport::HttpClientOptions;
use nadocurl::{
  AsyncGatewayWsClient, AsyncHttpClient, AsyncWsClient, FailedResponse, HttpClientError,
  SyncGatewayWsClient, SyncHttpClient, SyncWsClient, WsClientError, WsClientOptions,
  http::{build_raw_request, parse_response_headers},
  proto::{
    AuthRequirement, DefaultJsonCodec, EncodedBody, EncodedRequest, EndpointOptions,
    EndpointService, EndpointTier, Endpoints, Environment, GatewayWsVersion, HttpMethod,
    RateLimitBucket, WsGatewayConfig, WsProtocolError, WsSessionEvent, WsSubscriptionConfig,
    http::{
      archive::GetArchiveQuotePrice,
      gateway::{EdgeQuery, GetContracts, GetStatus},
    },
    network::{PERMESSAGE_DEFLATE_EXTENSION, SEC_WEBSOCKET_EXTENSIONS_HEADER},
  },
  transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsConnectOptions, WsFrame,
    http_types::{
      HeaderMap, HeaderValue, StatusCode, Version,
      header::{CONTENT_TYPE, HeaderName},
    },
  },
  types::{
    ChainId, EvmAddress, I128X18, OrderAppendix, OrderNonce, ProductId, SequencerStatus,
    SignatureHex, Subaccount, TimestampMs, TimestampSec, Utf8Bytes,
    gateway::{
      execute::{GatewayExecute, Order, PlaceOrderExecute, PlaceOrderResponse},
      query::GatewayQuery,
    },
    ws::{StreamAuthenticationTx, WsProductStream, WsStreamSpec, WsSubaccountStream},
  },
  ws::build_connect_options,
};

const VALID_SIG: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

fn block_on<F: Future>(fut: F) -> F::Output {
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = Box::pin(fut);
  loop {
    match Pin::as_mut(&mut fut).poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => std::thread::yield_now(),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MockErr(&'static str);

impl fmt::Display for MockErr {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0)
  }
}

impl std::error::Error for MockErr {}

#[derive(Debug)]
struct MockHttp {
  requests: Mutex<Vec<RawHttpRequest>>,
  responses: Mutex<VecDeque<Result<RawHttpResponse, MockErr>>>,
}

impl MockHttp {
  fn new(responses: Vec<Result<RawHttpResponse, MockErr>>) -> Self {
    Self {
      requests: Mutex::new(Vec::new()),
      responses: Mutex::new(responses.into()),
    }
  }
}

impl SyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send(&self, request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
    self.requests.lock().unwrap().push(request);
    self
      .responses
      .lock()
      .unwrap()
      .pop_front()
      .unwrap_or(Err(MockErr("no mock response")))
  }
}

impl AsyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    let res = SyncHttpTransport::send(self, request);
    Box::pin(async move { res })
  }
}

fn raw_response(status: u16, body: &[u8]) -> RawHttpResponse {
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    Version::HTTP_11,
    HeaderMap::new(),
    body.to_vec(),
  )
}

#[derive(Debug)]
struct MockWs {
  sent: Vec<WsFrame>,
  inbound: VecDeque<Result<Option<WsFrame>, MockErr>>,
  fail_send: bool,
  fail_close: bool,
  closed: bool,
}

impl MockWs {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      sent: Vec::new(),
      inbound: inbound.into(),
      fail_send: false,
      fail_close: false,
      closed: false,
    }
  }
}

impl SyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    if self.fail_send {
      return Err(MockErr("send failed"));
    }
    self.sent.push(frame);
    Ok(())
  }

  fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    self.inbound.pop_front().unwrap_or(Ok(Some(WsFrame::Close)))
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    if self.fail_close {
      return Err(MockErr("close failed"));
    }
    self.closed = true;
    Ok(())
  }
}

impl AsyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::send_frame(self, frame);
    Box::pin(async move { res })
  }

  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
    let res = self.inbound.pop_front().unwrap_or(Ok(None));
    Box::pin(async move { res })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::close(self);
    Box::pin(async move { res })
  }
}

#[derive(Debug)]
struct MockWsConnector {
  fail_connect: bool,
  seen_url: Mutex<Option<String>>,
  seen_extensions: Mutex<Option<String>>,
  inbound: Mutex<Vec<Result<Option<WsFrame>, MockErr>>>,
}

impl MockWsConnector {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      fail_connect: false,
      seen_url: Mutex::new(None),
      seen_extensions: Mutex::new(None),
      inbound: Mutex::new(inbound),
    }
  }

  fn failing() -> Self {
    Self {
      fail_connect: true,
      seen_url: Mutex::new(None),
      seen_extensions: Mutex::new(None),
      inbound: Mutex::new(Vec::new()),
    }
  }
}

impl SyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect(
    &self,
    options: &ResolvedWsConnectOptions,
  ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
    if self.fail_connect {
      return Err(MockErr("connect failed"));
    }
    *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
    *self.seen_extensions.lock().unwrap() = options
      .default_headers()
      .get(SEC_WEBSOCKET_EXTENSIONS_HEADER)
      .and_then(|v| v.to_str().ok())
      .map(str::to_owned);
    let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
    Ok(MockWs::new(frames))
  }
}

impl AsyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect<'a>(
    &'a self,
    options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>> {
    let res = SyncWsConnector::connect(self, options);
    Box::pin(async move { res })
  }
}

fn sample_execute() -> GatewayExecute {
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
  GatewayExecute::PlaceOrder(Box::new(PlaceOrderExecute::new(
    ProductId::new(2),
    order,
    SignatureHex::from_static(VALID_SIG),
  )))
}

#[test]
fn http_clients_sync_async_accessors_codecs_headers_and_errors() {
  let ep = Endpoints::for_environment_and_tier(Environment::Mainnet, EndpointTier::Unified);
  let encoded = EncodedRequest::new(
    EndpointService::GatewayV1,
    HttpMethod::Post,
    Utf8Bytes::from_static("/query"),
    EncodedBody::Json(br#"{"type":"status"}"#.to_vec()),
    AuthRequirement::Public,
    RateLimitBucket::StandardIp,
    1,
    true,
  );
  let raw = build_raw_request(&ep, encoded).unwrap();
  assert_eq!(raw.url(), "https://api.prod.nado.xyz/gateway/v1/query");
  assert!(raw.headers().contains_key(CONTENT_TYPE));

  let mut hdrs = HeaderMap::new();
  hdrs.insert(
    HeaderName::from_static("retry-after"),
    HeaderValue::from_static("3"),
  );
  let parsed_hdrs = parse_response_headers(&hdrs);
  assert_eq!(parsed_hdrs.retry_after(), Some(Duration::from_secs(3)));

  let contracts_json = br#"{"status":"success","request_type":"query_contracts","data":{"chain_id":"57073","endpoint_addr":"0x05ec92d78ed421f3d3ada77ffde167106565974e"}}"#;
  let bad_opts = EndpointOptions::official(Environment::Mainnet).with_gateway_v1_url("ftp://bad");
  assert!(SyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());
  assert!(AsyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());

  // SyncHttpClient full surface.
  let mut sync_client = SyncHttpClient::from_endpoint_options(
    &EndpointOptions::official_with_tier(Environment::Testnet, EndpointTier::Legacy),
    MockHttp::new(vec![
      Ok(raw_response(200, contracts_json)),
      Ok(raw_response(200, b"not-json")),
      Ok(raw_response(
        200,
        br#"{"status":"success","data":"active"}"#,
      )),
    ]),
  )
  .unwrap();
  assert_eq!(sync_client.endpoints().environment(), Environment::Testnet);
  assert_eq!(sync_client.endpoints().tier(), EndpointTier::Legacy);
  let _ = sync_client.transport_mut();

  let contracts_resp = sync_client
    .execute_with_codec(&GetContracts, &DefaultJsonCodec::default())
    .unwrap();
  assert_eq!(contracts_resp.status(), StatusCode::OK);
  assert_eq!(contracts_resp.into_body().chain_id(), ChainId::INK_MAINNET);
  let dec_err = sync_client.execute(&GetContracts).unwrap_err();
  assert!(dec_err.is_decode());
  assert!(!dec_err.to_string().is_empty());
  match dec_err {
    HttpClientError::Decode(failed) => {
      let _: &FailedResponse<_> = &failed;
      assert_eq!(failed.response().status(), StatusCode::OK);
      assert_eq!(failed.response().body(), b"not-json");
    }
    other => panic!("expected Decode error, got {other:?}"),
  }
  assert_eq!(
    sync_client
      .execute(&EdgeQuery::new(GetStatus))
      .unwrap()
      .into_body(),
    SequencerStatus::Active
  );
  let inner_sync = sync_client.into_transport();
  assert_eq!(inner_sync.requests.lock().unwrap().len(), 3);

  // AsyncHttpClient full surface.
  let mut async_client = AsyncHttpClient::new(
    Endpoints::mainnet(),
    MockHttp::new(vec![
      Ok(raw_response(200, br#"{"price_x18":"1000000000000000000"}"#)),
      Err(MockErr("timeout")),
      Ok(raw_response(500, b"boom")),
    ]),
  );
  assert_eq!(async_client.endpoints().environment(), Environment::Mainnet);
  let _ = async_client.transport_mut();

  let quote_resp =
    block_on(async_client.execute_with_codec(&GetArchiveQuotePrice, &DefaultJsonCodec::default()))
      .unwrap();
  assert_eq!(quote_resp.status(), StatusCode::OK);
  assert_eq!(quote_resp.into_body().price_x18(), I128X18::ONE);
  let trans_err: HttpClientError<MockErr> = block_on(async_client.execute(&GetStatus)).unwrap_err();
  assert!(trans_err.is_transport());
  assert!(!trans_err.to_string().is_empty());
  let async_dec_err = block_on(async_client.execute(&GetStatus)).unwrap_err();
  assert!(async_dec_err.is_decode());
  match async_dec_err {
    HttpClientError::Decode(failed) => {
      assert_eq!(
        failed.response().status(),
        StatusCode::INTERNAL_SERVER_ERROR
      );
      assert_eq!(failed.response().body(), b"boom");
    }
    other => panic!("expected Decode error, got {other:?}"),
  }
  let inner_async = async_client.into_transport();
  assert_eq!(inner_async.requests.lock().unwrap().len(), 3);

  #[cfg(feature = "ureq")]
  {
    let u = nadocurl::UreqHttpClient::testnet();
    assert_eq!(u.endpoints().environment(), Environment::Testnet);
    let u_err =
      nadocurl::UreqHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(u_err.is_endpoint_config());
  }
  #[cfg(feature = "reqwest")]
  {
    let r = nadocurl::ReqwestHttpClient::mainnet();
    assert_eq!(r.endpoints().environment(), Environment::Mainnet);
    let r_err =
      nadocurl::ReqwestHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(r_err.is_endpoint_config());
  }
}

#[test]
fn ws_options_deflate_subscriptions_sync_and_async_complete_coverage() {
  let no_ping_hb = WsSubscriptionConfig::new()
    .heartbeat()
    .with_ping_interval_ms(0);
  let no_ping_sub = WsSubscriptionConfig::new().with_heartbeat(no_ping_hb);
  let opts = WsClientOptions::default()
    .with_endpoints(EndpointOptions::official_with_tier(
      Environment::Testnet,
      EndpointTier::DirectTokyo,
    ))
    .with_connect_options(WsConnectOptions::new(
      "wss://direct-gateway.test.nado-backend.xyz/v1/subscribe",
    ))
    .with_subscription_config(no_ping_sub)
    .with_gateway_config(WsGatewayConfig::new().with_version(GatewayWsVersion::V2));
  assert_eq!(opts.endpoints().environment(), Environment::Testnet);
  assert_eq!(opts.endpoints().tier(), EndpointTier::DirectTokyo);
  assert_eq!(opts.subscription_config(), no_ping_sub);
  assert_eq!(opts.gateway_config().version(), GatewayWsVersion::V2);
  assert_eq!(
    opts.connect_options().url(),
    "wss://direct-gateway.test.nado-backend.xyz/v1/subscribe"
  );

  let ep = Endpoints::mainnet();
  let resolved_sub = build_connect_options(
    &ep,
    EndpointService::SubscriptionsWs,
    opts.connect_options(),
  )
  .unwrap();
  assert_eq!(
    resolved_sub
      .default_headers()
      .get(SEC_WEBSOCKET_EXTENSIONS_HEADER)
      .unwrap()
      .to_str()
      .unwrap(),
    PERMESSAGE_DEFLATE_EXTENSION
  );
  // Preserves custom permessage-deflate parameters if caller already provided the header.
  let custom_ext = WsConnectOptions::new("wss://example.com/ws")
    .try_with_header(
      SEC_WEBSOCKET_EXTENSIONS_HEADER,
      "permessage-deflate; client_max_window_bits",
    )
    .unwrap();
  let resolved_custom =
    build_connect_options(&ep, EndpointService::SubscriptionsWs, &custom_ext).unwrap();
  assert_eq!(
    resolved_custom
      .default_headers()
      .get(SEC_WEBSOCKET_EXTENSIONS_HEADER)
      .unwrap()
      .to_str()
      .unwrap(),
    "permessage-deflate; client_max_window_bits"
  );
  // Non-WS service fails strict ws:// / wss:// URL validation.
  assert!(build_connect_options(&ep, EndpointService::GatewayV1, opts.connect_options()).is_err());

  // Connect error paths: EndpointConfig, Options, DeflateRequired, Transport.
  let bad_ep_opts = WsClientOptions::mainnet().with_endpoints(
    EndpointOptions::official(Environment::Mainnet).with_subscriptions_ws_url("https://bad"),
  );
  let bad_conn_opts = WsClientOptions::mainnet().with_connect_options(
    WsConnectOptions::new("wss://example.com").with_connect_timeout(Duration::ZERO),
  );
  let missing_deflate_opts = WsClientOptions::mainnet().with_connect_options(
    WsConnectOptions::new("wss://example.com")
      .try_with_header(SEC_WEBSOCKET_EXTENSIONS_HEADER, "x-custom-only")
      .unwrap(),
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &bad_ep_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &bad_conn_opts)
      .unwrap_err()
      .is_options()
  );
  let deflate_err =
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &missing_deflate_opts).unwrap_err();
  assert!(matches!(
    deflate_err,
    WsClientError::Protocol(WsProtocolError::DeflateRequired)
  ));
  assert!(
    SyncWsClient::connect(&MockWsConnector::failing(), &opts)
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_ep_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::new(vec![]),
      &missing_deflate_opts
    ))
    .unwrap_err()
    .is_protocol()
  );
  assert!(
    block_on(AsyncWsClient::connect(&MockWsConnector::failing(), &opts))
      .unwrap_err()
      .is_transport()
  );

  // Explicit require_permessage_deflate(false) allows connecting without the extension header.
  let no_deflate_opts = WsClientOptions::mainnet()
    .with_subscription_config(WsSubscriptionConfig::new().with_require_permessage_deflate(false));
  let no_deflate_conn = MockWsConnector::new(vec![Ok(Some(WsFrame::Close))]);
  let no_deflate_client = SyncWsClient::connect(&no_deflate_conn, &no_deflate_opts).unwrap();
  assert_eq!(
    no_deflate_conn.seen_extensions.lock().unwrap().as_deref(),
    None
  );
  let _ = no_deflate_client.into_transport();

  // SyncWsClient: all frame types, BookDepthGap + Push queue, list/unsubscribe, server error,
  // private AuthRequired, reconnect replay via into_parts + connect_with_session, HeartbeatTimeout.
  let depth1 = r#"{"type":"book_depth","min_timestamp":"100","max_timestamp":"200","last_max_timestamp":"50","product_id":2,"bids":[["46851000000000000000000","2000000000000000000"]],"asks":[]}"#;
  let depth_gap = r#"{"type":"book_depth","min_timestamp":"360","max_timestamp":"400","last_max_timestamp":"350","product_id":2,"bids":[],"asks":[]}"#;
  let sync_conn = MockWsConnector::new(vec![
    Ok(None),
    Ok(Some(WsFrame::Pong(vec![1]))),
    Ok(Some(WsFrame::Ping(vec![2, 3]))),
    Ok(Some(WsFrame::Binary(depth1.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(depth_gap.to_owned()))),
    Ok(Some(WsFrame::Text(
      r#"{"error":"bad stream","id":9}"#.to_owned(),
    ))),
    Ok(Some(WsFrame::Binary(vec![0xff, 0xfe]))),
    Err(MockErr("read boom")),
    Ok(Some(WsFrame::Close)),
  ]);
  let mut sync_ws = SyncWsClient::connect(&sync_conn, &opts).unwrap();
  assert_eq!(sync_ws.endpoints().environment(), Environment::Testnet);
  assert_eq!(sync_ws.next_timeout_delay(), None);
  assert!(sync_ws.session().is_connected());

  // Pop initial Connected event.
  assert_eq!(
    sync_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    Some(WsSessionEvent::Connected)
  );

  // Order updates require auth; fills can be subscribed without it.
  let sub_addr = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);
  let fill = WsStreamSpec::Fill(WsSubaccountStream::new(sub_addr));
  let order_update = WsStreamSpec::OrderUpdate(WsSubaccountStream::new(sub_addr));
  assert!(sync_ws.subscribe(order_update).unwrap_err().is_protocol());

  let depth_spec = WsStreamSpec::BookDepth(WsProductStream::new(ProductId::new(2)));
  assert_eq!(sync_ws.subscribe(depth_spec).unwrap(), Some(1));
  assert_eq!(sync_ws.list_subscriptions().unwrap(), 2);
  assert_eq!(sync_ws.unsubscribe(depth_spec).unwrap(), Some(3));

  // Timeout returns Ok(None).
  assert!(
    sync_ws
      .next_event(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  // Pong ignored, Ping answered with Pong, Binary depth1 decoded.
  let ev_d1 = sync_ws.next_event(None).unwrap().unwrap();
  assert!(ev_d1.is_push());
  assert!(
    sync_ws
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![2, 3]))
  );
  // depth_gap produces BookDepthGap THEN Push (queued in session).
  let ev_gap = sync_ws.next_event(None).unwrap().unwrap();
  assert!(ev_gap.is_book_depth_gap());
  let ev_d2 = sync_ws.next_event(None).unwrap().unwrap();
  assert!(ev_d2.is_push());
  // Server error, invalid UTF-8 binary, transport read error, Close.
  assert!(sync_ws.next_event(None).unwrap_err().is_protocol());
  assert!(sync_ws.next_event(None).unwrap_err().is_protocol());
  assert!(sync_ws.next_event(None).unwrap_err().is_transport());
  assert_eq!(
    sync_ws.next_event(None).unwrap(),
    Some(WsSessionEvent::Disconnected)
  );
  assert!(sync_ws.next_event(None).unwrap_err().is_closed());
  assert_eq!(sync_ws.next_timeout_delay(), None);

  // Reconnect replay using into_parts + connect_with_session with both public and private streams.
  let (mut saved_session, _) = sync_ws.into_parts();
  let bbo = WsStreamSpec::BestBidOffer(WsProductStream::new(ProductId::new(2)));
  let codec = DefaultJsonCodec::default();
  saved_session.subscribe(bbo, &codec).unwrap();
  saved_session.subscribe(fill, &codec).unwrap();
  saved_session.subscribe(order_update, &codec).unwrap();
  let replay_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let mut replayed =
    SyncWsClient::connect_with_session(&replay_conn, saved_session, &WsClientOptions::mainnet())
      .unwrap();
  assert_eq!(
    replayed.next_event(None).unwrap(),
    Some(WsSessionEvent::Connected)
  );
  assert_eq!(
    replayed.next_event(None).unwrap(),
    Some(WsSessionEvent::ReauthenticationRequired)
  );
  assert_eq!(replayed.transport().sent.len(), 2);
  assert!(
    replayed
      .transport()
      .sent
      .iter()
      .any(|frame| { matches!(frame, WsFrame::Text(text) if text.contains("\"fill\"")) })
  );
  // Test (Some, Some) and (None, Some) combine_timeout arms and heartbeat ping + timeout!
  let timed_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let mut timed_ws = SyncWsClient::connect(&timed_conn, &WsClientOptions::mainnet()).unwrap();
  assert_eq!(
    timed_ws.next_event(None).unwrap(),
    Some(WsSessionEvent::Connected)
  );
  assert!(timed_ws.next_timeout_delay().is_some());
  assert!(
    timed_ws
      .next_event(Some(Duration::from_secs(60)))
      .unwrap()
      .is_none()
  );
  assert!(timed_ws.next_event(None).unwrap().is_none());

  // Trigger heartbeat SendPing -> awaiting pong delay -> Reconnect => HeartbeatTimeout.
  timed_ws.session_mut().on_tick(25_000);
  assert_eq!(timed_ws.flush_outbound().unwrap(), 1);
  assert!(timed_ws.transport().sent.contains(&WsFrame::Ping(vec![])));
  assert!(timed_ws.next_timeout_delay().is_some());
  timed_ws.session_mut().on_tick(40_000);
  let hb_err = timed_ws.flush_outbound().unwrap_err();
  assert!(hb_err.is_heartbeat_timeout());
  assert!(!hb_err.to_string().is_empty());

  // Transport send & close failure paths.
  replayed.transport_mut().fail_send = true;
  assert!(replayed.list_subscriptions().unwrap_err().is_transport());
  replayed.transport_mut().fail_close = true;
  assert!(replayed.close().unwrap_err().is_transport());

  // AsyncWsClient complete frame, method, heartbeat, and reconnect-parts coverage.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![7]))),
    Ok(Some(WsFrame::Binary(depth1.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(depth_gap.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async read boom")),
    Ok(None),
  ]);
  let mut async_ws = block_on(AsyncWsClient::connect(
    &async_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  let mut async_public = block_on(AsyncWsClient::connect(
    &MockWsConnector::new(vec![]),
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(block_on(async_public.subscribe(fill)).unwrap(), Some(1));
  assert!(
    block_on(async_public.subscribe(order_update))
      .unwrap_err()
      .is_protocol()
  );
  assert_eq!(async_ws.endpoints().environment(), Environment::Mainnet);
  assert!(async_ws.next_timeout_delay().is_some());
  assert!(async_ws.session().is_connected());
  assert_eq!(
    block_on(async_ws.next_event()).unwrap(),
    WsSessionEvent::Connected
  );
  assert!(block_on(async_ws.tick_timeout()).unwrap().is_none());
  assert_eq!(block_on(async_ws.subscribe(depth_spec)).unwrap(), Some(1));
  assert_eq!(block_on(async_ws.list_subscriptions()).unwrap(), 2);
  assert_eq!(
    block_on(async_ws.authenticate(
      StreamAuthenticationTx::new(sub_addr, TimestampMs::new(1_797_009_500_000)),
      SignatureHex::from_static(VALID_SIG),
    ))
    .unwrap(),
    3
  );
  assert_eq!(block_on(async_ws.unsubscribe(depth_spec)).unwrap(), Some(4));

  assert!(block_on(async_ws.next_event()).unwrap().is_push());
  assert!(async_ws.transport().sent.contains(&WsFrame::Pong(vec![7])));
  assert!(block_on(async_ws.next_event()).unwrap().is_book_depth_gap());
  assert!(block_on(async_ws.next_event()).unwrap().is_push());
  assert!(block_on(async_ws.next_event()).unwrap_err().is_protocol());
  assert!(block_on(async_ws.next_event()).unwrap_err().is_transport());
  assert_eq!(
    block_on(async_ws.next_event()).unwrap(),
    WsSessionEvent::Disconnected
  );
  assert!(block_on(async_ws.next_event()).unwrap_err().is_closed());

  // Async heartbeat SendPing + Reconnect -> HeartbeatTimeout.
  let hb_async_conn = MockWsConnector::new(vec![]);
  let mut hb_async = block_on(AsyncWsClient::connect(
    &hb_async_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  hb_async.session_mut().on_tick(25_000);
  assert_eq!(block_on(hb_async.flush_outbound()).unwrap(), 1);
  assert!(hb_async.transport().sent.contains(&WsFrame::Ping(vec![])));
  hb_async.session_mut().on_tick(40_000);
  assert!(
    block_on(hb_async.flush_outbound())
      .unwrap_err()
      .is_heartbeat_timeout()
  );
  let _ = hb_async.transport_mut();
  block_on(hb_async.close()).unwrap();
  let (async_saved, async_tr) = hb_async.into_parts();
  assert!(async_tr.closed);
  assert!(!async_saved.is_connected());
  let _ = async_ws.into_transport();
}

#[test]
fn gateway_ws_sync_and_async_complete_coverage() {
  let no_ping_hb = WsGatewayConfig::new().heartbeat().with_ping_interval_ms(0);
  let v2_no_ping = WsClientOptions::mainnet().with_gateway_config(
    WsGatewayConfig::new()
      .with_version(GatewayWsVersion::V2)
      .with_heartbeat(no_ping_hb),
  );
  let status_resp = r#"{"status":"success","data":"active","request_type":"query_status"}"#;
  let place_resp = r#"{"status":"success","request_type":"execute_place_order","data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#;

  // Connect errors.
  let bad_gw_ep = WsClientOptions::mainnet().with_endpoints(
    EndpointOptions::official(Environment::Mainnet).with_gateway_ws_v2_url("https://bad"),
  );
  assert!(
    SyncGatewayWsClient::connect(&MockWsConnector::new(vec![]), &bad_gw_ep)
      .unwrap_err()
      .is_endpoint_config()
  );
  assert!(
    SyncGatewayWsClient::connect(&MockWsConnector::failing(), &v2_no_ping)
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(AsyncGatewayWsClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_gw_ep
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
  assert!(
    block_on(AsyncGatewayWsClient::connect(
      &MockWsConnector::failing(),
      &v2_no_ping
    ))
    .unwrap_err()
    .is_transport()
  );

  // SyncGatewayWsClient: all frame types, send_query, send_execute, timeout, heartbeat, errors.
  let sync_conn = MockWsConnector::new(vec![
    Ok(None),
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![4]))),
    Ok(Some(WsFrame::Binary(status_resp.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(place_resp.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("gw read fail")),
    Ok(Some(WsFrame::Close)),
  ]);
  let mut sync_gw = SyncGatewayWsClient::connect(&sync_conn, &v2_no_ping).unwrap();
  assert_eq!(sync_gw.endpoints().environment(), Environment::Mainnet);
  assert_eq!(sync_gw.next_timeout_delay(), None);
  assert_eq!(sync_gw.send_query(GatewayQuery::Status).unwrap(), None);
  assert_eq!(sync_gw.send_execute(sample_execute()).unwrap(), None);
  assert_eq!(sync_gw.session().in_flight_count(), 2);
  assert!(
    sync_gw
      .next_response::<nadocurl::types::Empty>(None)
      .unwrap_err()
      .is_raw_response_required()
  );

  assert!(
    sync_gw
      .next_raw_response(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  let r1 = sync_gw.next_raw_response(None).unwrap().unwrap();
  assert_eq!(r1.request().unwrap().request_type(), Some("query_status"));
  assert_eq!(
    r1.decode::<SequencerStatus, _>(&DefaultJsonCodec::default())
      .unwrap()
      .into_data()
      .unwrap(),
    SequencerStatus::Active
  );
  assert!(sync_gw.transport().sent.contains(&WsFrame::Pong(vec![4])));
  let r2 = sync_gw.next_raw_response(None).unwrap().unwrap();
  assert_eq!(
    r2.request().unwrap().request_type(),
    Some("execute_place_order")
  );
  assert_eq!(
    r2.decode::<PlaceOrderResponse, _>(&DefaultJsonCodec::default())
      .unwrap()
      .into_data()
      .unwrap()
      .digest(),
    nadocurl::types::OrderDigest::new([0x11; 32])
  );
  assert!(
    sync_gw
      .next_response::<SequencerStatus>(None)
      .unwrap_err()
      .is_protocol()
  );
  assert!(
    sync_gw
      .next_response::<SequencerStatus>(None)
      .unwrap_err()
      .is_transport()
  );
  assert!(
    sync_gw
      .next_response::<SequencerStatus>(None)
      .unwrap_err()
      .is_closed()
  );

  // SyncGatewayWsClient heartbeat SendPing + Reconnect + close.
  let hb_conn = MockWsConnector::new(vec![Ok(None)]);
  let mut hb_gw = SyncGatewayWsClient::connect(&hb_conn, &WsClientOptions::mainnet()).unwrap();
  assert!(hb_gw.next_timeout_delay().is_some());
  hb_gw.session_mut().on_tick(25_000);
  assert_eq!(hb_gw.flush_outbound().unwrap(), 1);
  assert!(hb_gw.transport().sent.contains(&WsFrame::Ping(vec![])));
  hb_gw.session_mut().on_tick(40_000);
  assert!(hb_gw.flush_outbound().unwrap_err().is_heartbeat_timeout());
  let _ = hb_gw.transport_mut();
  hb_gw.close().unwrap();
  assert!(hb_gw.into_transport().unwrap().closed);

  // AsyncGatewayWsClient: all frame types, send_query, send_execute, heartbeat, close.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![5]))),
    Ok(Some(WsFrame::Binary(status_resp.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(place_resp.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async gw fail")),
    Ok(None),
  ]);
  let mut async_gw = block_on(AsyncGatewayWsClient::connect(
    &async_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(async_gw.endpoints().environment(), Environment::Mainnet);
  assert!(async_gw.next_timeout_delay().is_some());
  assert_eq!(
    block_on(async_gw.send_query(GatewayQuery::Status)).unwrap(),
    None
  );
  assert_eq!(
    block_on(async_gw.send_execute(sample_execute())).unwrap(),
    None
  );
  assert_eq!(async_gw.session().in_flight_count(), 2);
  block_on(async_gw.tick_timeout()).unwrap();
  assert!(
    block_on(async_gw.next_response::<nadocurl::types::Empty>())
      .unwrap_err()
      .is_raw_response_required()
  );
  let status = block_on(async_gw.next_raw_response()).unwrap();
  assert_eq!(
    status.request().unwrap().request_type(),
    Some("query_status")
  );
  assert_eq!(
    status
      .decode::<SequencerStatus, _>(&DefaultJsonCodec::default())
      .unwrap()
      .into_data()
      .unwrap(),
    SequencerStatus::Active
  );
  assert!(async_gw.transport().sent.contains(&WsFrame::Pong(vec![5])));
  let placed = block_on(async_gw.next_raw_response()).unwrap();
  assert_eq!(
    placed.request().unwrap().request_type(),
    Some("execute_place_order")
  );
  assert_eq!(
    placed
      .decode::<PlaceOrderResponse, _>(&DefaultJsonCodec::default())
      .unwrap()
      .into_data()
      .unwrap()
      .digest(),
    nadocurl::types::OrderDigest::new([0x11; 32])
  );
  assert!(
    block_on(async_gw.next_response::<SequencerStatus>())
      .unwrap_err()
      .is_protocol()
  );
  assert!(
    block_on(async_gw.next_response::<SequencerStatus>())
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(async_gw.next_response::<SequencerStatus>())
      .unwrap_err()
      .is_closed()
  );

  // AsyncGatewayWsClient heartbeat SendPing + Reconnect + close.
  let ahb_conn = MockWsConnector::new(vec![]);
  let mut ahb_gw = block_on(AsyncGatewayWsClient::connect(
    &ahb_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  ahb_gw.session_mut().on_tick(25_000);
  assert_eq!(block_on(ahb_gw.flush_outbound()).unwrap(), 1);
  assert!(ahb_gw.transport().sent.contains(&WsFrame::Ping(vec![])));
  ahb_gw.session_mut().on_tick(40_000);
  assert!(
    block_on(ahb_gw.flush_outbound())
      .unwrap_err()
      .is_heartbeat_timeout()
  );
  let _ = ahb_gw.transport_mut();
  block_on(ahb_gw.close()).unwrap();
  assert!(ahb_gw.into_transport().unwrap().closed);
  let _ = async_gw.into_transport();
  let _ = sync_gw.into_transport();

  // Concrete Tungstenite & Tokio-Tungstenite connect_default validation paths (offline).
  #[cfg(feature = "tungstenite")]
  {
    assert!(
      nadocurl::TungsteniteWsClient::connect_default(&bad_gw_ep)
        .unwrap_err()
        .is_endpoint_config()
    );
    assert!(
      nadocurl::TungsteniteGatewayWsClient::connect_default(&bad_gw_ep)
        .unwrap_err()
        .is_endpoint_config()
    );
  }
  #[cfg(feature = "tokio-tungstenite")]
  {
    assert!(
      block_on(nadocurl::TokioTungsteniteWsClient::connect_default(
        &bad_gw_ep
      ))
      .unwrap_err()
      .is_endpoint_config()
    );
    assert!(
      block_on(nadocurl::TokioTungsteniteGatewayWsClient::connect_default(
        &bad_gw_ep
      ))
      .unwrap_err()
      .is_endpoint_config()
    );
  }
}
