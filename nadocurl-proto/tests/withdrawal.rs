#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use std::cell::RefCell;

use nadocurl_proto::{
  EncodedBody, HttpOperation, JsonCodec, NadoSignPayload, NadoSignRequest, NadoSigner, SerdeJson,
  SigningError,
  http::execute::{WithdrawCollateralOp, WithdrawCollateralV2Op},
  sign_withdraw_collateral, sign_withdraw_collateral_v2,
  types::{
    ChainId, EvmAddress, ProductId, SignatureHex, Subaccount,
    gateway::{
      GatewayExecute, TokenAmount, WithdrawCollateral, WithdrawCollateralExecute,
      WithdrawCollateralV2, WithdrawCollateralV2Execute,
    },
    ws::WsGatewayRequest,
  },
};

fn signature() -> SignatureHex {
  SignatureHex::from_static("0x11")
}

#[derive(Default)]
struct RecordingSigner {
  requests: RefCell<Vec<NadoSignRequest>>,
}

impl NadoSigner for RecordingSigner {
  fn signer_address(&self) -> EvmAddress {
    EvmAddress::ZERO
  }

  fn sign(&self, request: &NadoSignRequest) -> Result<SignatureHex, SigningError> {
    self.requests.borrow_mut().push(request.clone());
    Ok(signature())
  }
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
fn raw_withdrawal_amounts_reach_signer_http_and_websocket() {
  let codec = SerdeJson;
  for (product, raw, expected) in [
    (0, 1_000_000, "1000000"),
    (3, 1_000_000_000_000_000_000, "1000000000000000000"),
    (0, 1, "1"),
    (0, u128::MAX, "340282366920938463463374607431768211455"),
  ] {
    let signer = RecordingSigner::default();
    let amount = TokenAmount::from_raw(raw);
    let v1_tx = WithdrawCollateral::new(Subaccount::ZERO, ProductId::new(product), amount, 1);
    let v2_tx = WithdrawCollateralV2::new(
      Subaccount::ZERO,
      ProductId::new(product),
      amount,
      1,
      EvmAddress::ZERO,
    );
    let v1 =
      sign_withdraw_collateral(&signer, ChainId::INK_MAINNET, EvmAddress::ZERO, v1_tx).unwrap();
    let v2 =
      sign_withdraw_collateral_v2(&signer, ChainId::INK_MAINNET, EvmAddress::ZERO, v2_tx).unwrap();

    let requests = signer.requests.borrow();
    assert_eq!(requests.len(), 2);
    let NadoSignPayload::WithdrawCollateral(recorded_v1) = requests[0].payload() else {
      panic!("expected withdrawal signing payload");
    };
    let NadoSignPayload::WithdrawCollateralV2(recorded_v2) = requests[1].payload() else {
      panic!("expected withdrawal v2 signing payload");
    };
    assert_eq!(
      (recorded_v1.product_id(), recorded_v1.amount().raw()),
      (ProductId::new(product), raw)
    );
    assert_eq!(
      (recorded_v2.product_id(), recorded_v2.amount().raw()),
      (ProductId::new(product), raw)
    );

    let http_v1 = WithdrawCollateralOp::new(v1.clone())
      .encode(&codec)
      .unwrap();
    let http_v2 = WithdrawCollateralV2Op::new(v2.clone())
      .encode(&codec)
      .unwrap();
    assert_amount(http_v1.body(), expected);
    assert_amount(http_v2.body(), expected);
    for (body, execute) in [
      (http_v1.body(), GatewayExecute::WithdrawCollateral(v1)),
      (http_v2.body(), GatewayExecute::WithdrawCollateralV2(v2)),
    ] {
      let EncodedBody::Json(bytes) = body else {
        panic!("withdrawal should have a JSON body");
      };
      assert_eq!(
        codec.decode_slice::<GatewayExecute>(bytes).unwrap(),
        execute
      );
      let frame = WsGatewayRequest::execute(execute);
      let bytes = codec.encode_vec(&frame).unwrap();
      let text = core::str::from_utf8(&bytes).unwrap();
      assert!(
        text.contains(&format!("\"amount\":\"{expected}\"")),
        "{text}"
      );
      assert_eq!(
        codec.decode_slice::<WsGatewayRequest>(&bytes).unwrap(),
        frame
      );
    }
  }
}

#[test]
fn withdrawal_without_spot_leverage_has_weight_twenty() {
  let tx = WithdrawCollateral::new(
    Subaccount::ZERO,
    ProductId::QUOTE,
    TokenAmount::from_raw(1),
    1,
  );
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
  let tx = WithdrawCollateralV2::new(
    Subaccount::ZERO,
    ProductId::QUOTE,
    TokenAmount::from_raw(1),
    1,
    EvmAddress::ZERO,
  );
  let execute = WithdrawCollateralV2Execute::new(tx, signature());
  assert_eq!(
    WithdrawCollateralV2Op::new(execute)
      .encode(&SerdeJson)
      .unwrap()
      .weight(),
    10
  );
}

#[test]
fn both_withdrawal_weights_follow_spot_leverage() {
  for (leverage, expected) in [(None, 10), (Some(true), 10), (Some(false), 20)] {
    let tx1 = WithdrawCollateral::new(
      Subaccount::ZERO,
      ProductId::QUOTE,
      TokenAmount::from_raw(1),
      1,
    );
    let tx2 = WithdrawCollateralV2::new(
      Subaccount::ZERO,
      ProductId::QUOTE,
      TokenAmount::from_raw(1),
      1,
      EvmAddress::ZERO,
    );
    let mut v1 = WithdrawCollateralExecute::new(tx1, signature());
    let mut v2 = WithdrawCollateralV2Execute::new(tx2, signature());
    if let Some(value) = leverage {
      v1 = v1.with_spot_leverage(value);
      v2 = v2.with_spot_leverage(value);
    }
    assert_eq!(
      WithdrawCollateralOp::new(v1)
        .encode(&SerdeJson)
        .unwrap()
        .weight(),
      expected
    );
    assert_eq!(
      WithdrawCollateralV2Op::new(v2)
        .encode(&SerdeJson)
        .unwrap()
        .weight(),
      expected
    );
  }
}

#[test]
fn zero_withdrawals_are_rejected_before_signing_or_http_encoding() {
  let signer = RecordingSigner::default();
  let zero = TokenAmount::from_raw(0);
  assert!(zero.is_zero());
  let v1 = WithdrawCollateral::new(Subaccount::ZERO, ProductId::QUOTE, zero, 1);
  let v2 = WithdrawCollateralV2::new(
    Subaccount::ZERO,
    ProductId::QUOTE,
    zero,
    1,
    EvmAddress::ZERO,
  );
  assert!(sign_withdraw_collateral(&signer, ChainId::INK_MAINNET, EvmAddress::ZERO, v1).is_err());
  assert!(
    sign_withdraw_collateral_v2(&signer, ChainId::INK_MAINNET, EvmAddress::ZERO, v2).is_err()
  );
  assert!(signer.requests.borrow().is_empty());
  assert!(
    WithdrawCollateralOp::new(WithdrawCollateralExecute::new(v1, signature()))
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    WithdrawCollateralV2Op::new(WithdrawCollateralV2Execute::new(v2, signature()))
      .encode(&SerdeJson)
      .is_err()
  );
}

#[test]
fn token_amount_accepts_only_u128_integer_strings() {
  let codec = SerdeJson;
  let max = TokenAmount::from_raw(u128::MAX);
  assert!(!max.is_zero());
  assert_eq!(max.raw(), u128::MAX);
  assert_eq!(
    codec.encode_vec(&max).unwrap().as_slice(),
    br#""340282366920938463463374607431768211455""#
  );
  assert_eq!(
    codec
      .decode_slice::<TokenAmount>(br#""340282366920938463463374607431768211455""#)
      .unwrap(),
    max
  );
  assert_eq!(
    codec.decode_slice::<TokenAmount>(br#""0""#).unwrap(),
    TokenAmount::from_raw(0)
  );
  for invalid in [
    r#""340282366920938463463374607431768211456""#,
    r#""1.0""#,
    r#""-1""#,
    r#""1e3""#,
    r#""""#,
    "1",
    "null",
  ] {
    assert!(
      codec
        .decode_slice::<TokenAmount>(invalid.as_bytes())
        .is_err(),
      "{invalid}"
    );
  }
}
