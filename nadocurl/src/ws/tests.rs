use core::{
  future::{Future, pending, poll_fn},
  task::{Context, Poll, Waker},
};
use std::{
  collections::VecDeque,
  sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
  },
};

use super::*;
use nadocurl_proto::WsGatewayDisposition;
use nadocurl_types::{
  Empty, EvmAddress, I128X18, OrderAppendix, OrderNonce, ProductId, Subaccount, TimestampSec,
  gateway::execute::{Order, PlaceOrderExecute},
};
use tidecurl_transport::BoxWsFuture;

const SIGNATURE: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

#[derive(Debug, Default)]
struct State {
  sent: Vec<WsFrame>,
  inbound: VecDeque<WsFrame>,
  read_timeouts: Vec<Option<Duration>>,
  pending_ping: bool,
}

#[derive(Debug)]
struct SilentTransport(Arc<Mutex<State>>);

impl AsyncWsTransport for SilentTransport {
  type Error = std::io::Error;

  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let state = self.0.clone();
    Box::pin(async move {
      let should_wait = {
        let mut state = state.lock().unwrap();
        let should_wait = state.pending_ping && matches!(frame, WsFrame::Ping(_));
        state.sent.push(frame);
        should_wait
      };
      if should_wait { pending().await } else { Ok(()) }
    })
  }

  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
    let state = self.0.clone();
    Box::pin(poll_fn(move |_| {
      match state.lock().unwrap().inbound.pop_front() {
        Some(frame) => Poll::Ready(Ok(Some(frame))),
        None => Poll::Pending,
      }
    }))
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    Box::pin(async { Ok(()) })
  }
}

impl SyncWsTransport for SilentTransport {
  type Error = std::io::Error;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    self.0.lock().unwrap().sent.push(frame);
    Ok(())
  }

  fn read_frame(&mut self, timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    self.0.lock().unwrap().read_timeouts.push(timeout);
    Ok(None)
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    Ok(())
  }
}

fn clock(now: Arc<AtomicU64>) -> HeartbeatClock {
  let mut clock = HeartbeatClock::new(10_000, 5_000);
  clock.test_now_ms = Some(now);
  clock
}

fn subscription_client(
  now: Arc<AtomicU64>,
  state: Arc<Mutex<State>>,
) -> AsyncWsClient<SilentTransport> {
  let heartbeat = WsSubscriptionConfig::new()
    .heartbeat()
    .with_ping_interval_ms(10_000)
    .with_pong_timeout_ms(5_000);
  let config = WsSubscriptionConfig::new()
    .with_heartbeat(heartbeat)
    .with_require_permessage_deflate(false);
  let mut session = WsSubscriptionSession::new(config);
  session
    .on_connected(0, false, &DefaultJsonCodec::default())
    .unwrap();
  assert_eq!(session.poll_event(), Some(WsSessionEvent::Connected));
  AsyncWsClient {
    endpoints: Endpoints::mainnet(),
    session,
    transport: SilentTransport(state),
    clock: clock(now),
  }
}

fn gateway_client(
  now: Arc<AtomicU64>,
  state: Arc<Mutex<State>>,
) -> AsyncGatewayWsClient<SilentTransport> {
  let heartbeat = WsGatewayConfig::new()
    .heartbeat()
    .with_ping_interval_ms(10_000)
    .with_pong_timeout_ms(5_000);
  let mut session = WsGatewaySession::new(WsGatewayConfig::new().with_heartbeat(heartbeat));
  session.on_connected(0);
  let order = Order::new(
    Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
    I128X18::ONE,
    I128X18::ONE,
    TimestampSec::new(4_294_967_295),
    OrderNonce::new(1),
    OrderAppendix::DEFAULT_V1,
  );
  let request = GatewayExecute::PlaceOrder(Box::new(
    PlaceOrderExecute::new(
      ProductId::new(2),
      order,
      SignatureHex::from_static(SIGNATURE),
    )
    .with_id(7),
  ));
  session
    .send_execute(request, &DefaultJsonCodec::default())
    .unwrap();
  assert!(session.poll_outbound().unwrap().is_send_text());
  AsyncGatewayWsClient {
    endpoints: Endpoints::mainnet(),
    session,
    transport: SilentTransport(state),
    clock: clock(now),
  }
}

#[test]
fn silent_subscription_read_sends_ping_then_times_out() {
  let now = Arc::new(AtomicU64::new(0));
  let state = Arc::new(Mutex::new(State::default()));
  let mut client = subscription_client(now.clone(), state.clone());
  let mut next = Box::pin(client.next_event());
  let mut cx = Context::from_waker(Waker::noop());
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  now.store(10_000, Ordering::SeqCst);
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  assert_eq!(state.lock().unwrap().sent, vec![WsFrame::Ping(vec![])]);
  now.store(15_000, Ordering::SeqCst);
  assert!(
    matches!(next.as_mut().poll(&mut cx), Poll::Ready(Err(error)) if error.is_heartbeat_timeout())
  );
  drop(next);
  assert!(!client.session().is_connected());
}

#[test]
fn silent_gateway_read_settles_written_order_on_timeout() {
  let now = Arc::new(AtomicU64::new(0));
  let state = Arc::new(Mutex::new(State::default()));
  let mut client = gateway_client(now.clone(), state.clone());
  let mut next = Box::pin(client.next_response::<Empty>());
  let mut cx = Context::from_waker(Waker::noop());
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  now.store(10_000, Ordering::SeqCst);
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  assert_eq!(state.lock().unwrap().sent, vec![WsFrame::Ping(vec![])]);
  now.store(15_000, Ordering::SeqCst);
  assert!(
    matches!(next.as_mut().poll(&mut cx), Poll::Ready(Err(error)) if error.is_heartbeat_timeout())
  );
  drop(next);
  let outcome = client.session_mut().poll_outcome().unwrap();
  assert_eq!(outcome.request().caller_ids(), &[Some(7)]);
  assert_eq!(outcome.disposition(), WsGatewayDisposition::Unknown);
  assert!(client.session_mut().poll_outcome().is_none());
}

#[test]
fn pong_resets_subscription_and_gateway_deadlines() {
  let now = Arc::new(AtomicU64::new(0));
  let state = Arc::new(Mutex::new(State::default()));
  let mut subscription = subscription_client(now.clone(), state.clone());
  let mut next = Box::pin(subscription.next_event());
  let mut cx = Context::from_waker(Waker::noop());
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  now.store(10_000, Ordering::SeqCst);
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  now.store(10_001, Ordering::SeqCst);
  state.lock().unwrap().inbound.extend([
    WsFrame::Pong(vec![]),
    WsFrame::Text(r#"{"result":null,"id":99}"#.to_owned()),
  ]);
  assert!(matches!(
    next.as_mut().poll(&mut cx),
    Poll::Ready(Ok(WsSessionEvent::Ack(_)))
  ));
  drop(next);
  now.store(15_000, Ordering::SeqCst);
  let mut next = Box::pin(subscription.next_event());
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  drop(next);

  let now = Arc::new(AtomicU64::new(0));
  let state = Arc::new(Mutex::new(State::default()));
  let mut gateway = gateway_client(now.clone(), state.clone());
  let mut next = Box::pin(gateway.next_response::<Empty>());
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  now.store(10_000, Ordering::SeqCst);
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  now.store(10_001, Ordering::SeqCst);
  state.lock().unwrap().inbound.extend([
    WsFrame::Pong(vec![]),
    WsFrame::Text(r#"{"status":"failure","id":7,"error":"rejected"}"#.to_owned()),
  ]);
  assert!(
    matches!(next.as_mut().poll(&mut cx), Poll::Ready(Ok(response)) if response.is_failure())
  );
  drop(next);
  now.store(15_000, Ordering::SeqCst);
  let mut next = Box::pin(gateway.next_response::<Empty>());
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
}

#[test]
fn pending_ping_write_times_out_and_settles_queued_orders() {
  let now = Arc::new(AtomicU64::new(10_000));
  let state = Arc::new(Mutex::new(State {
    pending_ping: true,
    ..State::default()
  }));
  let mut client = gateway_client(now.clone(), state.clone());
  client.session_mut().on_tick(10_000);
  let tx = Order::new(
    Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT),
    I128X18::ONE,
    I128X18::ONE,
    TimestampSec::new(4_294_967_295),
    OrderNonce::new(2),
    OrderAppendix::DEFAULT_V1,
  );
  let second = GatewayExecute::PlaceOrder(Box::new(
    PlaceOrderExecute::new(ProductId::new(2), tx, SignatureHex::from_static(SIGNATURE)).with_id(8),
  ));
  client
    .session_mut()
    .send_execute(second, &DefaultJsonCodec::default())
    .unwrap();
  let mut next = Box::pin(client.next_raw_response());
  let mut cx = Context::from_waker(Waker::noop());
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  assert_eq!(state.lock().unwrap().sent, vec![WsFrame::Ping(vec![])]);
  now.store(15_000, Ordering::SeqCst);
  assert!(
    matches!(next.as_mut().poll(&mut cx), Poll::Ready(Err(error)) if error.is_heartbeat_timeout())
  );
  drop(next);
  let first = client.session_mut().poll_outcome().unwrap();
  let second = client.session_mut().poll_outcome().unwrap();
  assert_eq!(
    (first.request().caller_ids(), first.disposition()),
    (&[Some(7)][..], WsGatewayDisposition::Unknown)
  );
  assert_eq!(
    (second.request().caller_ids(), second.disposition()),
    (&[Some(8)][..], WsGatewayDisposition::NotSent)
  );
  assert!(client.session_mut().poll_outcome().is_none());
  assert_eq!(state.lock().unwrap().sent.len(), 1);

  let now = Arc::new(AtomicU64::new(10_000));
  let state = Arc::new(Mutex::new(State {
    pending_ping: true,
    ..State::default()
  }));
  let mut client = subscription_client(now.clone(), state.clone());
  client.session_mut().on_tick(10_000);
  let mut next = Box::pin(client.next_event());
  assert!(matches!(next.as_mut().poll(&mut cx), Poll::Pending));
  now.store(15_000, Ordering::SeqCst);
  assert!(
    matches!(next.as_mut().poll(&mut cx), Poll::Ready(Err(error)) if error.is_heartbeat_timeout())
  );
  drop(next);
  assert!(!client.session().is_connected());
  assert_eq!(state.lock().unwrap().sent, vec![WsFrame::Ping(vec![])]);
}

#[test]
fn sync_reads_never_pass_a_zero_timeout() {
  let now = Arc::new(AtomicU64::new(0));
  let state = Arc::new(Mutex::new(State::default()));
  let AsyncWsClient {
    endpoints,
    session,
    transport,
    clock,
  } = subscription_client(now.clone(), state.clone());
  let mut subscription = SyncWsClient {
    endpoints,
    session,
    transport,
    clock,
  };
  assert!(
    subscription
      .next_event(Some(Duration::ZERO))
      .unwrap()
      .is_none()
  );
  assert!(state.lock().unwrap().read_timeouts.is_empty());
  now.store(10_000, Ordering::SeqCst);
  assert!(subscription.next_event(None).unwrap().is_none());
  let state = state.lock().unwrap();
  assert_eq!(state.sent, vec![WsFrame::Ping(vec![])]);
  assert!(
    state
      .read_timeouts
      .iter()
      .all(|timeout| timeout.is_some_and(|timeout| !timeout.is_zero()))
  );
  drop(state);

  let now = Arc::new(AtomicU64::new(0));
  let state = Arc::new(Mutex::new(State::default()));
  let AsyncGatewayWsClient {
    endpoints,
    session,
    transport,
    clock,
  } = gateway_client(now.clone(), state.clone());
  let mut gateway = SyncGatewayWsClient {
    endpoints,
    session,
    transport,
    clock,
  };
  assert!(
    gateway
      .next_raw_response(Some(Duration::ZERO))
      .unwrap()
      .is_none()
  );
  assert!(state.lock().unwrap().read_timeouts.is_empty());
  now.store(10_000, Ordering::SeqCst);
  assert!(gateway.next_raw_response(None).unwrap().is_none());
  let state = state.lock().unwrap();
  assert_eq!(state.sent, vec![WsFrame::Ping(vec![])]);
  assert!(
    state
      .read_timeouts
      .iter()
      .all(|timeout| timeout.is_some_and(|timeout| !timeout.is_zero()))
  );
}
