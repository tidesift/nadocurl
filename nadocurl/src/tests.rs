use super::VERSION;

#[test]
fn version_is_non_empty() {
  assert!(!VERSION.is_empty());
}

#[cfg(feature = "transport")]
#[test]
fn failed_response_is_reexported() {
  let _: fn(&crate::FailedResponse<()>) -> &() = crate::transport::FailedResponse::error;
}

#[cfg(all(feature = "std", feature = "transport"))]
mod http_transport_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use nadocurl_proto::{
    AuthRequirement, EncodedBody, EncodedRequest, EndpointOptions, EndpointService, EndpointTier,
    Endpoints, Environment, HttpMethod, RateLimitBucket,
  };
  use nadocurl_types::Utf8Bytes;
  use tidecurl_transport::{
    AsyncHttpTransport, BoxHttpFuture, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
    http_types::{
      HeaderMap, HeaderValue, StatusCode, Version,
      header::{CONTENT_TYPE, HeaderName},
    },
  };

  use crate::http::{AsyncHttpClient, SyncHttpClient, build_raw_request, parse_response_headers};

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

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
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
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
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

  #[test]
  fn build_raw_request_and_parse_response_headers() {
    let ep = Endpoints::for_environment_and_tier(Environment::Mainnet, EndpointTier::DirectTokyo);
    let post_req = EncodedRequest::new(
      EndpointService::GatewayV1,
      HttpMethod::Post,
      Utf8Bytes::from_static("/query"),
      EncodedBody::Json(br#"{"type":"status"}"#.to_vec()),
      AuthRequirement::Public,
      RateLimitBucket::StandardIp,
      1,
      true,
    );
    let raw_post = build_raw_request(&ep, post_req).unwrap();
    assert_eq!(raw_post.method(), HttpMethod::Post);
    assert_eq!(
      raw_post.url(),
      "https://direct-gateway.prod.nado-backend.xyz/v1/query"
    );
    assert_eq!(
      raw_post
        .headers()
        .get(CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap(),
      "application/json"
    );

    let get_req = EncodedRequest::new(
      EndpointService::GatewayV2,
      HttpMethod::Get,
      Utf8Bytes::from_static("/assets"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      RateLimitBucket::StandardIp,
      1,
      true,
    );
    let raw_get = build_raw_request(&ep, get_req).unwrap();
    assert_eq!(raw_get.method(), HttpMethod::Get);
    assert_eq!(
      raw_get.url(),
      "https://direct-gateway.prod.nado-backend.xyz/v2/assets"
    );
    assert!(!raw_get.headers().contains_key(CONTENT_TYPE));

    let mut headers = HeaderMap::new();
    headers.insert(
      HeaderName::from_static("retry-after"),
      HeaderValue::from_static("7"),
    );
    headers.insert(
      HeaderName::from_static("x-ratelimit-remaining"),
      HeaderValue::from_static("320"),
    );
    headers.insert(
      HeaderName::from_static("x-ratelimit-reset"),
      HeaderValue::from_static("1797009600"),
    );
    let resp = RawHttpResponse::new(
      StatusCode::TOO_MANY_REQUESTS,
      Version::HTTP_11,
      headers,
      vec![],
    );
    let parsed = parse_response_headers(resp.headers());
    assert_eq!(parsed.retry_after(), Some(Duration::from_secs(7)));
    assert_eq!(parsed.ratelimit_remaining(), Some(320));
    assert_eq!(parsed.ratelimit_reset_secs(), Some(1_797_009_600));
    let _: fn(&crate::FailedResponse<()>) -> &RawHttpResponse =
      crate::http::FailedResponse::response;
  }

  #[test]
  fn sync_and_async_send_encoded_without_serde() {
    let encoded = EncodedRequest::new(
      EndpointService::ArchiveV1,
      HttpMethod::Post,
      Utf8Bytes::from_static(""),
      EncodedBody::Json(br#"{"quote_price":{}}"#.to_vec()),
      AuthRequirement::Public,
      RateLimitBucket::EdgeIp,
      1,
      true,
    );

    let sync_client = SyncHttpClient::official_with_tier(
      Environment::Testnet,
      EndpointTier::Legacy,
      MockHttp::new(vec![Ok(raw_response(200, b"{}"))]),
    );
    assert_eq!(sync_client.endpoints().environment(), Environment::Testnet);
    assert_eq!(sync_client.endpoints().tier(), EndpointTier::Legacy);
    let resp = sync_client.send_encoded(encoded.clone()).unwrap();
    assert_eq!(resp.status_code(), 200);
    let reqs = sync_client.transport().take_requests();
    assert_eq!(reqs[0].url(), "https://archive.test.nado.xyz/v1");

    let bad_ep =
      EndpointOptions::official(Environment::Mainnet).with_archive_v1_url("ftp://bad.example");
    assert!(SyncHttpClient::from_endpoint_options(&bad_ep, MockHttp::new(vec![])).is_err());
    assert!(AsyncHttpClient::from_endpoint_options(&bad_ep, MockHttp::new(vec![])).is_err());

    let async_client = AsyncHttpClient::official_with_tier(
      Environment::Mainnet,
      EndpointTier::Unified,
      MockHttp::new(vec![Ok(raw_response(200, b"{}"))]),
    );
    let resp2 = block_on(async_client.send_encoded(encoded)).unwrap();
    assert_eq!(resp2.status_code(), 200);
    let reqs2 = async_client.transport().take_requests();
    assert_eq!(reqs2[0].url(), "https://api.prod.nado.xyz/archive/v1");
  }

  #[cfg(feature = "ureq")]
  #[test]
  fn ureq_http_client_constructs_from_options() {
    let mn = crate::UreqHttpClient::mainnet();
    assert_eq!(mn.endpoints().environment(), Environment::Mainnet);
    let tn = crate::UreqHttpClient::testnet();
    assert_eq!(tn.endpoints().environment(), Environment::Testnet);
    let direct = crate::UreqHttpClient::for_environment_and_tier(
      Environment::Mainnet,
      EndpointTier::DirectTokyo,
    );
    assert_eq!(direct.endpoints().tier(), EndpointTier::DirectTokyo);
    let custom = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(Environment::Testnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().environment(), Environment::Testnet);
    assert!(
      crate::UreqHttpClient::from_options(
        &EndpointOptions::official(Environment::Mainnet).with_gateway_v1_url("ftp://bad.example"),
        &tidecurl_transport::HttpClientOptions::new(),
      )
      .unwrap_err()
      .is_endpoint_config()
    );
    assert!(
      crate::UreqHttpClient::from_options(
        &EndpointOptions::official(Environment::Mainnet),
        &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::ZERO),
      )
      .unwrap_err()
      .is_options()
    );
  }

  #[cfg(feature = "reqwest")]
  #[test]
  fn reqwest_http_client_constructs_from_options() {
    let mn = crate::ReqwestHttpClient::mainnet();
    assert_eq!(mn.endpoints().environment(), Environment::Mainnet);
    let tn = crate::ReqwestHttpClient::testnet();
    assert_eq!(tn.endpoints().environment(), Environment::Testnet);
    let legacy = crate::ReqwestHttpClient::for_environment_and_tier(
      Environment::Testnet,
      EndpointTier::Legacy,
    );
    assert_eq!(legacy.endpoints().tier(), EndpointTier::Legacy);
    let custom = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().environment(), Environment::Mainnet);
    assert!(
      crate::ReqwestHttpClient::from_options(
        &EndpointOptions::official(Environment::Mainnet).with_gateway_v1_url("ftp://bad.example"),
        &tidecurl_transport::HttpClientOptions::new(),
      )
      .unwrap_err()
      .is_endpoint_config()
    );
    assert!(
      crate::ReqwestHttpClient::from_options(
        &EndpointOptions::official(Environment::Mainnet),
        &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::ZERO),
      )
      .unwrap_err()
      .is_options()
    );
  }
}

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod transport_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use nadocurl_proto::{
    DecodeError, EndpointOptions, EndpointTier, Environment, GatewayWsVersion, HttpMethod,
    WsGatewayConfig, WsSessionEvent, WsSubscriptionConfig,
    http::{
      archive::GetArchiveQuotePrice,
      execute::PlaceOrder,
      gateway::{EdgeQuery, GetContracts, GetStatus},
      rewards::GetRewardsSummary,
      trigger::PlaceTriggerOrder,
      v2::GetV2Assets,
    },
    network::{PERMESSAGE_DEFLATE_EXTENSION, SEC_WEBSOCKET_EXTENSIONS_HEADER},
  };
  use nadocurl_types::{
    ChainId, ErrorCode, EvmAddress, I128X18, OrderAppendix, OrderDigest, OrderNonce, ProductId,
    SequencerStatus, SignatureHex, Subaccount, TimestampMs, TimestampSec, TwapAppendixParams,
    gateway::{
      execute::{GatewayExecute, Order, PlaceOrderExecute},
      query::GatewayQuery,
    },
    trigger::{PlaceTriggerOrderExecute, TimeTriggerCriteria, TriggerCriteria},
    ws::{StreamAuthenticationTx, WsEvent, WsProductStream, WsStreamSpec, WsSubaccountStream},
  };
  use tidecurl_transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsFrame,
    http_types::{
      HeaderMap, HeaderValue, Response, StatusCode, Version,
      header::{CONTENT_TYPE, HeaderName, RETRY_AFTER},
    },
  };

  use crate::{
    http::{AsyncHttpClient, HttpClientError, SyncHttpClient, parse_response_headers},
    ws::{AsyncGatewayWsClient, AsyncWsClient, SyncGatewayWsClient, SyncWsClient, WsClientOptions},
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

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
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
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
    }
  }

  fn raw_response(status: u16, body: &[u8]) -> RawHttpResponse {
    raw_response_with_headers(status, HeaderMap::new(), body)
  }

  fn raw_response_with_headers(status: u16, headers: HeaderMap, body: &[u8]) -> RawHttpResponse {
    RawHttpResponse::new(
      StatusCode::from_u16(status).unwrap(),
      Version::HTTP_11,
      headers,
      body.to_vec(),
    )
  }

  #[test]
  fn sync_and_async_http_clients_route_gateway_archive_trigger_v2_and_rewards() {
    let contracts_body = br#"{"status":"success","request_type":"query_contracts","data":{"chain_id":"57073","endpoint_addr":"0x05ec92d78ed421f3d3ada77ffde167106565974e"}}"#;
    let status_body = br#"{"status":"success","data":"active"}"#;
    let quote_body = br#"{"price_x18":"1000000000000000000"}"#;
    let rewards_body =
      br#"{"points_per_epoch":[],"all_time_points":{"points":"1000000000000000000","rank":7,"tier":2}}"#;

    let mock = MockHttp::new(vec![
      Ok(raw_response(200, contracts_body)),
      Ok(raw_response(200, status_body)),
      Ok(raw_response(200, quote_body)),
      Ok(raw_response(200, b"[]")),
      Ok(raw_response(200, rewards_body)),
      Err(MockErr("connection refused")),
    ]);
    let client = SyncHttpClient::official(Environment::Mainnet, mock);

    let contracts = client.execute(&GetContracts).unwrap().into_body();
    assert_eq!(contracts.chain_id(), ChainId::INK_MAINNET);
    assert_eq!(
      client
        .execute(&EdgeQuery::new(GetStatus))
        .unwrap()
        .into_body(),
      SequencerStatus::Active
    );
    let quote = client.execute(&GetArchiveQuotePrice).unwrap().into_body();
    assert_eq!(quote.price_x18(), I128X18::ONE);
    assert!(client.execute(&GetV2Assets).unwrap().into_body().is_empty());
    let rewards = client
      .execute(&GetRewardsSummary::new(EvmAddress::MAINNET_ENDPOINT))
      .unwrap()
      .into_body();
    assert_eq!(rewards.all_time_points().rank(), 7);
    assert!(client.execute(&GetStatus).unwrap_err().is_transport());

    let reqs = client.transport().take_requests();
    assert_eq!(reqs.len(), 6);
    assert_eq!(reqs[0].url(), "https://api.prod.nado.xyz/gateway/v1/query");
    assert_eq!(reqs[0].method(), HttpMethod::Post);
    assert!(reqs[0].headers().contains_key(CONTENT_TYPE));
    assert_eq!(
      reqs[1].url(),
      "https://api.prod.nado.xyz/gateway/v1/edge/query"
    );
    assert_eq!(reqs[2].url(), "https://api.prod.nado.xyz/archive/v1");
    assert_eq!(reqs[3].url(), "https://api.prod.nado.xyz/gateway/v2/assets");
    assert_eq!(reqs[3].method(), HttpMethod::Get);
    assert!(!reqs[3].headers().contains_key(CONTENT_TYPE));
    assert_eq!(reqs[4].url(), "https://api.prod.nado.xyz/rewards/v1");
    assert_eq!(reqs[4].method(), HttpMethod::Post);

    // Async execute + Trigger execute + encode validation error.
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
    let invalid_order = PlaceOrder::new(PlaceOrderExecute::new(
      ProductId::new(2),
      order,
      SignatureHex::from_static("not-hex"),
    ));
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
    let trigger_op = PlaceTriggerOrder::new(
      PlaceTriggerOrderExecute::new(
        ProductId::new(2),
        twap_order,
        TriggerCriteria::TimeTrigger(TimeTriggerCriteria::new(60)),
        SignatureHex::from_static(VALID_SIG),
      )
      .with_id(100),
    );

    let custom_ep = EndpointOptions::official(Environment::Testnet)
      .with_trigger_v1_url("https://trigger.custom.example/v1");
    let async_client = AsyncHttpClient::from_endpoint_options(
      &custom_ep,
      MockHttp::new(vec![Ok(raw_response(
        200,
        br#"{"status":"success","id":100,"data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#,
      ))]),
    )
    .unwrap();
    assert!(
      block_on(async_client.execute(&invalid_order))
        .unwrap_err()
        .is_encode()
    );
    let acknowledgement = block_on(async_client.execute(&trigger_op))
      .unwrap()
      .into_body();
    assert_eq!(acknowledgement.digest(), OrderDigest::new([0x11; 32]));
    assert_eq!(acknowledgement.id(), Some(100));

    let async_reqs = async_client.transport().take_requests();
    assert_eq!(async_reqs.len(), 1);
    assert_eq!(
      async_reqs[0].url(),
      "https://trigger.custom.example/v1/execute"
    );
  }

  fn whole_answer_fixture_responses() -> Vec<Result<RawHttpResponse, MockErr>> {
    let mut headers_429 = HeaderMap::new();
    headers_429.insert(RETRY_AFTER, HeaderValue::from_static("12"));
    headers_429.insert(
      HeaderName::from_static("x-ratelimit-remaining"),
      HeaderValue::from_static("0"),
    );
    headers_429.insert(
      HeaderName::from_static("x-ratelimit-reset"),
      HeaderValue::from_static("1797009660"),
    );
    headers_429.insert(
      HeaderName::from_static("set-cookie"),
      HeaderValue::from_static("session=top-secret-nado-cookie"),
    );

    let mut headers_202 = HeaderMap::new();
    headers_202.insert(
      CONTENT_TYPE,
      HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers_202.insert(
      HeaderName::from_static("x-waf-action"),
      HeaderValue::from_static("challenge"),
    );

    let mut headers_200_html = HeaderMap::new();
    headers_200_html.insert(
      CONTENT_TYPE,
      HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers_200_html.insert(
      HeaderName::from_static("x-edge-firewall"),
      HeaderValue::from_static("block-page"),
    );

    let mut headers_403 = HeaderMap::new();
    headers_403.insert(
      CONTENT_TYPE,
      HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers_403.insert(
      HeaderName::from_static("server"),
      HeaderValue::from_static("cloudflare"),
    );

    let mut headers_200_ok = HeaderMap::new();
    headers_200_ok.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers_200_ok.insert(
      HeaderName::from_static("x-ratelimit-remaining"),
      HeaderValue::from_static("2395"),
    );
    headers_200_ok.insert(
      HeaderName::from_static("x-ratelimit-reset"),
      HeaderValue::from_static("1797009600"),
    );

    vec![
      Ok(raw_response_with_headers(
        429,
        headers_429,
        br#"{"status":"failure","error":"Too many requests","error_code":1000,"request_type":"query_status"}"#,
      )),
      Ok(raw_response_with_headers(
        202,
        headers_202,
        b"<!doctype html><html><body>Just a moment...</body></html>",
      )),
      Ok(raw_response_with_headers(
        200,
        headers_200_html,
        b"<html><head><title>Blocked</title></head><body>Firewall</body></html>",
      )),
      Ok(raw_response_with_headers(
        403,
        headers_403,
        b"<html><body><h1>403 Forbidden</h1></body></html>",
      )),
      Ok(raw_response_with_headers(
        200,
        headers_200_ok,
        br#"{"status":"success","data":"active"}"#,
      )),
    ]
  }

  fn assert_whole_answer_results(
    res_429: Result<Response<SequencerStatus>, HttpClientError<MockErr>>,
    res_202: Result<Response<SequencerStatus>, HttpClientError<MockErr>>,
    res_200_html: Result<Response<SequencerStatus>, HttpClientError<MockErr>>,
    res_403: Result<Response<SequencerStatus>, HttpClientError<MockErr>>,
    res_200_ok: Result<Response<SequencerStatus>, HttpClientError<MockErr>>,
  ) {
    // 429 with Retry-After + Nado exchange error body: status, delay, and error code from one value.
    let err_429 = res_429.unwrap_err();
    let dbg_429 = format!("{err_429:?}");
    assert!(!dbg_429.contains("top-secret-nado-cookie"));
    assert!(dbg_429.contains("<redacted>"));
    match err_429 {
      HttpClientError::Decode(failed) => {
        assert_eq!(failed.response().status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(failed.response().status_code(), 429);
        assert_eq!(
          failed.response().retry_after(),
          Some(Duration::from_secs(12))
        );
        assert_eq!(
          failed.response().body(),
          br#"{"status":"failure","error":"Too many requests","error_code":1000,"request_type":"query_status"}"#
        );
        let parsed = parse_response_headers(failed.response().headers());
        assert_eq!(parsed.retry_after(), Some(Duration::from_secs(12)));
        assert_eq!(parsed.ratelimit_remaining(), Some(0));
        assert_eq!(parsed.ratelimit_reset_secs(), Some(1_797_009_660));
        match failed.error() {
          DecodeError::Api(api) => {
            assert_eq!(api.status(), 429);
            assert_eq!(api.code(), Some(ErrorCode::RATE_LIMIT_EXCEEDED));
            assert_eq!(api.message(), "Too many requests");
            assert_eq!(api.request_type(), Some("query_status"));
            assert!(api.is_rate_limit());
          }
          other => panic!("expected DecodeError::Api, got {other:?}"),
        }
        let (decode_err, raw) = failed.into_parts();
        assert!(matches!(
          &decode_err,
          DecodeError::Api(api) if api.code() == Some(ErrorCode::RATE_LIMIT_EXCEEDED)
        ));
        assert_eq!(raw.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(raw.retry_after(), Some(Duration::from_secs(12)));
      }
      other => panic!("expected HttpClientError::Decode, got {other:?}"),
    }

    // 202 with an HTML page: status, headers, and HTML body are preserved.
    let err_202 = res_202.unwrap_err();
    assert!(!format!("{err_202:?}").contains("Just a moment..."));
    match err_202 {
      HttpClientError::Decode(failed) => {
        assert!(failed.error().is_json());
        assert_eq!(failed.response().status(), StatusCode::ACCEPTED);
        assert_eq!(
          failed
            .response()
            .headers()
            .get(CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap(),
          "text/html; charset=utf-8"
        );
        assert_eq!(
          failed
            .response()
            .headers()
            .get("x-waf-action")
            .unwrap()
            .to_str()
            .unwrap(),
          "challenge"
        );
        assert_eq!(
          failed.response().body(),
          b"<!doctype html><html><body>Just a moment...</body></html>"
        );
      }
      other => panic!("expected HttpClientError::Decode, got {other:?}"),
    }

    // 200 with an HTML page: status, headers, and HTML body are preserved.
    match res_200_html.unwrap_err() {
      HttpClientError::Decode(failed) => {
        assert!(failed.error().is_json());
        assert_eq!(failed.response().status(), StatusCode::OK);
        assert_eq!(
          failed
            .response()
            .headers()
            .get(CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap(),
          "text/html; charset=utf-8"
        );
        assert_eq!(
          failed
            .response()
            .headers()
            .get("x-edge-firewall")
            .unwrap()
            .to_str()
            .unwrap(),
          "block-page"
        );
        assert_eq!(
          failed.response().body(),
          b"<html><head><title>Blocked</title></head><body>Firewall</body></html>"
        );
      }
      other => panic!("expected HttpClientError::Decode, got {other:?}"),
    }

    // 403 with HTML: status, headers, and HTML body are preserved alongside HttpStatus error.
    match res_403.unwrap_err() {
      HttpClientError::Decode(failed) => {
        assert!(matches!(
          failed.error(),
          DecodeError::HttpStatus(err) if err.status() == 403
        ));
        assert_eq!(failed.response().status(), StatusCode::FORBIDDEN);
        assert_eq!(
          failed
            .response()
            .headers()
            .get(CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap(),
          "text/html; charset=utf-8"
        );
        assert_eq!(
          failed
            .response()
            .headers()
            .get("server")
            .unwrap()
            .to_str()
            .unwrap(),
          "cloudflare"
        );
        assert_eq!(
          failed.response().body(),
          b"<html><body><h1>403 Forbidden</h1></body></html>"
        );
      }
      other => panic!("expected HttpClientError::Decode, got {other:?}"),
    }

    // Success with Nado rate-limit headers: value and headers preserved and parsed via &HeaderMap.
    let ok_resp = res_200_ok.unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    assert_eq!(ok_resp.version(), Version::HTTP_11);
    assert_eq!(
      ok_resp
        .headers()
        .get(CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap(),
      "application/json"
    );
    assert_eq!(
      ok_resp
        .headers()
        .get("x-ratelimit-remaining")
        .unwrap()
        .to_str()
        .unwrap(),
      "2395"
    );
    let parsed_ok = parse_response_headers(ok_resp.headers());
    assert_eq!(parsed_ok.retry_after(), None);
    assert_eq!(parsed_ok.ratelimit_remaining(), Some(2_395));
    assert_eq!(parsed_ok.ratelimit_reset_secs(), Some(1_797_009_600));
    assert_eq!(ok_resp.into_body(), SequencerStatus::Active);
  }

  #[test]
  fn sync_http_client_keeps_whole_response_on_success_and_failure() {
    let client = SyncHttpClient::official(
      Environment::Mainnet,
      MockHttp::new(whole_answer_fixture_responses()),
    );
    let res_429 = client.execute(&GetStatus);
    let res_202 = client.execute(&GetStatus);
    let res_200_html = client.execute(&GetStatus);
    let res_403 = client.execute(&GetStatus);
    let res_200_ok = client.execute(&GetStatus);
    assert_whole_answer_results(res_429, res_202, res_200_html, res_403, res_200_ok);
  }

  #[test]
  fn async_http_client_keeps_whole_response_on_success_and_failure() {
    let client = AsyncHttpClient::official(
      Environment::Mainnet,
      MockHttp::new(whole_answer_fixture_responses()),
    );
    let res_429 = block_on(client.execute(&GetStatus));
    let res_202 = block_on(client.execute(&GetStatus));
    let res_200_html = block_on(client.execute(&GetStatus));
    let res_403 = block_on(client.execute(&GetStatus));
    let res_200_ok = block_on(client.execute(&GetStatus));
    assert_whole_answer_results(res_429, res_202, res_200_html, res_403, res_200_ok);
  }

  struct MockWs {
    sent: Vec<WsFrame>,
    inbound: VecDeque<Option<WsFrame>>,
    closed: bool,
  }

  impl MockWs {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        sent: Vec::new(),
        inbound: inbound.into(),
        closed: false,
      }
    }
  }

  impl SyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
      self.sent.push(frame);
      Ok(())
    }

    fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
      Ok(self.inbound.pop_front().unwrap_or(Some(WsFrame::Close)))
    }

    fn close(&mut self) -> Result<(), Self::Error> {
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
      let frame = self.inbound.pop_front().flatten();
      Box::pin(async move { Ok(frame) })
    }

    fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::close(self);
      Box::pin(async move { res })
    }
  }

  struct MockWsConnector {
    seen_url: Mutex<Option<String>>,
    seen_extensions: Mutex<Option<String>>,
    inbound: Mutex<Vec<Option<WsFrame>>>,
  }

  impl MockWsConnector {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        seen_url: Mutex::new(None),
        seen_extensions: Mutex::new(None),
        inbound: Mutex::new(inbound),
      }
    }
  }

  impl SyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect(
      &self,
      options: &ResolvedWsConnectOptions,
    ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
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
    ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>>
    {
      let res = SyncWsConnector::connect(self, options);
      Box::pin(async move { res })
    }
  }

  #[test]
  fn sync_and_async_subscriptions_ws_attach_deflate_subscribe_auth_and_reply_pings() {
    let options = WsClientOptions::mainnet();
    let bbo_frame = r#"{"type":"best_bid_offer","timestamp":"1000","product_id":2,"bid_price":"46850000000000000000000","bid_qty":"1000000000000000000","ask_price":"46852000000000000000000","ask_qty":"1500000000000000000"}"#;
    let sub_addr = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);

    let connector = MockWsConnector::new(vec![
      Some(WsFrame::Ping(vec![9, 8])),
      Some(WsFrame::Text(r#"{"result":null,"id":1}"#.to_owned())),
      Some(WsFrame::Text(bbo_frame.to_owned())),
      Some(WsFrame::Text(r#"{"result":null,"id":2}"#.to_owned())),
      Some(WsFrame::Close),
    ]);

    let mut client = SyncWsClient::connect(&connector, &options).unwrap();
    assert_eq!(
      connector.seen_url.lock().unwrap().as_deref(),
      Some("wss://api.prod.nado.xyz/gateway/v1/subscribe")
    );
    assert_eq!(
      connector.seen_extensions.lock().unwrap().as_deref(),
      Some(PERMESSAGE_DEFLATE_EXTENSION)
    );

    assert_eq!(
      client.next_event(Some(Duration::from_millis(50))).unwrap(),
      Some(WsSessionEvent::Connected)
    );

    let bbo_spec = WsStreamSpec::BestBidOffer(WsProductStream::new(ProductId::new(2)));
    assert_eq!(client.subscribe(bbo_spec).unwrap(), Some(1));
    let auth_id = client
      .authenticate(
        StreamAuthenticationTx::new(sub_addr, TimestampMs::new(1_797_009_500_000)),
        SignatureHex::from_static(VALID_SIG),
      )
      .unwrap();
    assert_eq!(auth_id, 2);

    let ev1 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(ev1, WsSessionEvent::Ack(a) if a.id() == Some(1)));
    assert!(client.transport().sent.contains(&WsFrame::Pong(vec![9, 8])));

    let ev2 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(
      ev2,
      WsSessionEvent::Push(p) if matches!(&*p, WsEvent::BestBidOffer(_))
    ));

    let ev3 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(ev3, WsSessionEvent::Authenticated { .. }));
    let ev4 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(ev4, WsSessionEvent::Ack(a) if a.id() == Some(2)));

    // Order updates can be subscribed after authentication.
    let order_update = WsStreamSpec::OrderUpdate(WsSubaccountStream::new(sub_addr));
    assert_eq!(client.subscribe(order_update).unwrap(), Some(3));
    assert!(client.next_event(None).unwrap_err().is_closed());
    client.close().unwrap();
    assert!(client.transport().closed);

    // Async subscriptions mirror.
    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(r#"{"result":null,"id":1}"#.to_owned())),
      Some(WsFrame::Close),
    ]);
    let mut async_client = block_on(AsyncWsClient::connect(&async_conn, &options)).unwrap();
    assert_eq!(
      block_on(async_client.next_event()).unwrap(),
      WsSessionEvent::Connected
    );
    assert_eq!(block_on(async_client.subscribe(bbo_spec)).unwrap(), Some(1));
    assert!(matches!(
      block_on(async_client.next_event()).unwrap(),
      WsSessionEvent::Ack(_)
    ));
    assert!(block_on(async_client.next_event()).unwrap_err().is_closed());
  }

  #[test]
  fn sync_and_async_gateway_ws_v1_and_v2_clients() {
    let v2_opts = WsClientOptions::official_with_tier(Environment::Mainnet, EndpointTier::Unified)
      .with_gateway_config(WsGatewayConfig::new().with_version(GatewayWsVersion::V2));
    let sync_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(
        r#"{"status":"success","data":"active"}"#.to_owned(),
      )),
      Some(WsFrame::Close),
    ]);
    let mut sync_gw = SyncGatewayWsClient::connect(&sync_conn, &v2_opts).unwrap();
    assert_eq!(
      sync_conn.seen_url.lock().unwrap().as_deref(),
      Some("wss://api.prod.nado.xyz/gateway/ws/v2")
    );
    assert_eq!(sync_conn.seen_extensions.lock().unwrap().as_deref(), None);
    assert_eq!(sync_gw.send_query(GatewayQuery::Status).unwrap(), None);
    assert_eq!(sync_gw.session().in_flight_count(), 1);
    let resp = sync_gw
      .next_response::<SequencerStatus>(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert_eq!(resp.id(), None);
    assert_eq!(resp.into_data().unwrap(), SequencerStatus::Active);
    assert_eq!(sync_gw.session().in_flight_count(), 0);
    assert!(
      sync_gw
        .next_response::<SequencerStatus>(None)
        .unwrap_err()
        .is_closed()
    );

    // Async Gateway WS v1 sequential dispatch.
    let v1_opts = WsClientOptions::testnet()
      .with_gateway_config(WsGatewayConfig::new().with_version(GatewayWsVersion::V1))
      .with_subscription_config(WsSubscriptionConfig::new());
    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(
        r#"{"status":"success","data":"active"}"#.to_owned(),
      )),
      Some(WsFrame::Close),
    ]);
    let mut async_gw = block_on(AsyncGatewayWsClient::connect(&async_conn, &v1_opts)).unwrap();
    assert_eq!(
      async_conn.seen_url.lock().unwrap().as_deref(),
      Some("wss://api.test.nado.xyz/gateway/v1/ws")
    );
    assert_eq!(
      block_on(async_gw.send_query(GatewayQuery::Status)).unwrap(),
      None
    );
    // Second sequential v1 request rejected while one is in flight.
    let err = block_on(async_gw.send_query(GatewayQuery::Contracts)).unwrap_err();
    assert!(err.is_protocol());
    let resp = block_on(async_gw.next_response::<SequencerStatus>()).unwrap();
    assert_eq!(resp.into_data().unwrap(), SequencerStatus::Active);

    // Ensure send_execute compiles and works over Gateway WS.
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
    let exec = GatewayExecute::PlaceOrder(Box::new(PlaceOrderExecute::new(
      ProductId::new(2),
      order,
      SignatureHex::from_static(VALID_SIG),
    )));
    assert_eq!(block_on(async_gw.send_execute(exec)).unwrap(), None);
    assert!(
      block_on(async_gw.next_response::<SequencerStatus>())
        .unwrap_err()
        .is_closed()
    );
  }
}
