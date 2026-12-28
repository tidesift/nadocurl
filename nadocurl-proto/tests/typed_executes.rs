#![cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]

use std::cell::RefCell;

use nadocurl_proto::{
  HttpOperation, JsonCodec, NadoSignPayload, NadoSignRequest, NadoSigner, SerdeJson, SigningError,
  http::execute::{
    AddOrderSignerOp, DeleteOrderSignerOp, TransferQuoteV2Op, WithdrawCollateralV2Op,
  },
  sign_add_order_signer, sign_delete_order_signer, sign_transfer_quote_v2,
  sign_withdraw_collateral_v2,
  types::{
    ChainId, EvmAddress, ProductId, SignatureHex, Subaccount, U128X18,
    gateway::{
      AddOrderSigner, DeleteOrderSigner, GatewayExecute, TokenAmount, TransferQuoteV2,
      WithdrawCollateralV2,
    },
    ws::WsGatewayRequest,
  },
};

const SENDER: Subaccount = Subaccount::new([0x22; 32]);
const ENDPOINT: EvmAddress = EvmAddress::new([0x66; 20]);
const CHAIN: ChainId = ChainId::INK_SEPOLIA;

#[derive(Default)]
struct Recorder(RefCell<Option<NadoSignRequest>>);

impl NadoSigner for Recorder {
  fn signer_address(&self) -> EvmAddress {
    SENDER.owner()
  }

  fn sign(&self, request: &NadoSignRequest) -> Result<SignatureHex, SigningError> {
    assert_eq!(request.domain().verifying_contract(), ENDPOINT);
    assert_eq!(request.domain().chain_id(), CHAIN);
    assert!(self.0.replace(Some(request.clone())).is_none());
    Ok(SignatureHex::from_static("0x11"))
  }
}

fn assert_wire(op: impl HttpOperation, execute: GatewayExecute, expected: &str) {
  let http = op.encode(&SerdeJson).unwrap();
  assert_eq!(http.body().as_bytes(), expected.as_bytes());
  let frame = WsGatewayRequest::execute(execute);
  assert_eq!(
    SerdeJson.encode_vec(&frame).unwrap().as_slice(),
    expected.as_bytes()
  );
  assert_eq!(
    SerdeJson
      .decode_slice::<WsGatewayRequest>(expected.as_bytes())
      .unwrap(),
    frame
  );
}

#[test]
fn withdrawal_signs_destination_and_appendix_and_attaches_the_fee_separately() {
  for (recipient, address, cap, fee_field) in [
    (
      EvmAddress::ZERO,
      "0x0000000000000000000000000000000000000000",
      None,
      "",
    ),
    (
      EvmAddress::ZERO,
      "0x0000000000000000000000000000000000000000",
      Some(U128X18::ZERO),
      r#","max_fee_x18":"0""#,
    ),
    (
      EvmAddress::new([0x55; 20]),
      "0x5555555555555555555555555555555555555555",
      Some(U128X18::from_raw(1_000_000_000_000_000)),
      r#","max_fee_x18":"1000000000000000""#,
    ),
  ] {
    let signer = Recorder::default();
    let tx = WithdrawCollateralV2::new(
      SENDER,
      ProductId::QUOTE,
      TokenAmount::from_raw(1_000_000),
      7,
      recipient,
    );
    let mut execute = sign_withdraw_collateral_v2(&signer, CHAIN, ENDPOINT, tx)
      .unwrap()
      .with_spot_leverage(false);
    if let Some(fee) = cap {
      execute = execute.with_max_fee_x18(fee);
    }
    assert_eq!(execute.max_fee_x18(), cap);
    let request = signer.0.take().unwrap();
    assert_eq!(request.primary_type().as_str(), "WithdrawCollateralV2");
    let NadoSignPayload::WithdrawCollateralV2(recorded) = request.payload() else {
      panic!("expected WithdrawCollateralV2")
    };
    assert_eq!(recorded.send_to(), recipient);
    assert_eq!(recorded.appendix(), 0);
    assert_eq!(recorded.as_ref(), execute.tx());
    let fields = format!(
      r#"{{"sender":"0x2222222222222222222222222222222222222222222222222222222222222222","productId":0,"amount":"1000000","nonce":"7","sendTo":"{address}","appendix":"0"}}"#
    );
    assert_eq!(
      SerdeJson.encode_vec(recorded.as_ref()).unwrap().as_slice(),
      fields.as_bytes()
    );
    let expected = format!(
      r#"{{"withdraw_collateral_v2":{{"tx":{fields},"signature":"0x11","spot_leverage":false{fee_field}}}}}"#
    );
    assert_wire(
      WithdrawCollateralV2Op::new(execute.clone()),
      GatewayExecute::WithdrawCollateralV2(execute),
      &expected,
    );
  }
}

#[test]
fn transfer_versions_share_the_signing_request() {
  let tx = TransferQuoteV2::new(
    SENDER,
    Subaccount::default_for(SENDER.owner()),
    U128X18::from_whole(10),
    7,
  );
  let request = NadoSignRequest::for_transfer_quote_v2(CHAIN, ENDPOINT, tx).unwrap();
  assert_eq!(request.primary_type().as_str(), "TransferQuote");
  assert!(matches!(
    request.payload(),
    NadoSignPayload::TransferQuote(_)
  ));
}

#[test]
fn transfer_v2_uses_transfer_quote_and_requires_a_separate_fee_cap() {
  let recipient = Subaccount::from_owner_and_name_bytes(SENDER.owner(), [0x33; 12]);
  let tx = TransferQuoteV2::new(SENDER, recipient, U128X18::from_whole(10), 7);
  let fields = r#"{"sender":"0x2222222222222222222222222222222222222222222222222222222222222222","recipient":"0x2222222222222222222222222222222222222222333333333333333333333333","amount":"10000000000000000000","nonce":"7"}"#;
  for (cap, expected_fee) in [
    (U128X18::ZERO, "0"),
    (U128X18::from_raw(1_000_000_000_000_000), "1000000000000000"),
  ] {
    let signer = Recorder::default();
    let execute = sign_transfer_quote_v2(&signer, CHAIN, ENDPOINT, tx, cap).unwrap();
    assert_eq!(execute.max_fee_x18(), cap);
    let request = signer.0.take().unwrap();
    assert_eq!(request.primary_type().as_str(), "TransferQuote");
    let NadoSignPayload::TransferQuote(recorded) = request.payload() else {
      panic!("expected TransferQuote")
    };
    assert_eq!(recorded.as_ref(), execute.tx());
    assert_eq!(
      SerdeJson.encode_vec(recorded.as_ref()).unwrap().as_slice(),
      fields.as_bytes()
    );
    let expected = format!(
      r#"{{"transfer_quote_v2":{{"tx":{fields},"signature":"0x11","max_fee_x18":"{expected_fee}"}}}}"#
    );
    assert_wire(
      TransferQuoteV2Op::new(execute.clone()),
      GatewayExecute::TransferQuoteV2(execute),
      &expected,
    );
  }
  let missing = format!(r#"{{"transfer_quote_v2":{{"tx":{fields},"signature":"0x11"}}}}"#);
  for invalid in [
    missing.replace(r#""nonce":"7""#, r#""nonce":"7","maxFee":"0""#),
    missing
      .replace(r#""nonce":"7""#, r#""nonce":"7","maxFee":"0""#)
      .replace(
        r#""signature":"#,
        r#""max_fee_x18":"1000000000000000","signature":"#,
      ),
    missing.replace(r#""signature":"#, r#""max_fee_x18":null,"signature":"#),
    missing,
  ] {
    assert!(
      SerdeJson
        .decode_slice::<GatewayExecute>(invalid.as_bytes())
        .is_err(),
      "{invalid}"
    );
  }
}

#[test]
fn incomplete_or_ambiguous_withdrawals_are_rejected() {
  let owner = r#"{"withdraw_collateral_v2":{"tx":{"sender":"0x2222222222222222222222222222222222222222222222222222222222222222","productId":0,"amount":"1000000","nonce":"7","sendTo":"0x0000000000000000000000000000000000000000","appendix":"0"},"signature":"0x11"}}"#;
  assert!(
    SerdeJson
      .decode_slice::<GatewayExecute>(owner.as_bytes())
      .is_ok()
  );
  for invalid in [
    owner.replace(
      r#","sendTo":"0x0000000000000000000000000000000000000000""#,
      "",
    ),
    owner.replace(r#","appendix":"0""#, ""),
    owner.replace(r#""appendix":"0""#, r#""appendix":"1""#),
    owner.replace(r#""appendix":"0""#, r#""appendix":"0","maxFee":"0""#),
    owner.replace(r#""signature":"#, r#""max_fee_x18":null,"signature":"#),
  ] {
    assert!(
      SerdeJson
        .decode_slice::<GatewayExecute>(invalid.as_bytes())
        .is_err(),
      "{invalid}"
    );
  }
}

#[test]
fn order_signers_have_distinct_primary_types_and_right_padded_addresses() {
  let signer = Recorder::default();
  let address = EvmAddress::new([0x11; 20]);
  let fields = r#"{"sender":"0x2222222222222222222222222222222222222222222222222222222222222222","signer":"0x1111111111111111111111111111111111111111000000000000000000000000","nonce":"7"}"#;
  let add = sign_add_order_signer(
    &signer,
    CHAIN,
    ENDPOINT,
    AddOrderSigner::new(SENDER, address, 7),
  )
  .unwrap();
  let request = signer.0.take().unwrap();
  assert_eq!(request.primary_type().as_str(), "AddOrderSigner");
  let NadoSignPayload::AddOrderSigner(recorded) = request.payload() else {
    panic!("expected AddOrderSigner")
  };
  assert_eq!(&recorded.signer().as_bytes()[..20], &[0x11; 20]);
  assert_eq!(&recorded.signer().as_bytes()[20..], &[0; 12]);
  assert_eq!(
    SerdeJson.encode_vec(recorded.as_ref()).unwrap().as_slice(),
    fields.as_bytes()
  );
  assert_wire(
    AddOrderSignerOp::new(add.clone()),
    GatewayExecute::AddOrderSigner(add),
    &format!(r#"{{"add_order_signer":{{"tx":{fields},"signature":"0x11"}}}}"#),
  );
  let delete = sign_delete_order_signer(
    &signer,
    CHAIN,
    ENDPOINT,
    DeleteOrderSigner::new(SENDER, address, 7),
  )
  .unwrap();
  let request = signer.0.take().unwrap();
  assert_eq!(request.primary_type().as_str(), "DeleteOrderSigner");
  let NadoSignPayload::DeleteOrderSigner(recorded) = request.payload() else {
    panic!("expected DeleteOrderSigner")
  };
  assert_eq!(&recorded.signer().as_bytes()[..20], &[0x11; 20]);
  assert_eq!(&recorded.signer().as_bytes()[20..], &[0; 12]);
  assert_eq!(
    SerdeJson.encode_vec(recorded.as_ref()).unwrap().as_slice(),
    fields.as_bytes()
  );
  assert_wire(
    DeleteOrderSignerOp::new(delete.clone()),
    GatewayExecute::DeleteOrderSigner(delete),
    &format!(r#"{{"delete_order_signer":{{"tx":{fields},"signature":"0x11"}}}}"#),
  );
}
