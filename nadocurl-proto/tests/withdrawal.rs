#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use nadocurl_proto::{
  EncodedBody, HttpOperation, JsonCodec, SerdeJson,
  http::execute::{WithdrawCollateralOp, WithdrawCollateralV2Op},
  types::{
    ProductId, SignatureHex, Subaccount, U128X18,
    gateway::{
      GatewayExecute, WithdrawCollateral, WithdrawCollateralExecute, WithdrawCollateralV2,
      WithdrawCollateralV2Execute,
    },
    ws::WsGatewayRequest,
  },
};

fn signature() -> SignatureHex {
  SignatureHex::from_static("0x11")
}

fn assert_amount(body: &EncodedBody, expected: &str) {
  let EncodedBody::Json(bytes) = body else {
    panic!("withdrawal should have a JSON body");
  };
  let text = core::str::from_utf8(bytes).unwrap();
  assert!(
    text.contains(&format!("\"amount\":\"{expected}\"")),
    "{text}"
  );
}

#[test]
fn raw_withdrawal_amounts_reach_http_and_websocket() {
  let codec = SerdeJson;
  for (product, raw, expected) in [
    (0, 1_000_000, "1000000"),
    (3, 1_000_000_000_000_000_000, "1000000000000000000"),
    (0, 1, "1"),
  ] {
    let amount = U128X18::from_raw(raw);
    let v1 = WithdrawCollateralExecute::new(
      WithdrawCollateral::new(Subaccount::ZERO, ProductId::new(product), amount, 1),
      signature(),
    );
    let v2 = WithdrawCollateralV2Execute::new(
      WithdrawCollateralV2::new(Subaccount::ZERO, ProductId::new(product), amount, 1),
      signature(),
    );
    assert_amount(
      WithdrawCollateralOp::new(v1.clone())
        .encode(&codec)
        .unwrap()
        .body(),
      expected,
    );
    assert_amount(
      WithdrawCollateralV2Op::new(v2.clone())
        .encode(&codec)
        .unwrap()
        .body(),
      expected,
    );

    for execute in [
      GatewayExecute::WithdrawCollateral(v1),
      GatewayExecute::WithdrawCollateralV2(v2),
    ] {
      let bytes = codec
        .encode_vec(&WsGatewayRequest::execute(execute))
        .unwrap();
      let text = core::str::from_utf8(&bytes).unwrap();
      assert!(
        text.contains(&format!("\"amount\":\"{expected}\"")),
        "{text}"
      );
    }
  }
}

#[test]
fn withdrawal_without_spot_leverage_has_weight_twenty() {
  let tx = WithdrawCollateral::new(Subaccount::ZERO, ProductId::QUOTE, U128X18::from_raw(1), 1);
  let execute = WithdrawCollateralExecute::new(tx, signature()).with_spot_leverage(false);
  assert_eq!(
    WithdrawCollateralOp::new(execute)
      .encode(&SerdeJson)
      .unwrap()
      .weight(),
    20
  );
}

#[test]
fn withdrawal_v2_with_default_spot_leverage_has_weight_ten() {
  let tx = WithdrawCollateralV2::new(Subaccount::ZERO, ProductId::QUOTE, U128X18::from_raw(1), 1);
  let execute = WithdrawCollateralV2Execute::new(tx, signature());
  assert_eq!(
    WithdrawCollateralV2Op::new(execute)
      .encode(&SerdeJson)
      .unwrap()
      .weight(),
    10
  );
}
