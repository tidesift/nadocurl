#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  SerdeJson, WsSessionEvent, WsSubscriptionConfig, WsSubscriptionSession, types::ws::WsEvent,
};

#[test]
fn subscription_session_delivers_exact_order_update_fields() {
  let mut session = WsSubscriptionSession::new(WsSubscriptionConfig::default());
  session.on_connected(0, true, &SerdeJson).unwrap();
  assert!(matches!(
    session.poll_event(),
    Some(WsSessionEvent::Connected)
  ));
  session
    .on_text_frame(
      1,
      r#"{"timestamp":"1695081920633151000","product_id":1,"digest":"0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","amount":"82000000000000000","reason":"filled","filled_qty":"18000000000000000","filled_price":"25000000000000000000000","id":100,"type":"order_update"}"#,
      &SerdeJson,
    )
    .unwrap();
  let Some(WsSessionEvent::Push(event)) = session.poll_event() else {
    panic!("expected pushed order update");
  };
  let WsEvent::OrderUpdate(update) = *event else {
    panic!("expected order update");
  };
  assert_eq!(update.id(), Some(100));
  assert_eq!(update.amount().raw(), 82_000_000_000_000_000);
  assert_eq!(update.filled_qty().unwrap().raw(), 18_000_000_000_000_000);
  assert_eq!(
    update.filled_price().unwrap().raw(),
    25_000_000_000_000_000_000_000
  );
}
