//! Subscriptions WebSocket (`/gateway/v1/subscribe`) stream selectors, authentication requests,
//! acknowledgements, and real-time public/private push events.
//!
//! All tagged WebSocket frames use custom `MapAccess` visitors backed by
//! `BufferedValue` so out-of-order JSON keys (payload
//! fields arriving before `"type"` or `"method"`) deserialize identically to tag-first payloads
//! while enforcing `strict-serde` unknown/duplicate field rules.

use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  enums::{CandlestickGranularity, OrderUpdateReason, WsMethod, WsStreamType},
  fixed::I128X18,
  ids::{
    OrderAppendix, OrderDigest, ProductId, SignatureHex, Subaccount, TimestampMs, TimestampNs,
    TimestampSec,
  },
};

/// Single-product stream selector shared by `best_bid_offer`, `book_depth`, `trade`,
/// `funding_rate`, and `liquidation` subscriptions.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsProductStream {
  /// Target product identifier.
  product_id: ProductId,
}

/// Candlestick stream selector for `latest_candlestick`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsCandlestickStream {
  /// Target product identifier.
  product_id: ProductId,
  /// Bucket duration in seconds (`60`, `300`, `900`, `3600`, ...).
  granularity: CandlestickGranularity,
}

/// Subaccount stream selector shared by `fill`, `order_update`, and `position_change`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSubaccountStream {
  /// 32-byte subaccount to monitor.
  subaccount: Subaccount,
  /// Optional product ID filter (`None` subscribes to all products for the subaccount).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  product_id: Option<ProductId>,
}

/// Internally tagged (`"type"`) subscription stream descriptor on `/gateway/v1/subscribe`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[non_exhaustive]
pub enum WsStreamSpec {
  /// Top-of-book best bid and ask (`"best_bid_offer"`).
  BestBidOffer(WsProductStream),
  /// Incremental L2 book depth updates (`"book_depth"`).
  BookDepth(WsProductStream),
  /// Public executed trades (`"trade"`).
  Trade(WsProductStream),
  /// Real-time OHLCV candlestick updates (`"latest_candlestick"`).
  LatestCandlestick(WsCandlestickStream),
  /// Perpetual funding rate updates (`"funding_rate"`).
  FundingRate(WsProductStream),
  /// Public liquidation feed (`"liquidation"`).
  Liquidation(WsProductStream),
  /// Subaccount fills (`"fill"`).
  Fill(WsSubaccountStream),
  /// Private subaccount order lifecycle updates (`"order_update"`; requires prior `authenticate`).
  OrderUpdate(WsSubaccountStream),
  /// Subaccount position changes (`"position_change"`).
  PositionChange(WsSubaccountStream),
  /// Default connection stream placeholder returned by `method: "list"` (`"default"`).
  Default,
}

impl WsStreamSpec {
  /// Returns the wire `"type"` tag string for this stream.
  #[inline]
  pub const fn stream_type_str(&self) -> &'static str {
    match self {
      Self::BestBidOffer(_) => "best_bid_offer",
      Self::BookDepth(_) => "book_depth",
      Self::Trade(_) => "trade",
      Self::LatestCandlestick(_) => "latest_candlestick",
      Self::FundingRate(_) => "funding_rate",
      Self::Liquidation(_) => "liquidation",
      Self::Fill(_) => "fill",
      Self::OrderUpdate(_) => "order_update",
      Self::PositionChange(_) => "position_change",
      Self::Default => "default",
    }
  }

  /// Returns the [`WsStreamType`] enum variant corresponding to this stream.
  #[inline]
  pub const fn stream_type(&self) -> WsStreamType {
    match self {
      Self::BestBidOffer(_) => WsStreamType::BestBidOffer,
      Self::BookDepth(_) => WsStreamType::BookDepth,
      Self::Trade(_) => WsStreamType::Trade,
      Self::LatestCandlestick(_) => WsStreamType::LatestCandlestick,
      Self::FundingRate(_) => WsStreamType::FundingRate,
      Self::Liquidation(_) => WsStreamType::Liquidation,
      Self::Fill(_) => WsStreamType::Fill,
      Self::OrderUpdate(_) => WsStreamType::OrderUpdate,
      Self::PositionChange(_) => WsStreamType::PositionChange,
      Self::Default => WsStreamType::Default,
    }
  }

  /// Returns `true` if subscribing to this stream requires prior EIP-712 `authenticate`.
  #[inline]
  pub const fn requires_auth(&self) -> bool {
    matches!(self, Self::OrderUpdate(_))
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use std::{string::String, vec::Vec};

  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
  };

  use crate::utils::serde::BufferedValue;

  const STREAM_VARIANTS: &[&str] = &[
    "best_bid_offer",
    "book_depth",
    "trade",
    "latest_candlestick",
    "funding_rate",
    "liquidation",
    "fill",
    "order_update",
    "position_change",
    "default",
  ];

  #[derive(Serialize)]
  #[serde(tag = "type", rename_all = "snake_case")]
  enum WsStreamSpecRef<'a> {
    BestBidOffer(&'a WsProductStream),
    BookDepth(&'a WsProductStream),
    Trade(&'a WsProductStream),
    LatestCandlestick(&'a WsCandlestickStream),
    FundingRate(&'a WsProductStream),
    Liquidation(&'a WsProductStream),
    Fill(&'a WsSubaccountStream),
    OrderUpdate(&'a WsSubaccountStream),
    PositionChange(&'a WsSubaccountStream),
    Default {},
  }

  impl Serialize for WsStreamSpec {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let wire = match self {
        Self::BestBidOffer(v) => WsStreamSpecRef::BestBidOffer(v),
        Self::BookDepth(v) => WsStreamSpecRef::BookDepth(v),
        Self::Trade(v) => WsStreamSpecRef::Trade(v),
        Self::LatestCandlestick(v) => WsStreamSpecRef::LatestCandlestick(v),
        Self::FundingRate(v) => WsStreamSpecRef::FundingRate(v),
        Self::Liquidation(v) => WsStreamSpecRef::Liquidation(v),
        Self::Fill(v) => WsStreamSpecRef::Fill(v),
        Self::OrderUpdate(v) => WsStreamSpecRef::OrderUpdate(v),
        Self::PositionChange(v) => WsStreamSpecRef::PositionChange(v),
        Self::Default => WsStreamSpecRef::Default {},
      };
      wire.serialize(serializer)
    }
  }

  impl<'de> Deserialize<'de> for WsStreamSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct StreamSpecVisitor;

      impl<'de> Visitor<'de> for StreamSpecVisitor {
        type Value = WsStreamSpec;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Nado WebSocket stream specification object with `type`")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut kind: Option<Utf8Bytes> = None;
          let mut entries: Vec<(BufferedValue, BufferedValue)> = Vec::new();

          while let Some(key) = map.next_key::<String>()? {
            if key == "type" {
              if kind.is_some() {
                return Err(A::Error::duplicate_field("type"));
              }
              kind = Some(map.next_value()?);
            } else {
              let value: BufferedValue = map.next_value()?;
              entries.push((BufferedValue::Str(key), value));
            }
          }

          let kind = kind.ok_or_else(|| A::Error::missing_field("type"))?;
          let body = BufferedValue::Map(entries);
          match kind.as_str() {
            "best_bid_offer" => Ok(WsStreamSpec::BestBidOffer(body.deserialize_into()?)),
            "book_depth" => Ok(WsStreamSpec::BookDepth(body.deserialize_into()?)),
            "trade" => Ok(WsStreamSpec::Trade(body.deserialize_into()?)),
            "latest_candlestick" => Ok(WsStreamSpec::LatestCandlestick(body.deserialize_into()?)),
            "funding_rate" => Ok(WsStreamSpec::FundingRate(body.deserialize_into()?)),
            "liquidation" => Ok(WsStreamSpec::Liquidation(body.deserialize_into()?)),
            "fill" => Ok(WsStreamSpec::Fill(body.deserialize_into()?)),
            "order_update" => Ok(WsStreamSpec::OrderUpdate(body.deserialize_into()?)),
            "position_change" => Ok(WsStreamSpec::PositionChange(body.deserialize_into()?)),
            "default" => {
              let _: crate::error::Empty = body.deserialize_into()?;
              Ok(WsStreamSpec::Default)
            }
            other => Err(A::Error::unknown_variant(other, STREAM_VARIANTS)),
          }
        }
      }

      deserializer.deserialize_map(StreamSpecVisitor)
    }
  }
};

/// EIP-712 `StreamAuthentication` payload (`verifyingContract = endpoint_addr`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StreamAuthenticationTx {
  /// 32-byte subaccount being authenticated on the WebSocket connection.
  sender: Subaccount,
  /// Authentication validity expiration in Unix milliseconds (quoted string).
  expiration: TimestampMs,
}

/// Subscription request (`{"method": "subscribe", "stream": ..., "id": ...}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsSubscribeRequest {
  /// Stream specification to subscribe to.
  stream: WsStreamSpec,
  /// Client-chosen correlation ID echoed in [`WsAck`].
  id: u64,
}

/// Unsubscription request (`{"method": "unsubscribe", "stream": ..., "id": ...}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsUnsubscribeRequest {
  /// Stream specification to unsubscribe from.
  stream: WsStreamSpec,
  /// Client-chosen correlation ID echoed in [`WsAck`].
  id: u64,
}

/// List active subscriptions request (`{"method": "list", "id": ...}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsListSubscriptionsRequest {
  /// Client-chosen correlation ID echoed in [`WsAck`].
  id: u64,
}

/// Private stream authentication request (`{"method": "authenticate", "tx": ..., "signature": ..., "id": ...}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsAuthRequest {
  /// EIP-712 `StreamAuthentication` payload.
  tx: StreamAuthenticationTx,
  /// EIP-712 signature hex string.
  signature: SignatureHex,
  /// Client-chosen correlation ID echoed in [`WsAck`].
  id: u64,
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserializer, Serializer, ser::SerializeMap};

  impl Serialize for WsSubscribeRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(3))?;
      map.serialize_entry("method", "subscribe")?;
      map.serialize_entry("stream", &self.stream)?;
      map.serialize_entry("id", &self.id)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsSubscribeRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      match WsSubscriptionCommand::deserialize(deserializer)? {
        WsSubscriptionCommand::Subscribe(req) => Ok(req),
        other => Err(serde::de::Error::custom(format_args!(
          "expected `subscribe` command, got `{}`",
          other.method()
        ))),
      }
    }
  }

  impl Serialize for WsUnsubscribeRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(3))?;
      map.serialize_entry("method", "unsubscribe")?;
      map.serialize_entry("stream", &self.stream)?;
      map.serialize_entry("id", &self.id)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsUnsubscribeRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      match WsSubscriptionCommand::deserialize(deserializer)? {
        WsSubscriptionCommand::Unsubscribe(req) => Ok(req),
        other => Err(serde::de::Error::custom(format_args!(
          "expected `unsubscribe` command, got `{}`",
          other.method()
        ))),
      }
    }
  }

  impl Serialize for WsListSubscriptionsRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(2))?;
      map.serialize_entry("method", "list")?;
      map.serialize_entry("id", &self.id)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsListSubscriptionsRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      match WsSubscriptionCommand::deserialize(deserializer)? {
        WsSubscriptionCommand::List(req) => Ok(req),
        other => Err(serde::de::Error::custom(format_args!(
          "expected `list` command, got `{}`",
          other.method()
        ))),
      }
    }
  }

  impl Serialize for WsAuthRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(4))?;
      map.serialize_entry("method", "authenticate")?;
      map.serialize_entry("tx", &self.tx)?;
      map.serialize_entry("signature", &self.signature)?;
      map.serialize_entry("id", &self.id)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsAuthRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      match WsSubscriptionCommand::deserialize(deserializer)? {
        WsSubscriptionCommand::Authenticate(req) => Ok(req),
        other => Err(serde::de::Error::custom(format_args!(
          "expected `authenticate` command, got `{}`",
          other.method()
        ))),
      }
    }
  }
};

/// Client-to-server command frame on `/gateway/v1/subscribe`.
///
/// Deserializes regardless of JSON key ordering (`stream`, `tx`, `signature`, `id` may appear
/// before `"method"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsSubscriptionCommand {
  /// Subscribe to a stream (`method: "subscribe"`).
  Subscribe(WsSubscribeRequest),
  /// Unsubscribe from a stream (`method: "unsubscribe"`).
  Unsubscribe(WsUnsubscribeRequest),
  /// List currently active subscriptions (`method: "list"`).
  List(WsListSubscriptionsRequest),
  /// Authenticate private streams (`method: "authenticate"`).
  Authenticate(WsAuthRequest),
}

impl WsSubscriptionCommand {
  /// Returns the wire [`WsMethod`] for this command.
  #[inline]
  pub const fn method(&self) -> WsMethod {
    match self {
      Self::Subscribe(_) => WsMethod::Subscribe,
      Self::Unsubscribe(_) => WsMethod::Unsubscribe,
      Self::List(_) => WsMethod::List,
      Self::Authenticate(_) => WsMethod::Authenticate,
    }
  }

  /// Returns the correlation `id` carried by this command.
  #[inline]
  pub const fn id(&self) -> u64 {
    match self {
      Self::Subscribe(r) => r.id,
      Self::Unsubscribe(r) => r.id,
      Self::List(r) => r.id,
      Self::Authenticate(r) => r.id,
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
  };

  use crate::utils::serde::BufferedValue;

  impl Serialize for WsSubscriptionCommand {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Subscribe(r) => r.serialize(serializer),
        Self::Unsubscribe(r) => r.serialize(serializer),
        Self::List(r) => r.serialize(serializer),
        Self::Authenticate(r) => r.serialize(serializer),
      }
    }
  }

  impl<'de> Deserialize<'de> for WsSubscriptionCommand {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct CommandVisitor;

      impl<'de> Visitor<'de> for CommandVisitor {
        type Value = WsSubscriptionCommand;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Nado Subscriptions WS command object with `method`")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut method: Option<WsMethod> = None;
          let mut id: Option<u64> = None;
          let mut stream: Option<WsStreamSpec> = None;
          let mut raw_stream: Option<BufferedValue> = None;
          let mut tx: Option<StreamAuthenticationTx> = None;
          let mut raw_tx: Option<BufferedValue> = None;
          let mut signature: Option<SignatureHex> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "method" => {
                if method.is_some() {
                  return Err(A::Error::duplicate_field("method"));
                }
                method = Some(map.next_value()?);
              }
              "id" => {
                if id.is_some() {
                  return Err(A::Error::duplicate_field("id"));
                }
                id = Some(map.next_value()?);
              }
              "stream" => {
                if stream.is_some() || raw_stream.is_some() {
                  return Err(A::Error::duplicate_field("stream"));
                }
                if matches!(method, Some(WsMethod::Subscribe | WsMethod::Unsubscribe)) {
                  stream = Some(map.next_value()?);
                } else {
                  raw_stream = Some(map.next_value()?);
                }
              }
              "tx" => {
                if tx.is_some() || raw_tx.is_some() {
                  return Err(A::Error::duplicate_field("tx"));
                }
                if matches!(method, Some(WsMethod::Authenticate)) {
                  tx = Some(map.next_value()?);
                } else {
                  raw_tx = Some(map.next_value()?);
                }
              }
              "signature" => {
                if signature.is_some() {
                  return Err(A::Error::duplicate_field("signature"));
                }
                signature = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["method", "id", "stream", "tx", "signature"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let method = method.ok_or_else(|| A::Error::missing_field("method"))?;
          let id = id.ok_or_else(|| A::Error::missing_field("id"))?;

          match method {
            WsMethod::Subscribe | WsMethod::Unsubscribe => {
              #[cfg(feature = "strict-serde")]
              if tx.is_some() || raw_tx.is_some() {
                return Err(A::Error::unknown_field("tx", &["method", "stream", "id"]));
              }
              #[cfg(feature = "strict-serde")]
              if signature.is_some() {
                return Err(A::Error::unknown_field(
                  "signature",
                  &["method", "stream", "id"],
                ));
              }
              let spec = match (stream, raw_stream) {
                (Some(s), None) => s,
                (None, Some(raw)) => raw.deserialize_into()?,
                (None, None) => return Err(A::Error::missing_field("stream")),
                (Some(_), Some(_)) => unreachable!(),
              };
              if method.is_subscribe() {
                Ok(WsSubscriptionCommand::Subscribe(WsSubscribeRequest::new(
                  spec, id,
                )))
              } else {
                Ok(WsSubscriptionCommand::Unsubscribe(
                  WsUnsubscribeRequest::new(spec, id),
                ))
              }
            }
            WsMethod::List => {
              #[cfg(feature = "strict-serde")]
              {
                if stream.is_some() || raw_stream.is_some() {
                  return Err(A::Error::unknown_field("stream", &["method", "id"]));
                }
                if tx.is_some() || raw_tx.is_some() {
                  return Err(A::Error::unknown_field("tx", &["method", "id"]));
                }
                if signature.is_some() {
                  return Err(A::Error::unknown_field("signature", &["method", "id"]));
                }
              }
              Ok(WsSubscriptionCommand::List(
                WsListSubscriptionsRequest::new(id),
              ))
            }
            WsMethod::Authenticate => {
              #[cfg(feature = "strict-serde")]
              if stream.is_some() || raw_stream.is_some() {
                return Err(A::Error::unknown_field(
                  "stream",
                  &["method", "tx", "signature", "id"],
                ));
              }
              let tx = match (tx, raw_tx) {
                (Some(t), None) => t,
                (None, Some(raw)) => raw.deserialize_into()?,
                (None, None) => return Err(A::Error::missing_field("tx")),
                (Some(_), Some(_)) => unreachable!(),
              };
              let signature = signature.ok_or_else(|| A::Error::missing_field("signature"))?;
              Ok(WsSubscriptionCommand::Authenticate(WsAuthRequest::new(
                tx, signature, id,
              )))
            }
          }
        }
      }

      deserializer.deserialize_map(CommandVisitor)
    }
  }
};

/// Active stream list returned inside [`WsAck::result`] for `method: "list"`, serialized directly
/// as a JSON array of [`WsStreamSpec`] objects.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct WsSubscriptionsList {
  /// Currently active stream subscriptions on the socket.
  #[view(get(const = false))]
  subscriptions: ThinVec<WsStreamSpec>,
}

/// Server acknowledgement or error response on `/gateway/v1/subscribe`
/// (`{"result": null, "id": 1}`, `{"result": [{"type": "default"}], "id": 2}`, or
/// `{"error": "...", "id": 1}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAck {
  /// Echoed client request ID, when present.
  #[cfg_attr(feature = "serde", serde(default))]
  id: Option<u64>,
  /// Optional structured result payload (`None` for `"result": null` ACKs).
  #[cfg_attr(feature = "serde", serde(default))]
  result: Option<WsSubscriptionsList>,
  /// Optional error message when the command was rejected.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  error: Option<Utf8Bytes>,
}

impl WsAck {
  /// Constructs a null-result success ACK (`{"result": null, "id": id}`).
  #[inline]
  pub const fn ok(id: u64) -> Self {
    Self {
      id: Some(id),
      result: None,
      error: None,
    }
  }

  /// Constructs an error ACK (`{"error": message, "id": id}`).
  #[inline]
  pub fn err(id: Option<u64>, message: impl Into<Utf8Bytes>) -> Self {
    Self {
      id,
      result: None,
      error: Some(message.into()),
    }
  }

  /// Returns `true` when `error` is `None`.
  #[inline]
  pub const fn is_ok(&self) -> bool {
    self.error.is_none()
  }

  /// Returns `true` when `error` is `Some`.
  #[inline]
  pub const fn is_error(&self) -> bool {
    self.error.is_some()
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Serializer, ser::SerializeMap};

  impl Serialize for WsAck {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut len = 1;
      if self.id.is_some() {
        len += 1;
      }
      let mut map = serializer.serialize_map(Some(len))?;
      if let Some(ref err) = self.error {
        map.serialize_entry("error", err)?;
      } else {
        map.serialize_entry("result", &self.result)?;
      }
      if let Some(id) = self.id {
        map.serialize_entry("id", &id)?;
      }
      map.end()
    }
  }
};

// ---------------------------------------------------------------------------
// Subscriptions WS Push Events
// ---------------------------------------------------------------------------

/// Top-of-book push event (`"best_bid_offer"`).
///
/// Live-verified wire shape:
/// `{"type":"best_bid_offer","timestamp":"<ns>","product_id":2,"bid_price":"...","bid_qty":"...","ask_price":"...","ask_qty":"..."}`
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsBestBidOfferEvent {
  /// Event timestamp in Unix nanoseconds (quoted string).
  timestamp: TimestampNs,
  /// Target product identifier.
  product_id: ProductId,
  /// Best bid price (`x18`).
  bid_price: I128X18,
  /// Best bid quantity (`x18`).
  bid_qty: I128X18,
  /// Best ask price (`x18`).
  ask_price: I128X18,
  /// Best ask quantity (`x18`).
  ask_qty: I128X18,
}

/// Incremental L2 book depth delta push event (`"book_depth"`).
///
/// Compare `last_max_timestamp` against the previous message's `max_timestamp` to detect gaps and
/// trigger a `market_liquidity` snapshot resync.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsBookDepthEvent {
  /// Earliest sequencer event timestamp included in this batch (Unix ns).
  min_timestamp: TimestampNs,
  /// Latest sequencer event timestamp included in this batch (Unix ns).
  max_timestamp: TimestampNs,
  /// Previous batch's `max_timestamp` for gap detection (Unix ns).
  last_max_timestamp: TimestampNs,
  /// Target product identifier.
  product_id: ProductId,
  /// Updated bid levels `[price_x18, new_qty_x18]` (`0` removes the level).
  #[view(get(const = false))]
  bids: ThinVec<[I128X18; 2]>,
  /// Updated ask levels `[price_x18, new_qty_x18]` (`0` removes the level).
  #[view(get(const = false))]
  asks: ThinVec<[I128X18; 2]>,
}

/// Public executed trade push event (`"trade"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsTradeEvent {
  /// Execution timestamp in Unix nanoseconds (quoted string).
  timestamp: TimestampNs,
  /// Target product identifier.
  product_id: ProductId,
  /// Executed trade price (`x18`).
  price: I128X18,
  /// Taker filled quantity (`x18`).
  taker_qty: I128X18,
  /// Maker filled quantity (`x18`).
  maker_qty: I128X18,
  /// `true` if the aggressive taker was the buyer.
  is_taker_buyer: bool,
}

/// Real-time OHLCV candlestick push event (`"latest_candlestick"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsLatestCandlestickEvent {
  /// Raw candle timestamp. The venue's example and field description specify conflicting units.
  #[cfg_attr(feature = "serde", serde(with = "candle_timestamp"))]
  timestamp: i64,
  /// Target product identifier.
  product_id: ProductId,
  /// Candle granularity in seconds.
  granularity: CandlestickGranularity,
  /// Open price (`x18`).
  open_x18: I128X18,
  /// High price (`x18`).
  high_x18: I128X18,
  /// Low price (`x18`).
  low_x18: I128X18,
  /// Close price (`x18`).
  close_x18: I128X18,
  /// Traded base volume (`x18`).
  volume: I128X18,
}

#[cfg(feature = "serde")]
mod candle_timestamp {
  use serde::{Deserializer, Serializer};

  pub(super) fn serialize<S: Serializer>(value: &i64, serializer: S) -> Result<S::Ok, S::Error> {
    crate::utils::serde::serialize_i128_str(i128::from(*value), serializer)
  }

  pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    crate::utils::serde::deserialize_i64_str(deserializer)
  }
}

/// Perpetual funding rate push event (`"funding_rate"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsFundingRateEvent {
  /// Event publish timestamp in Unix nanoseconds (quoted string).
  timestamp: TimestampNs,
  /// Target perpetual product identifier.
  product_id: ProductId,
  /// Current funding rate (`x18`).
  funding_rate_x18: I128X18,
  /// Funding calculation timestamp in Unix seconds.
  update_time: TimestampSec,
}

/// Public liquidation push event (`"liquidation"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsLiquidationEvent {
  /// Event timestamp in Unix nanoseconds (quoted string).
  timestamp: TimestampNs,
  /// Product identifiers involved in the liquidation, in venue order.
  #[view(get(const = false))]
  product_ids: ThinVec<ProductId>,
  /// Liquidated subaccount.
  liquidatee: Subaccount,
  /// Liquidator subaccount.
  liquidator: Subaccount,
  /// Signed liquidated quantity (`x18`).
  amount: I128X18,
  /// Execution price (`x18`).
  #[cfg_attr(feature = "serde", serde(alias = "price_x18"))]
  price: I128X18,
}

impl WsLiquidationEvent {
  /// Returns the execution price (`x18`).
  #[inline]
  pub const fn price_x18(&self) -> I128X18 {
    self.price
  }
}

/// Subaccount fill push event (`"fill"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsFillEvent {
  /// Execution timestamp in Unix nanoseconds (quoted string).
  timestamp: TimestampNs,
  /// Target product identifier.
  product_id: ProductId,
  /// Subaccount that received the fill.
  subaccount: Subaccount,
  /// EIP-712 digest of the filled order.
  order_digest: OrderDigest,
  /// Base quantity filled in this execution (`x18`).
  filled_qty: I128X18,
  /// Remaining unfilled base quantity (`x18`).
  remaining_qty: I128X18,
  /// Original base quantity of the order (`x18`).
  original_qty: I128X18,
  /// Execution price (`x18`).
  price: I128X18,
  /// `true` if this subaccount was the taker.
  is_taker: bool,
  /// `true` if this fill was on a bid (buy) order.
  is_bid: bool,
  /// Optional client-order indicator flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_client: Option<bool>,
  /// Optional fee paid on this fill (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee: Option<I128X18>,
  /// Optional builder fee credited on this fill (`x18`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee: Option<I128X18>,
  /// Optional 128-bit packed order appendix.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  appendix: Option<OrderAppendix>,
  /// Client-provided order ID, when present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
  /// Submission index, when present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  submission_idx: Option<u64>,
}

/// Private authenticated order lifecycle update push event (`"order_update"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsOrderUpdateEvent {
  /// Event timestamp in Unix nanoseconds (quoted string).
  timestamp: TimestampNs,
  /// Target product identifier.
  product_id: ProductId,
  /// EIP-712 order digest.
  digest: OrderDigest,
  /// Updated remaining signed order quantity (`x18`).
  amount: I128X18,
  /// Reason for the lifecycle update (`"placed"`, `"filled"`, `"cancelled"`, `"expired"`).
  reason: OrderUpdateReason,
  /// Optional owning subaccount.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  subaccount: Option<Subaccount>,
  /// Optional 128-bit packed order appendix.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  appendix: Option<OrderAppendix>,
  /// Client-provided order ID, when present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
  /// Quantity filled in this match (`x18`), when provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  filled_qty: Option<I128X18>,
  /// Execution price for this fill (`x18`), when provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  filled_price: Option<I128X18>,
}

/// Subaccount position change push event (`"position_change"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsPositionChangeEvent {
  /// Event timestamp in Unix nanoseconds (quoted string).
  timestamp: TimestampNs,
  /// Target product identifier.
  product_id: ProductId,
  /// Affected subaccount.
  subaccount: Subaccount,
  /// Whether this position lives in an isolated margin subaccount.
  isolated: bool,
  /// Reason string explaining the position mutation (for example, `"fill"`, `"liquidation"`).
  #[view(get(const = false))]
  reason: Utf8Bytes,
  /// Updated signed position size (`x18`), when provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  amount: Option<I128X18>,
  /// Updated virtual quote balance (`x18`), when provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      alias = "v_quote_balance"
    )
  )]
  v_quote_amount: Option<I128X18>,
}

impl WsPositionChangeEvent {
  /// Returns the updated virtual quote balance (`x18`), when provided.
  #[inline]
  pub const fn v_quote_balance(&self) -> Option<I128X18> {
    self.v_quote_amount
  }
}

/// Discriminated real-time push event received on `/gateway/v1/subscribe`.
///
/// Custom deserialization supports arbitrary JSON key ordering (including `"type"` appearing after
/// payload fields) while enforcing `strict-serde` unknown-field and duplicate-field checks.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsEvent {
  /// Top-of-book BBO update (`"best_bid_offer"`).
  BestBidOffer(WsBestBidOfferEvent),
  /// Incremental L2 book depth delta (`"book_depth"`).
  BookDepth(WsBookDepthEvent),
  /// Public executed trade (`"trade"`).
  Trade(WsTradeEvent),
  /// Real-time OHLCV candlestick (`"latest_candlestick"`).
  LatestCandlestick(WsLatestCandlestickEvent),
  /// Perpetual funding rate update (`"funding_rate"`).
  FundingRate(WsFundingRateEvent),
  /// Public liquidation event (`"liquidation"`).
  Liquidation(Box<WsLiquidationEvent>),
  /// Subaccount fill event (`"fill"`).
  Fill(Box<WsFillEvent>),
  /// Private order lifecycle update (`"order_update"`).
  OrderUpdate(Box<WsOrderUpdateEvent>),
  /// Subaccount position change event (`"position_change"`).
  PositionChange(Box<WsPositionChangeEvent>),
}

impl WsEvent {
  /// Returns the wire `"type"` tag for this push event.
  #[inline]
  pub const fn event_type_str(&self) -> &'static str {
    match self {
      Self::BestBidOffer(_) => "best_bid_offer",
      Self::BookDepth(_) => "book_depth",
      Self::Trade(_) => "trade",
      Self::LatestCandlestick(_) => "latest_candlestick",
      Self::FundingRate(_) => "funding_rate",
      Self::Liquidation(_) => "liquidation",
      Self::Fill(_) => "fill",
      Self::OrderUpdate(_) => "order_update",
      Self::PositionChange(_) => "position_change",
    }
  }

  /// Returns the [`WsStreamType`] enum variant for this push event.
  #[inline]
  pub const fn stream_type(&self) -> WsStreamType {
    match self {
      Self::BestBidOffer(_) => WsStreamType::BestBidOffer,
      Self::BookDepth(_) => WsStreamType::BookDepth,
      Self::Trade(_) => WsStreamType::Trade,
      Self::LatestCandlestick(_) => WsStreamType::LatestCandlestick,
      Self::FundingRate(_) => WsStreamType::FundingRate,
      Self::Liquidation(_) => WsStreamType::Liquidation,
      Self::Fill(_) => WsStreamType::Fill,
      Self::OrderUpdate(_) => WsStreamType::OrderUpdate,
      Self::PositionChange(_) => WsStreamType::PositionChange,
    }
  }
}

/// Top-level server-to-client frame received on `/gateway/v1/subscribe` (either a command
/// [`WsAck`] or a push [`WsEvent`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsMessage {
  /// Command acknowledgement or error frame (`{"result": ..., "id": ...}` / `{"error": ...}`).
  Ack(WsAck),
  /// Real-time public or private stream event (`{"type": "...", ...}`).
  Event(Box<WsEvent>),
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use std::{string::String, vec::Vec};

  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
  };

  use crate::utils::serde::BufferedValue;

  const EVENT_VARIANTS: &[&str] = &[
    "best_bid_offer",
    "book_depth",
    "trade",
    "latest_candlestick",
    "funding_rate",
    "liquidation",
    "fill",
    "order_update",
    "position_change",
  ];

  #[derive(Serialize)]
  #[serde(tag = "type", rename_all = "snake_case")]
  enum WsEventRef<'a> {
    BestBidOffer(&'a WsBestBidOfferEvent),
    BookDepth(&'a WsBookDepthEvent),
    Trade(&'a WsTradeEvent),
    LatestCandlestick(&'a WsLatestCandlestickEvent),
    FundingRate(&'a WsFundingRateEvent),
    Liquidation(&'a WsLiquidationEvent),
    Fill(&'a WsFillEvent),
    OrderUpdate(&'a WsOrderUpdateEvent),
    PositionChange(&'a WsPositionChangeEvent),
  }

  fn decode_buffered_event<E: DeError>(
    kind: &str,
    entries: Vec<(BufferedValue, BufferedValue)>,
  ) -> Result<WsEvent, E> {
    let body = BufferedValue::Map(entries);
    match kind {
      "best_bid_offer" => Ok(WsEvent::BestBidOffer(body.deserialize_into()?)),
      "book_depth" => Ok(WsEvent::BookDepth(body.deserialize_into()?)),
      "trade" => Ok(WsEvent::Trade(body.deserialize_into()?)),
      "latest_candlestick" => Ok(WsEvent::LatestCandlestick(body.deserialize_into()?)),
      "funding_rate" => Ok(WsEvent::FundingRate(body.deserialize_into()?)),
      "liquidation" => Ok(WsEvent::Liquidation(Box::new(body.deserialize_into()?))),
      "fill" => Ok(WsEvent::Fill(Box::new(body.deserialize_into()?))),
      "order_update" => Ok(WsEvent::OrderUpdate(Box::new(body.deserialize_into()?))),
      "position_change" => Ok(WsEvent::PositionChange(Box::new(body.deserialize_into()?))),
      other => Err(E::unknown_variant(other, EVENT_VARIANTS)),
    }
  }

  impl Serialize for WsEvent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let wire = match self {
        Self::BestBidOffer(v) => WsEventRef::BestBidOffer(v),
        Self::BookDepth(v) => WsEventRef::BookDepth(v),
        Self::Trade(v) => WsEventRef::Trade(v),
        Self::LatestCandlestick(v) => WsEventRef::LatestCandlestick(v),
        Self::FundingRate(v) => WsEventRef::FundingRate(v),
        Self::Liquidation(v) => WsEventRef::Liquidation(v),
        Self::Fill(v) => WsEventRef::Fill(v),
        Self::OrderUpdate(v) => WsEventRef::OrderUpdate(v),
        Self::PositionChange(v) => WsEventRef::PositionChange(v),
      };
      wire.serialize(serializer)
    }
  }

  impl<'de> Deserialize<'de> for WsEvent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct EventVisitor;

      impl<'de> Visitor<'de> for EventVisitor {
        type Value = WsEvent;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Nado Subscriptions WS event object with `type`")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut kind: Option<Utf8Bytes> = None;
          let mut entries: Vec<(BufferedValue, BufferedValue)> = Vec::new();

          while let Some(key) = map.next_key::<String>()? {
            if key == "type" {
              if kind.is_some() {
                return Err(A::Error::duplicate_field("type"));
              }
              kind = Some(map.next_value()?);
            } else {
              let value: BufferedValue = map.next_value()?;
              entries.push((BufferedValue::Str(key), value));
            }
          }

          let kind = kind.ok_or_else(|| A::Error::missing_field("type"))?;
          decode_buffered_event(kind.as_str(), entries)
        }
      }

      deserializer.deserialize_map(EventVisitor)
    }
  }

  impl Serialize for WsMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Ack(ack) => ack.serialize(serializer),
        Self::Event(ev) => ev.serialize(serializer),
      }
    }
  }

  impl<'de> Deserialize<'de> for WsMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct MessageVisitor;

      impl<'de> Visitor<'de> for MessageVisitor {
        type Value = WsMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Nado Subscriptions WS ACK or push event object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut kind: Option<Utf8Bytes> = None;
          let mut entries: Vec<(BufferedValue, BufferedValue)> = Vec::new();

          while let Some(key) = map.next_key::<String>()? {
            if key == "type" {
              if kind.is_some() {
                return Err(A::Error::duplicate_field("type"));
              }
              kind = Some(map.next_value()?);
            } else {
              let value: BufferedValue = map.next_value()?;
              entries.push((BufferedValue::Str(key), value));
            }
          }

          if let Some(kind) = kind {
            decode_buffered_event(kind.as_str(), entries).map(|ev| WsMessage::Event(Box::new(ev)))
          } else {
            BufferedValue::Map(entries)
              .deserialize_into::<WsAck, A::Error>()
              .map(WsMessage::Ack)
          }
        }
      }

      deserializer.deserialize_map(MessageVisitor)
    }
  }
};
