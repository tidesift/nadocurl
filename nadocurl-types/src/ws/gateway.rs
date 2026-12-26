//! Gateway Execution WebSocket v1 (`/gateway/v1/ws`) and v2 (`/gateway/ws/v2`) wire frames.
//!
//! Both Gateway WS v1 and v2 accept identical untagged JSON [`GatewayQuery`] and
//! [`GatewayExecute`] payloads on the wire. WS v1 processes requests strictly sequentially per
//! connection, while WS v2 dispatches concurrent in-flight requests and correlates supported
//! executes (`place_order`, `cancel_orders`, `cancel_product_orders`, and `cancel_and_place`) via
//! their embedded optional `id` field.

use std::boxed::Box;

use vitrina::View;

use crate::{
  error::GatewayResponse,
  gateway::{execute::GatewayExecute, query::GatewayQuery},
};

/// Gateway WS v1 response envelope (identical to [`GatewayResponse`]).
pub type WsGatewayResponse<T> = GatewayResponse<T>;

/// Gateway WS v2 concurrent response envelope (correlated via [`GatewayResponse::id`] where
/// supported by the request type).
pub type WsV2GatewayResponse<T> = GatewayResponse<T>;

/// Gateway WS v2 request frame (identical untagged JSON payload schema to [`WsGatewayRequest`]).
pub type WsV2GatewayRequest = WsGatewayRequest;

/// Client-to-server untagged request frame on Gateway Execution WS v1 (`/gateway/v1/ws`) and v2
/// (`/gateway/ws/v2`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsGatewayRequest {
  /// Gateway v1 query (`{"type": "...", ...}`).
  Query(GatewayQuery),
  /// Gateway v1 signed execute (`{"place_order": ...}`).
  Execute(Box<GatewayExecute>),
}

impl WsGatewayRequest {
  /// Constructs a Gateway WS query frame.
  #[inline]
  pub const fn query(query: GatewayQuery) -> Self {
    Self::Query(query)
  }

  /// Constructs a Gateway WS signed execute frame.
  #[inline]
  pub fn execute(execute: GatewayExecute) -> Self {
    Self::Execute(Box::new(execute))
  }

  /// Returns the client-supplied correlation `id` carried by executes that support WS v2
  /// correlation (`place_order`, `cancel_orders`, `cancel_product_orders`, `cancel_and_place`),
  /// or `None` for queries and executes without an `id`.
  #[inline]
  pub fn correlation_id(&self) -> Option<u64> {
    match self {
      Self::Query(_) => None,
      Self::Execute(exec) => match exec.as_ref() {
        GatewayExecute::PlaceOrder(p) => p.id(),
        GatewayExecute::CancelOrders(c) => c.id(),
        GatewayExecute::CancelProductOrders(c) => c.id(),
        GatewayExecute::CancelAndPlace(cap) => cap.place_order().id(),
        _ => None,
      },
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use std::{string::String, vec::Vec};

  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{MapAccess, Visitor},
  };

  use crate::utils::serde::BufferedValue;

  impl Serialize for WsGatewayRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Query(q) => q.serialize(serializer),
        Self::Execute(e) => e.serialize(serializer),
      }
    }
  }

  impl<'de> Deserialize<'de> for WsGatewayRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct WsGatewayRequestVisitor;

      impl<'de> Visitor<'de> for WsGatewayRequestVisitor {
        type Value = WsGatewayRequest;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("an untagged Gateway WS query (`type`) or execute object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut has_type = false;
          let mut entries: Vec<(BufferedValue, BufferedValue)> = Vec::new();

          while let Some(key) = map.next_key::<String>()? {
            if key == "type" {
              has_type = true;
            }
            let value: BufferedValue = map.next_value()?;
            entries.push((BufferedValue::Str(key), value));
          }

          let body = BufferedValue::Map(entries);
          if has_type {
            body
              .deserialize_into::<GatewayQuery, A::Error>()
              .map(WsGatewayRequest::Query)
          } else {
            body
              .deserialize_into::<GatewayExecute, A::Error>()
              .map(|exec| WsGatewayRequest::Execute(Box::new(exec)))
          }
        }
      }

      deserializer.deserialize_map(WsGatewayRequestVisitor)
    }
  }
};
