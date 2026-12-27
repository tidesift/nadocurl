#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
};
use std::sync::{
  Mutex,
  atomic::{AtomicUsize, Ordering},
};

use nadocurl::{
  AsyncHttpClient, HttpClientError, HttpDisposition, SyncHttpClient,
  proto::{Environment, http::execute::PlaceOrder},
  transport::{
    AsyncHttpTransport, BoxHttpFuture, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
    http_types::{HeaderMap, HeaderValue, StatusCode, Version},
  },
  types::{
    EvmAddress, I128X18, OrderAppendix, OrderNonce, ProductId, SignatureHex, Subaccount,
    TimestampMs, TimestampSec,
    gateway::execute::{Order, PlaceOrderExecute},
  },
};

const SIGNATURE: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";
const REJECTION: &[u8] = br#"{"status":"failure","error":"insufficient health","error_code":2006}"#;
const INTERNAL_ERROR: &[u8] = br#"{"status":"failure","error":"internal error","error_code":5000}"#;
const OTHER_ERROR: &[u8] = br#"{"status":"failure","error":"unknown rejection","error_code":5001}"#;
const ACCEPTED: &[u8] = br#"{"status":"success","data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#;

#[derive(Debug)]
struct Timeout;

impl fmt::Display for Timeout {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("timeout")
  }
}

impl std::error::Error for Timeout {}

struct RecordingTransport {
  calls: AtomicUsize,
  response: Mutex<Option<Result<RawHttpResponse, Timeout>>>,
}

impl RecordingTransport {
  fn new(response: Result<RawHttpResponse, Timeout>) -> Self {
    Self {
      calls: AtomicUsize::new(0),
      response: Mutex::new(Some(response)),
    }
  }
}

impl SyncHttpTransport for RecordingTransport {
  type Error = Timeout;

  fn send(&self, _: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
    self.calls.fetch_add(1, Ordering::SeqCst);
    self.response.lock().unwrap().take().expect("one handoff")
  }
}

impl AsyncHttpTransport for RecordingTransport {
  type Error = Timeout;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    Box::pin(async move { SyncHttpTransport::send(self, request) })
  }
}

fn response(status: u16, body: &[u8]) -> RawHttpResponse {
  let mut headers = HeaderMap::new();
  headers.insert("x-test-response", HeaderValue::from_static("kept"));
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    Version::HTTP_11,
    headers,
    body.to_vec(),
  )
}

fn order(amount: I128X18) -> PlaceOrder {
  let tx = Order::new(
    Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
    I128X18::from_whole(100),
    amount,
    TimestampSec::new(4_294_967_295),
    OrderNonce::try_pack(TimestampMs::new(1_797_009_460_121), 1).unwrap(),
    OrderAppendix::DEFAULT_V1,
  );
  PlaceOrder::new(PlaceOrderExecute::new(
    ProductId::new(2),
    tx,
    SignatureHex::from_static(SIGNATURE),
  ))
}

fn block_on<F: Future>(future: F) -> F::Output {
  let mut future = Box::pin(future);
  let mut cx = Context::from_waker(Waker::noop());
  match Pin::as_mut(&mut future).poll(&mut cx) {
    Poll::Ready(result) => result,
    Poll::Pending => panic!("recording transport must complete immediately"),
  }
}

fn check_response(
  error: HttpClientError<Timeout>,
  expected: HttpDisposition,
  status: u16,
  body: &[u8],
) {
  assert_eq!(error.disposition(), expected);
  let HttpClientError::Decode(failed) = error else {
    panic!("expected the raw response to be retained");
  };
  assert_eq!(failed.response().status_code(), status);
  assert_eq!(failed.response().version(), Version::HTTP_11);
  assert_eq!(failed.response().body(), body);
  assert_eq!(failed.response().headers()["x-test-response"], "kept");
}

#[test]
fn sync_dispositions_follow_handoff_and_preserve_response() {
  let client =
    SyncHttpClient::official(Environment::Mainnet, RecordingTransport::new(Err(Timeout)));
  let error = client.execute(&order(I128X18::ZERO)).unwrap_err();
  assert_eq!(error.disposition(), HttpDisposition::NotSent);
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 0);
  let error = client.execute(&order(I128X18::ONE)).unwrap_err();
  assert_eq!(error.disposition(), HttpDisposition::Unknown);
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 1);

  for (status, body, expected) in [
    (400, REJECTION, HttpDisposition::Answer),
    (200, REJECTION, HttpDisposition::Answer),
    (200, INTERNAL_ERROR, HttpDisposition::Unknown),
    (200, OTHER_ERROR, HttpDisposition::Answer),
    (200, b"not-json".as_slice(), HttpDisposition::Unknown),
    (500, REJECTION, HttpDisposition::Unknown),
    (408, REJECTION, HttpDisposition::Unknown),
    (
      200,
      br#"{"status":"failure","error":"sequencer timed out"}"#.as_slice(),
      HttpDisposition::Unknown,
    ),
  ] {
    let client = SyncHttpClient::official(
      Environment::Mainnet,
      RecordingTransport::new(Ok(response(status, body))),
    );
    check_response(
      client.execute(&order(I128X18::ONE)).unwrap_err(),
      expected,
      status,
      body,
    );
    assert_eq!(client.transport().calls.load(Ordering::SeqCst), 1);
  }
  let client = SyncHttpClient::official(
    Environment::Mainnet,
    RecordingTransport::new(Ok(response(200, ACCEPTED))),
  );
  assert_eq!(
    client.execute(&order(I128X18::ONE)).unwrap().status(),
    StatusCode::OK
  );
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 1);
}

#[test]
fn async_dispositions_follow_handoff_and_preserve_response() {
  let client =
    AsyncHttpClient::official(Environment::Mainnet, RecordingTransport::new(Err(Timeout)));
  let error = block_on(client.execute(&order(I128X18::ZERO))).unwrap_err();
  assert_eq!(error.disposition(), HttpDisposition::NotSent);
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 0);
  let error = block_on(client.execute(&order(I128X18::ONE))).unwrap_err();
  assert_eq!(error.disposition(), HttpDisposition::Unknown);
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 1);

  for (status, body, expected) in [
    (400, REJECTION, HttpDisposition::Answer),
    (200, REJECTION, HttpDisposition::Answer),
    (200, INTERNAL_ERROR, HttpDisposition::Unknown),
    (200, OTHER_ERROR, HttpDisposition::Answer),
    (200, b"not-json".as_slice(), HttpDisposition::Unknown),
    (500, REJECTION, HttpDisposition::Unknown),
  ] {
    let client = AsyncHttpClient::official(
      Environment::Mainnet,
      RecordingTransport::new(Ok(response(status, body))),
    );
    check_response(
      block_on(client.execute(&order(I128X18::ONE))).unwrap_err(),
      expected,
      status,
      body,
    );
    assert_eq!(client.transport().calls.load(Ordering::SeqCst), 1);
  }
  let client = AsyncHttpClient::official(
    Environment::Mainnet,
    RecordingTransport::new(Ok(response(200, ACCEPTED))),
  );
  assert_eq!(
    block_on(client.execute(&order(I128X18::ONE)))
      .unwrap()
      .status(),
    StatusCode::OK
  );
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 1);
}
