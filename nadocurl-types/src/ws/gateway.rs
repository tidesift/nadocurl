//! Gateway Execution WebSocket v1 (`/gateway/v1/ws`) and v2 (`/gateway/ws/v2`) wire frames.
//!
//! Gateway WS v1 accepts the exact same JSON query and execute payloads as Gateway v1 REST
//! sequentially, while Gateway WS v2 adds concurrent per-connection request/response multiplexing
//! via a client-supplied correlation `id`.

use std::boxed::Box;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  error::GatewayResponse,
  gateway::{execute::GatewayExecute, query::GatewayQuery},
};

/// Gateway WS v1 response envelope (identical to [`GatewayResponse`]).
pub type WsGatewayResponse<T> = GatewayResponse<T>;

/// Gateway WS v2 concurrent response envelope (correlated via `GatewayResponse::id`).
pub type WsV2GatewayResponse<T> = GatewayResponse<T>;

/// Client-to-server request frame on Gateway Execution WS v1 (`/gateway/v1/ws`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum WsGatewayRequest {
  /// Gateway v1 query (`{"query": {"type": "...", ...}}`).
  Query(GatewayQuery),
  /// Gateway v1 signed execute (`{"execute": {"place_order": ...}}`).
  Execute(Box<GatewayExecute>),
}

/// Client-to-server multiplexed request frame on Gateway Execution WS v2 (`/gateway/ws/v2`).
///
/// Carries a client-assigned correlation `id` alongside either a `query` or `execute` payload so
/// multiple requests can execute concurrently over one connection. Deserialization supports
/// arbitrary JSON key ordering (`query`/`execute` before or after `id`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsV2GatewayRequest {
  /// Client-chosen request correlation identifier echoed in [`WsV2GatewayResponse::id`].
  id: u64,
  /// Underlying query or execute operation.
  request: WsGatewayRequest,
}

impl WsV2GatewayRequest {
  /// Creates a multiplexed WS v2 query request.
  #[inline]
  pub const fn query(id: u64, query: GatewayQuery) -> Self {
    Self {
      id,
      request: WsGatewayRequest::Query(query),
    }
  }

  /// Creates a multiplexed WS v2 signed execute request.
  #[inline]
  pub fn execute(id: u64, execute: GatewayExecute) -> Self {
    Self {
      id,
      request: WsGatewayRequest::Execute(Box::new(execute)),
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use packvec::Utf8Bytes;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for WsV2GatewayRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(2))?;
      map.serialize_entry("id", &self.id)?;
      match &self.request {
        WsGatewayRequest::Query(q) => map.serialize_entry("query", q)?,
        WsGatewayRequest::Execute(e) => map.serialize_entry("execute", e)?,
      }
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsV2GatewayRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct WsV2GatewayRequestVisitor;

      impl<'de> Visitor<'de> for WsV2GatewayRequestVisitor {
        type Value = WsV2GatewayRequest;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Gateway WS v2 request object with `id` and `query` or `execute`")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut id: Option<u64> = None;
          let mut request: Option<WsGatewayRequest> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "id" => {
                if id.is_some() {
                  return Err(A::Error::duplicate_field("id"));
                }
                id = Some(map.next_value()?);
              }
              "query" => {
                if request.is_some() {
                  return Err(A::Error::custom(
                    "duplicate or conflicting `query`/`execute` field in WS v2 request",
                  ));
                }
                request = Some(WsGatewayRequest::Query(map.next_value()?));
              }
              "execute" => {
                if request.is_some() {
                  return Err(A::Error::custom(
                    "duplicate or conflicting `query`/`execute` field in WS v2 request",
                  ));
                }
                request = Some(WsGatewayRequest::Execute(Box::new(map.next_value()?)));
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["id", "query", "execute"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let id = id.ok_or_else(|| A::Error::missing_field("id"))?;
          let request = request.ok_or_else(|| A::Error::missing_field("query or execute"))?;
          Ok(WsV2GatewayRequest { id, request })
        }
      }

      deserializer.deserialize_map(WsV2GatewayRequestVisitor)
    }
  }
};
