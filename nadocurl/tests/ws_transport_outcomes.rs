#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::{Future, pending},
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{
  collections::VecDeque,
  sync::{Arc, Mutex},
};

use nadocurl::{
  AsyncGatewayWsClient, AsyncWsClient, SyncGatewayWsClient, SyncWsClient, WsClientOptions,
  proto::{
    DefaultJsonCodec, GatewayWsVersion, WsGatewayConfig, WsGatewayDisposition, WsSubscriptionConfig,
  },
  transport::{
    AsyncWsConnector, AsyncWsTransport, BoxWsFuture, ResolvedWsConnectOptions, SyncWsConnector,
    SyncWsTransport, WsFrame,
  },
  types::{
    EvmAddress, I128X18, OrderAppendix, OrderNonce, ProductId, SignatureHex, Subaccount, ThinVec,
    TimestampMs, TimestampSec,
    gateway::execute::{
      CancelProductOrdersExecute, CancellationProducts, GatewayExecute, Order, PlaceOrderExecute,
    },
    ws::{WsStreamSpec, WsSubaccountStream},
  },
};

const SIGNATURE: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct FakeError;
impl fmt::Display for FakeError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("fake transport error")
  }
}
impl std::error::Error for FakeError {}

#[derive(Debug, Copy, Clone)]
enum WriteMode {
  Succeed,
  FailFirst,
  PendingFirst,
}

#[derive(Debug)]
struct State {
  mode: WriteMode,
  attempts: Vec<WsFrame>,
  reads: VecDeque<Result<Option<WsFrame>, FakeError>>,
}

#[derive(Debug, Clone)]
struct Connector(Arc<Mutex<State>>);

impl Connector {
  fn new(mode: WriteMode, reads: Vec<Result<Option<WsFrame>, FakeError>>) -> Self {
    Self(Arc::new(Mutex::new(State {
      mode,
      attempts: Vec::new(),
      reads: reads.into(),
    })))
  }
  fn attempts(&self) -> Vec<WsFrame> {
    self.0.lock().unwrap().attempts.clone()
  }
}

#[derive(Debug)]
struct Transport(Arc<Mutex<State>>);

impl SyncWsConnector for Connector {
  type Transport = Transport;
  fn connect(&self, _: &ResolvedWsConnectOptions) -> Result<Transport, FakeError> {
    Ok(Transport(self.0.clone()))
  }
}
impl AsyncWsConnector for Connector {
  type Transport = Transport;
  fn connect<'a>(
    &'a self,
    _: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Transport, FakeError>> {
    let transport = Transport(self.0.clone());
    Box::pin(async move { Ok(transport) })
  }
}

impl SyncWsTransport for Transport {
  type Error = FakeError;
  fn send_frame(&mut self, frame: WsFrame) -> Result<(), FakeError> {
    let mut state = self.0.lock().unwrap();
    state.attempts.push(frame);
    if state.attempts.len() == 1 && matches!(state.mode, WriteMode::FailFirst) {
      Err(FakeError)
    } else {
      Ok(())
    }
  }
  fn read_frame(&mut self, _: Option<Duration>) -> Result<Option<WsFrame>, FakeError> {
    self.0.lock().unwrap().reads.pop_front().unwrap_or(Ok(None))
  }
  fn close(&mut self) -> Result<(), FakeError> {
    Ok(())
  }
}

impl AsyncWsTransport for Transport {
  type Error = FakeError;
  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), FakeError>> {
    let state = self.0.clone();
    Box::pin(async move {
      let (first, mode) = {
        let mut state = state.lock().unwrap();
        state.attempts.push(frame);
        (state.attempts.len() == 1, state.mode)
      };
      match (first, mode) {
        (true, WriteMode::FailFirst) => Err(FakeError),
        (true, WriteMode::PendingFirst) => pending().await,
        _ => Ok(()),
      }
    })
  }
  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, FakeError>> {
    let response = self.0.lock().unwrap().reads.pop_front();
    Box::pin(async move {
      match response {
        Some(response) => response,
        None => pending().await,
      }
    })
  }
  fn close(&mut self) -> BoxWsFuture<'_, Result<(), FakeError>> {
    Box::pin(async { Ok(()) })
  }
}

fn options() -> WsClientOptions {
  let config = WsGatewayConfig::new();
  let heartbeat = config.heartbeat().with_ping_interval_ms(0);
  WsClientOptions::mainnet().with_gateway_config(
    config
      .with_version(GatewayWsVersion::V2)
      .with_heartbeat(heartbeat),
  )
}

fn execute(id: u64) -> GatewayExecute {
  let order = Order::new(
    Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
    I128X18::from_whole(100),
    I128X18::ONE,
    TimestampSec::new(4_294_967_295),
    OrderNonce::try_pack(TimestampMs::new(1_797_009_460_121), 1).unwrap(),
    OrderAppendix::DEFAULT_V1,
  );
  GatewayExecute::PlaceOrder(Box::new(
    PlaceOrderExecute::new(
      ProductId::new(2),
      order,
      SignatureHex::from_static(SIGNATURE),
    )
    .with_id(id),
  ))
}

fn cancel(id: u64) -> GatewayExecute {
  GatewayExecute::CancelProductOrders(
    CancelProductOrdersExecute::new(
      CancellationProducts::new(
        Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
        ThinVec::empty(),
        OrderNonce::new(1),
      ),
      SignatureHex::from_static(SIGNATURE),
    )
    .with_id(id),
  )
}

fn block_on<F: Future>(future: F) -> F::Output {
  let mut future = Box::pin(future);
  let mut cx = Context::from_waker(Waker::noop());
  match future.as_mut().poll(&mut cx) {
    Poll::Ready(result) => result,
    Poll::Pending => panic!("future unexpectedly pending"),
  }
}

fn assert_outcomes(
  session: &mut nadocurl::proto::WsGatewaySession,
  first: WsGatewayDisposition,
  second: WsGatewayDisposition,
) {
  let one = session.poll_outcome().unwrap();
  let two = session.poll_outcome().unwrap();
  assert_eq!(
    (one.request().caller_ids(), one.disposition()),
    (&[Some(7)][..], first)
  );
  assert_eq!(
    (two.request().caller_ids(), two.disposition()),
    (&[Some(8)][..], second)
  );
  assert!(session.poll_outcome().is_none());
  assert_eq!(session.in_flight_count(), 0);
}

#[test]
fn sync_failure_clears_tail_and_cannot_drop_outstanding_results() {
  let connector = Connector::new(WriteMode::FailFirst, vec![]);
  let mut client = SyncGatewayWsClient::connect(&connector, &options()).unwrap();
  client
    .session_mut()
    .send_execute(execute(7), &DefaultJsonCodec::default())
    .unwrap();
  assert!(client.send_execute(cancel(8)).unwrap_err().is_transport());
  assert_eq!(connector.attempts().len(), 1);
  assert!(!client.session().is_connected());
  assert!(
    client
      .session_mut()
      .send_execute(execute(9), &DefaultJsonCodec::default())
      .unwrap_err()
      .is_not_connected()
  );
  let mut client = *client.into_transport().unwrap_err();
  assert_outcomes(
    client.session_mut(),
    WsGatewayDisposition::Unknown,
    WsGatewayDisposition::NotSent,
  );
  assert_eq!(client.flush_outbound().unwrap(), 0);
  client.session_mut().on_connected(1);
  assert_eq!(client.flush_outbound().unwrap(), 0);
  assert_eq!(connector.attempts().len(), 1);
}

#[test]
fn dropping_pending_async_write_settles_first_and_clears_tail() {
  let connector = Connector::new(WriteMode::PendingFirst, vec![]);
  let mut client = block_on(AsyncGatewayWsClient::connect(&connector, &options())).unwrap();
  client
    .session_mut()
    .send_execute(execute(7), &DefaultJsonCodec::default())
    .unwrap();
  let mut send = Box::pin(client.send_execute(cancel(8)));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(matches!(send.as_mut().poll(&mut cx), Poll::Pending));
  drop(send);
  assert_eq!(connector.attempts().len(), 1);
  assert!(!client.session().is_connected());
  assert_outcomes(
    client.session_mut(),
    WsGatewayDisposition::Unknown,
    WsGatewayDisposition::NotSent,
  );
  assert_eq!(block_on(client.flush_outbound()).unwrap(), 0);
  client.session_mut().on_connected(1);
  assert_eq!(block_on(client.flush_outbound()).unwrap(), 0);
  assert_eq!(connector.attempts().len(), 1);
}

#[test]
fn async_failed_write_settles_first_and_clears_tail() {
  let connector = Connector::new(WriteMode::FailFirst, vec![]);
  let mut client = block_on(AsyncGatewayWsClient::connect(&connector, &options())).unwrap();
  client
    .session_mut()
    .send_execute(execute(7), &DefaultJsonCodec::default())
    .unwrap();
  assert!(
    block_on(client.send_execute(cancel(8)))
      .unwrap_err()
      .is_transport()
  );
  assert_outcomes(
    client.session_mut(),
    WsGatewayDisposition::Unknown,
    WsGatewayDisposition::NotSent,
  );
  assert_eq!(block_on(client.flush_outbound()).unwrap(), 0);
  client.session_mut().on_connected(1);
  assert_eq!(block_on(client.flush_outbound()).unwrap(), 0);
  assert_eq!(connector.attempts().len(), 1);
}

#[test]
fn failed_control_frame_leaves_both_requests_not_sent() {
  let connector = Connector::new(WriteMode::FailFirst, vec![]);
  let mut sync = SyncGatewayWsClient::connect(&connector, &options()).unwrap();
  sync.session_mut().on_ping(0, b"p");
  sync
    .session_mut()
    .send_execute(execute(7), &DefaultJsonCodec::default())
    .unwrap();
  assert!(sync.send_execute(cancel(8)).unwrap_err().is_transport());
  assert_eq!(connector.attempts(), vec![WsFrame::Pong(b"p".to_vec())]);
  assert_outcomes(
    sync.session_mut(),
    WsGatewayDisposition::NotSent,
    WsGatewayDisposition::NotSent,
  );

  let connector = Connector::new(WriteMode::FailFirst, vec![]);
  let mut asynchronous = block_on(AsyncGatewayWsClient::connect(&connector, &options())).unwrap();
  asynchronous.session_mut().on_ping(0, b"p");
  asynchronous
    .session_mut()
    .send_execute(execute(7), &DefaultJsonCodec::default())
    .unwrap();
  assert!(
    block_on(asynchronous.send_execute(cancel(8)))
      .unwrap_err()
      .is_transport()
  );
  assert_eq!(connector.attempts(), vec![WsFrame::Pong(b"p".to_vec())]);
  assert_outcomes(
    asynchronous.session_mut(),
    WsGatewayDisposition::NotSent,
    WsGatewayDisposition::NotSent,
  );
}

#[test]
fn read_failure_and_close_settle_sent_work_once() {
  let connector = Connector::new(WriteMode::Succeed, vec![Err(FakeError)]);
  let mut sync = SyncGatewayWsClient::connect(&connector, &options()).unwrap();
  sync.send_execute(execute(7)).unwrap();
  assert!(sync.next_raw_response(None).unwrap_err().is_transport());
  let outcome = sync.session_mut().poll_outcome().unwrap();
  assert_eq!(outcome.request().caller_ids(), &[Some(7)]);
  assert_eq!(outcome.disposition(), WsGatewayDisposition::Unknown);
  assert!(sync.session_mut().poll_outcome().is_none());
  assert!(sync.next_raw_response(None).unwrap_err().is_closed());

  let connector = Connector::new(WriteMode::Succeed, vec![Err(FakeError)]);
  let mut asynchronous = block_on(AsyncGatewayWsClient::connect(&connector, &options())).unwrap();
  block_on(asynchronous.send_execute(execute(7))).unwrap();
  assert!(
    block_on(asynchronous.next_raw_response())
      .unwrap_err()
      .is_transport()
  );
  let outcome = asynchronous.session_mut().poll_outcome().unwrap();
  assert_eq!(outcome.request().caller_ids(), &[Some(7)]);
  assert_eq!(outcome.disposition(), WsGatewayDisposition::Unknown);
  assert!(asynchronous.session_mut().poll_outcome().is_none());
  assert!(
    block_on(asynchronous.next_raw_response())
      .unwrap_err()
      .is_closed()
  );

  let connector = Connector::new(WriteMode::Succeed, vec![]);
  let mut sync = SyncGatewayWsClient::connect(&connector, &options()).unwrap();
  sync.send_execute(execute(7)).unwrap();
  sync.close().unwrap();
  assert_eq!(
    sync.session_mut().poll_outcome().unwrap().disposition(),
    WsGatewayDisposition::Unknown
  );
  sync.close().unwrap();
  assert!(sync.session_mut().poll_outcome().is_none());

  let connector = Connector::new(WriteMode::Succeed, vec![]);
  let mut sync = SyncGatewayWsClient::connect(&connector, &options()).unwrap();
  sync.send_execute(execute(7)).unwrap();
  let (mut session, _) = sync.into_parts();
  assert_eq!(
    session.poll_outcome().unwrap().disposition(),
    WsGatewayDisposition::Unknown
  );
  assert!(session.poll_outcome().is_none());

  let connector = Connector::new(WriteMode::Succeed, vec![]);
  let mut asynchronous = block_on(AsyncGatewayWsClient::connect(&connector, &options())).unwrap();
  block_on(asynchronous.send_execute(execute(7))).unwrap();
  let (mut session, _) = asynchronous.into_parts();
  assert_eq!(
    session.poll_outcome().unwrap().disposition(),
    WsGatewayDisposition::Unknown
  );
  assert!(session.poll_outcome().is_none());
}

#[test]
fn failed_and_cancelled_subscription_writes_rebuild_desired_streams() {
  let options = WsClientOptions::mainnet()
    .with_subscription_config(WsSubscriptionConfig::new().with_require_permessage_deflate(false));
  let stream = WsSubaccountStream::new(Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT));
  let fill = WsStreamSpec::Fill(stream);
  let position = WsStreamSpec::PositionChange(stream);
  let codec = DefaultJsonCodec::default();

  let failing = Connector::new(WriteMode::FailFirst, vec![]);
  let mut sync = SyncWsClient::connect(&failing, &options).unwrap();
  sync.session_mut().subscribe(fill, &codec).unwrap();
  assert!(sync.subscribe(position).unwrap_err().is_transport());
  assert_eq!(failing.attempts().len(), 1);
  let (session, _) = sync.into_parts();
  let reconnect = Connector::new(WriteMode::Succeed, vec![]);
  let sync = SyncWsClient::connect_with_session(&reconnect, session, &options).unwrap();
  assert_eq!(reconnect.attempts().len(), 2);
  assert_eq!(sync.session().desired_subscriptions(), &[fill, position]);

  let pending = Connector::new(WriteMode::PendingFirst, vec![]);
  let mut asynchronous = block_on(AsyncWsClient::connect(&pending, &options)).unwrap();
  asynchronous.session_mut().subscribe(fill, &codec).unwrap();
  let mut send = Box::pin(asynchronous.subscribe(position));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(matches!(send.as_mut().poll(&mut cx), Poll::Pending));
  drop(send);
  assert!(!asynchronous.session().is_connected());
  assert_eq!(pending.attempts().len(), 1);
  let (session, _) = asynchronous.into_parts();
  let reconnect = Connector::new(WriteMode::Succeed, vec![]);
  let asynchronous = block_on(AsyncWsClient::connect_with_session(
    &reconnect, session, &options,
  ))
  .unwrap();
  assert_eq!(reconnect.attempts().len(), 2);
  assert_eq!(
    asynchronous.session().desired_subscriptions(),
    &[fill, position]
  );
}

#[test]
fn raw_driver_answers_keep_out_of_order_ids_and_malformed_bytes() {
  let frames = vec![
    Ok(Some(WsFrame::Text(r#"{"status":"success","id":99}"#.to_owned()))),
    Ok(Some(WsFrame::Text(r#"{"status":"failure","id":8,"request_type":"execute_cancel_product_orders","error":"rejected"}"#.to_owned()))),
    Ok(Some(WsFrame::Text(r#"{"status":"success","id":7,"request_type":"execute_place_order","data":{"digest":"0x1111111111111111111111111111111111111111111111111111111111111111"}}"#.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff, 0x00]))),
  ];
  let connector = Connector::new(WriteMode::Succeed, frames.clone());
  let mut sync = SyncGatewayWsClient::connect(&connector, &options()).unwrap();
  sync.send_execute(execute(7)).unwrap();
  sync.send_execute(cancel(8)).unwrap();
  assert!(
    sync
      .next_response::<nadocurl::types::Empty>(None)
      .unwrap_err()
      .is_raw_response_required()
  );
  assert!(
    sync
      .next_raw_response(None)
      .unwrap()
      .unwrap()
      .request()
      .is_none()
  );
  assert_eq!(sync.session().in_flight_count(), 2);
  let reply = sync.next_raw_response(None).unwrap().unwrap();
  assert_eq!(reply.request().unwrap().caller_ids(), &[Some(8)]);
  assert!(
    reply
      .decode::<nadocurl::types::Empty, _>(&DefaultJsonCodec::default())
      .unwrap()
      .is_failure()
  );
  let reply = sync.next_raw_response(None).unwrap().unwrap();
  assert_eq!(reply.request().unwrap().caller_ids(), &[Some(7)]);
  let malformed = sync.next_raw_response(None).unwrap().unwrap();
  assert_eq!(malformed.raw(), &[0xff, 0x00]);
  assert!(malformed.request().is_none());
  assert_eq!(sync.session().in_flight_count(), 0);

  let connector = Connector::new(WriteMode::Succeed, frames);
  let mut asynchronous = block_on(AsyncGatewayWsClient::connect(&connector, &options())).unwrap();
  block_on(asynchronous.send_execute(execute(7))).unwrap();
  block_on(asynchronous.send_execute(cancel(8))).unwrap();
  assert!(
    block_on(asynchronous.next_response::<nadocurl::types::Empty>())
      .unwrap_err()
      .is_raw_response_required()
  );
  assert!(
    block_on(asynchronous.next_raw_response())
      .unwrap()
      .request()
      .is_none()
  );
  assert_eq!(asynchronous.session().in_flight_count(), 2);
  let reply = block_on(asynchronous.next_raw_response()).unwrap();
  assert_eq!(reply.request().unwrap().caller_ids(), &[Some(8)]);
  assert!(
    reply
      .decode::<nadocurl::types::Empty, _>(&DefaultJsonCodec::default())
      .unwrap()
      .is_failure()
  );
  let reply = block_on(asynchronous.next_raw_response()).unwrap();
  assert_eq!(reply.request().unwrap().caller_ids(), &[Some(7)]);
  let malformed = block_on(asynchronous.next_raw_response()).unwrap();
  assert_eq!(malformed.raw(), &[0xff, 0x00]);
  assert!(malformed.request().is_none());
  assert_eq!(asynchronous.session().in_flight_count(), 0);
}
