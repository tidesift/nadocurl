#![cfg(any(feature = "std", feature = "alloc"))]

use nadocurl_types::{
  Subaccount, WsStreamType,
  ws::{WsStreamSpec, WsSubaccountStream},
};

#[test]
fn only_order_update_requires_authentication() {
  let subaccount = WsSubaccountStream::new(Subaccount::ZERO);
  for (spec, expected) in [
    (WsStreamSpec::Fill(subaccount), false),
    (WsStreamSpec::PositionChange(subaccount), false),
    (WsStreamSpec::OrderUpdate(subaccount), true),
  ] {
    assert_eq!(spec.requires_auth(), expected);
    assert_eq!(spec.stream_type().requires_auth(), expected);
  }
  assert!(!WsStreamType::BestBidOffer.requires_auth());
}

#[cfg(feature = "serde")]
mod wire {
  use nadocurl_types::{
    I128X18, ProductId,
    ws::{WsEvent, WsMessage},
  };

  const SUB: &str = "0x111111111111111111111111111111111111111164656661756c740000000000";
  const DIGEST: &str = "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

  fn event_and_message(raw: &str) -> WsEvent {
    let event: WsEvent = serde_json::from_str(raw).unwrap();
    let message: WsMessage = serde_json::from_str(raw).unwrap();
    match message {
      WsMessage::Event(decoded) => assert_eq!(*decoded, event),
      _ => panic!("expected a push event"),
    }
    event
  }

  fn type_first_and_last(kind: &str, body: &str) -> [String; 2] {
    [
      format!(r#"{{"type":"{kind}",{body}}}"#),
      format!(r#"{{{body},"type":"{kind}"}}"#),
    ]
  }

  #[test]
  fn order_update_and_fill_retain_ids_and_execution_details() {
    let body = format!(
      r#""timestamp":"1695081920633151000","product_id":1,"digest":"{DIGEST}","amount":"82000000000000000","reason":"filled","filled_qty":"18000000000000000","filled_price":"25000000000000000000000","id":100"#
    );
    for raw in type_first_and_last("order_update", &body) {
      let WsEvent::OrderUpdate(event) = event_and_message(&raw) else {
        panic!("expected order update");
      };
      assert_eq!(event.id(), Some(100));
      assert_eq!(event.amount().raw(), 82_000_000_000_000_000);
      assert_eq!(event.filled_qty().unwrap().raw(), 18_000_000_000_000_000);
      assert_eq!(
        event.filled_price().unwrap().raw(),
        25_000_000_000_000_000_000_000
      );
    }

    let body = format!(
      r#""timestamp":"1695081920633151000","product_id":1,"digest":"{DIGEST}","amount":"0","reason":"placed""#
    );
    let WsEvent::OrderUpdate(placed) =
      event_and_message(&type_first_and_last("order_update", &body)[0])
    else {
      panic!("expected order update");
    };
    assert_eq!(placed.id(), None);
    assert_eq!(placed.filled_qty(), None);
    assert_eq!(placed.filled_price(), None);
    assert_eq!(placed.amount(), I128X18::ZERO);

    let body = format!(
      r#""timestamp":"1695081920633151000","product_id":1,"subaccount":"{SUB}","order_digest":"{DIGEST}","filled_qty":"18000000000000000","remaining_qty":"82000000000000000","original_qty":"100000000000000000","price":"25000000000000000000000","is_taker":true,"is_bid":true,"submission_idx":100,"id":100"#
    );
    for raw in type_first_and_last("fill", &body) {
      let WsEvent::Fill(fill) = event_and_message(&raw) else {
        panic!("expected fill");
      };
      assert_eq!(fill.id(), Some(100));
      assert_eq!(fill.submission_idx(), Some(100));
      assert_eq!(fill.filled_qty().raw(), 18_000_000_000_000_000);
    }

    let zero = body.replace(
      "\"submission_idx\":100,\"id\":100",
      "\"submission_idx\":0,\"id\":0",
    );
    let WsEvent::Fill(fill) = event_and_message(&type_first_and_last("fill", &zero)[0]) else {
      panic!("expected fill");
    };
    assert_eq!(fill.id(), Some(0));
    assert_eq!(fill.submission_idx(), Some(0));
  }

  #[test]
  fn position_and_liquidation_keep_all_wire_values() {
    let body = format!(
      r#""timestamp":"1695081920633151000","product_id":1,"subaccount":"{SUB}","isolated":false,"amount":"51007390115411548","v_quote_amount":"-1275000000000000000000","reason":"match_orders""#
    );
    for raw in type_first_and_last("position_change", &body) {
      let WsEvent::PositionChange(position) = event_and_message(&raw) else {
        panic!("expected position change");
      };
      let quote = Some(I128X18::from_raw(-1_275_000_000_000_000_000_000));
      assert_eq!(position.v_quote_amount(), quote);
      assert_eq!(position.v_quote_balance(), quote);
    }

    for ids in ["[1]", "[1,2]"] {
      let body = format!(
        r#""timestamp":"1695081920633151000","product_ids":{ids},"liquidator":"{SUB}","liquidatee":"{SUB}","amount":"1000000000000000000","price":"25000000000000000000000""#
      );
      for raw in type_first_and_last("liquidation", &body) {
        let WsEvent::Liquidation(liquidation) = event_and_message(&raw) else {
          panic!("expected liquidation");
        };
        assert_eq!(liquidation.product_ids()[0], ProductId::new(1));
        assert_eq!(
          liquidation.product_ids().len(),
          if ids == "[1]" { 1 } else { 2 }
        );
        if ids == "[1,2]" {
          assert_eq!(liquidation.product_ids()[1], ProductId::new(2));
        }
        assert_eq!(
          liquidation.price_x18().raw(),
          25_000_000_000_000_000_000_000
        );
        assert_eq!(liquidation.price(), liquidation.price_x18());
      }
    }
  }

  #[test]
  fn candle_timestamp_round_trips_without_unit_conversion() {
    let body = r#""timestamp":"1695081900000","product_id":1,"granularity":60,"open_x18":"1","high_x18":"2","low_x18":"1","close_x18":"2","volume":"3""#;
    for raw in type_first_and_last("latest_candlestick", body) {
      let event = event_and_message(&raw);
      let encoded = serde_json::to_value(&event).unwrap();
      assert_eq!(encoded["timestamp"], "1695081900000");
      let WsEvent::LatestCandlestick(candle) = event else {
        panic!("expected candlestick");
      };
      assert_eq!(candle.timestamp(), 1_695_081_900_000);
    }
  }
}
