#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  DefaultJsonCodec, WsOutbound, WsSubscriptionConfig, WsSubscriptionSession,
  types::{
    EvmAddress, SignatureHex, Subaccount, TimestampMs,
    ws::{StreamAuthenticationTx, WsStreamSpec, WsSubaccountStream},
  },
};

const SIGNATURE: &str = "0x112233445566778899001122334455667788990011223344556677889900112233445566778899001122334455667788990011223344556677889900112233441b";

fn next_text(session: &mut WsSubscriptionSession) -> String {
  match session.poll_outbound() {
    Some(WsOutbound::SendText(text)) => text.as_str().to_owned(),
    other => panic!("expected text frame, got {other:?}"),
  }
}

#[test]
fn reconnect_rebuilds_public_subscriptions_and_authenticates_only_order_updates() {
  let codec = DefaultJsonCodec::default();
  let sub = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);
  let stream = WsSubaccountStream::new(sub);
  let fill = WsStreamSpec::Fill(stream);
  let position = WsStreamSpec::PositionChange(stream);
  let order = WsStreamSpec::OrderUpdate(stream);
  let mut session =
    WsSubscriptionSession::new(WsSubscriptionConfig::new().with_require_permessage_deflate(false));

  for spec in [fill, position, order] {
    assert_eq!(session.subscribe(spec, &codec).unwrap(), None);
  }
  session.on_connected(0, false, &codec).unwrap();
  assert!(next_text(&mut session).contains("\"fill\""));
  // One public frame is still queued when the socket is lost.
  session.on_disconnected();
  assert!(session.poll_outbound().is_none());
  session.on_connected(1, false, &codec).unwrap();
  assert!(next_text(&mut session).contains("\"fill\""));
  assert!(next_text(&mut session).contains("\"position_change\""));
  assert!(session.poll_outbound().is_none());
  assert!(!session.is_authenticated());

  let first_auth = session
    .authenticate(
      StreamAuthenticationTx::new(sub, TimestampMs::new(100_000)),
      SignatureHex::from_static(SIGNATURE),
      &codec,
    )
    .unwrap();
  let second_auth = session
    .authenticate(
      StreamAuthenticationTx::new(sub, TimestampMs::new(100_000)),
      SignatureHex::from_static(SIGNATURE),
      &codec,
    )
    .unwrap();
  assert!(next_text(&mut session).contains("\"authenticate\""));
  assert!(next_text(&mut session).contains("\"authenticate\""));
  session
    .on_text_frame(
      2,
      &format!(r#"{{"result":null,"id":{first_auth}}}"#),
      &codec,
    )
    .unwrap();
  session
    .on_text_frame(
      3,
      &format!(r#"{{"result":null,"id":{second_auth}}}"#),
      &codec,
    )
    .unwrap();
  assert!(next_text(&mut session).contains("\"order_update\""));
  assert!(session.poll_outbound().is_none());
}

#[test]
fn fill_and_position_can_be_subscribed_on_an_unauthenticated_connection() {
  let codec = DefaultJsonCodec::default();
  let sub = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);
  let stream = WsSubaccountStream::new(sub);
  let mut session =
    WsSubscriptionSession::new(WsSubscriptionConfig::new().with_require_permessage_deflate(false));
  session.on_connected(0, false, &codec).unwrap();
  assert!(
    session
      .subscribe(WsStreamSpec::Fill(stream), &codec)
      .unwrap()
      .is_some()
  );
  assert!(
    session
      .subscribe(WsStreamSpec::PositionChange(stream), &codec)
      .unwrap()
      .is_some()
  );
  assert!(
    session
      .subscribe(WsStreamSpec::OrderUpdate(stream), &codec)
      .unwrap_err()
      .is_auth_required()
  );
  assert!(next_text(&mut session).contains("\"fill\""));
  assert!(next_text(&mut session).contains("\"position_change\""));
}

#[test]
fn heartbeat_expiry_discards_stale_subscription_commands() {
  let codec = DefaultJsonCodec::default();
  let heartbeat = WsSubscriptionConfig::new()
    .heartbeat()
    .with_ping_interval_ms(10_000)
    .with_pong_timeout_ms(5_000);
  let config = WsSubscriptionConfig::new()
    .with_heartbeat(heartbeat)
    .with_require_permessage_deflate(false);
  let mut session = WsSubscriptionSession::new(config);
  let sub = Subaccount::default_for(EvmAddress::MAINNET_ENDPOINT);
  let fill = WsStreamSpec::Fill(WsSubaccountStream::new(sub));
  session.on_connected(0, false, &codec).unwrap();
  session.on_tick(10_000);
  assert!(session.poll_outbound().unwrap().is_send_ping());
  assert!(session.subscribe(fill, &codec).unwrap().is_some());
  session.on_tick(15_000);
  assert!(!session.is_connected());
  assert!(session.poll_outbound().unwrap().is_reconnect());
  assert!(session.poll_outbound().is_none());
  session.on_connected(16_000, false, &codec).unwrap();
  assert!(next_text(&mut session).contains("\"fill\""));
  assert!(session.poll_outbound().is_none());
}
