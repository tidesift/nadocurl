//! Protocol encoding, decoding, signing, endpoint validation, and WebSocket errors for Nado
//! Exchange.

#[cfg(any(feature = "std", feature = "alloc"))]
use nadocurl_types::{ApiError, EnvelopeError, ErrorCode, Utf8Bytes, ws::WsStreamSpec};
use nadocurl_types::{
  InvalidBuilderFeeError, InvalidHexBytesError, InvalidOrderAppendixError, InvalidOrderNonceError,
  InvalidSignatureHexError, InvalidSubaccountNameError,
};
use thiserror::Error;
use tidecurl_utils::EndpointUrlError;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::HttpStatusError;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::JsonError;
use vitrina::View;

/// Identifies which Nado endpoint URL field failed strict RFC 3986 validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointUrlField {
  /// Gateway v1 REST base URL.
  #[view(str = "gateway_v1_url")]
  GatewayV1,
  /// Gateway v2 REST base URL.
  #[view(str = "gateway_v2_url")]
  GatewayV2,
  /// Archive v1 REST base URL.
  #[view(str = "archive_v1_url")]
  ArchiveV1,
  /// Archive v2 REST base URL.
  #[view(str = "archive_v2_url")]
  ArchiveV2,
  /// Trigger Service v1 REST base URL.
  #[view(str = "trigger_v1_url")]
  TriggerV1,
  /// Rewards Service v1 REST base URL.
  #[view(str = "rewards_v1_url")]
  RewardsV1,
  /// Gateway Execution WebSocket v1 URL.
  #[view(str = "gateway_ws_v1_url")]
  GatewayWsV1,
  /// Gateway Execution WebSocket v2 URL.
  #[view(str = "gateway_ws_v2_url")]
  GatewayWsV2,
  /// Subscriptions WebSocket URL (`/gateway/v1/subscribe`).
  #[view(str = "subscriptions_ws_url")]
  SubscriptionsWs,
}

impl core::fmt::Display for EndpointUrlField {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Invalid Nado endpoint URL configuration override.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid {field}: {reason}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EndpointConfigError {
  /// Endpoint field that failed validation.
  field: EndpointUrlField,
  /// Underlying strict RFC 3986 validation failure.
  #[source]
  reason: EndpointUrlError,
}

/// Structured Nado API error response returned by Gateway, Archive, Trigger, or Rewards endpoints.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("HTTP {status}: {error}")]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ApiErrorResponse {
  /// Raw HTTP status code returned by the server.
  status: u16,
  /// Structured Nado API error payload.
  #[source]
  #[view(get(const = false))]
  error: ApiError,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ApiErrorResponse {
  /// Returns the optional numeric Nado [`ErrorCode`].
  #[inline]
  pub const fn code(&self) -> Option<ErrorCode> {
    self.error.code()
  }

  /// Returns the human-readable error message.
  #[inline]
  pub fn message(&self) -> &str {
    self.error.message()
  }

  /// Returns the echoed Gateway `request_type`, if present.
  #[inline]
  pub fn request_type(&self) -> Option<&str> {
    self.error.request_type()
  }

  /// Returns `true` if this error signals IP or wallet rate limiting (`429` or code `1000`).
  #[inline]
  pub const fn is_rate_limit(&self) -> bool {
    self.status == 429
      || match self.error.code() {
        Some(code) => code.is_rate_limit(),
        None => false,
      }
  }

  /// Returns `true` if this error signals signature, linked-signer, or HTTP auth rejection.
  #[inline]
  pub const fn is_auth_error(&self) -> bool {
    self.status == 401
      || self.status == 403
      || match self.error.code() {
        Some(code) => code.is_auth_error(),
        None => false,
      }
  }

  /// Returns `true` if this error signals `2118 InvalidBuilder`.
  #[inline]
  pub const fn is_builder_error(&self) -> bool {
    match self.error.code() {
      Some(code) => code.is_builder_error(),
      None => false,
    }
  }
}

/// Error returned while validating or encoding a Nado REST or WebSocket request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum EncodeError {
  /// JSON serialization failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("json encode error: {0}")]
  Json(#[from] JsonError),
  /// 128-bit `OrderAppendix` violated protocol invariants (version, reserved bits, builder fee,
  /// or isolated/TWAP conflict).
  #[error("{0}")]
  InvalidOrderAppendix(#[from] InvalidOrderAppendixError),
  /// 64-bit `OrderNonce` packing failed range validation.
  #[error("{0}")]
  InvalidOrderNonce(#[from] InvalidOrderNonceError),
  /// 10-bit `BuilderFeeDeciBps` exceeded `1023`.
  #[error("{0}")]
  InvalidBuilderFee(#[from] InvalidBuilderFeeError),
  /// Fixed-width `0x` hex identifier failed validation.
  #[error("{0}")]
  InvalidHexBytes(#[from] InvalidHexBytesError),
  /// Subaccount name suffix exceeded 12 bytes or contained an interior NUL byte.
  #[error("{0}")]
  InvalidSubaccountName(#[from] InvalidSubaccountNameError),
  /// EIP-712 `SignatureHex` failed `0x` even-length hex validation.
  #[error("{0}")]
  InvalidSignatureHex(#[from] InvalidSignatureHexError),
  /// Request parameter violated a Nado protocol invariant.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid request parameter: {0}")]
  InvalidParameter(Utf8Bytes),
}

/// Error returned while decoding a Nado REST or WebSocket response.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum DecodeError {
  /// JSON deserialization failed.
  #[cfg(feature = "serde")]
  #[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
  #[error("json decode error: {0}")]
  Json(#[from] JsonError),
  /// Structured Nado API error response.
  #[error("{0}")]
  Api(#[from] ApiErrorResponse),
  /// Malformed or unexpected `GatewayResponse` envelope structure.
  #[error("{0}")]
  Envelope(#[from] EnvelopeError),
  /// Non-2xx HTTP status with an unstructured response body.
  #[error("{0}")]
  HttpStatus(#[from] HttpStatusError),
  /// Expected UTF-8 payload contained invalid bytes.
  #[error("invalid UTF-8 payload: {0}")]
  InvalidUtf8(Utf8Bytes),
}

/// Error returned by the zero-crypto Nado EIP-712 signing seam.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum SigningError {
  /// 128-bit `OrderAppendix` failed validation before signing.
  #[error("{0}")]
  InvalidOrderAppendix(#[from] InvalidOrderAppendixError),
  /// 64-bit `OrderNonce` failed packing or validation.
  #[error("{0}")]
  InvalidOrderNonce(#[from] InvalidOrderNonceError),
  /// Signer returned an invalid `0x` hex signature.
  #[error("{0}")]
  InvalidSignatureHex(#[from] InvalidSignatureHexError),
  /// Signable payload violated a Nado protocol invariant before signing.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid signable payload: {0}")]
  InvalidParameter(Utf8Bytes),
  /// External cryptographic signer implementation returned an error.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("signer failed: {0}")]
  SignerFailed(Utf8Bytes),
}

/// Server-rejected Subscriptions WebSocket command error carrying optional correlation ID.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("ws server error (id={id:?}): {message}")]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct WsServerError {
  /// Echoed client request ID, if present.
  id: Option<u64>,
  /// Server error diagnostic text.
  #[view(new(into), get(const = false))]
  message: Utf8Bytes,
}

/// Error returned while driving `WsSubscriptionSession` or `WsGatewaySession`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsProtocolError {
  /// Outbound WebSocket frame failed validation or JSON encoding.
  #[error("ws encode error: {0}")]
  Encode(#[from] EncodeError),
  /// Inbound WebSocket frame failed UTF-8 or JSON decoding.
  #[error("ws decode error: {0}")]
  Decode(#[from] DecodeError),
  /// Server rejected a Subscriptions WS command (`{"error": "...", "id": ...}`).
  #[error("{0}")]
  ServerError(#[from] WsServerError),
  /// Private stream requires prior EIP-712 `StreamAuthentication` on the active socket.
  #[error("private stream `{0:?}` requires prior WebSocket authentication")]
  AuthRequired(WsStreamSpec),
  /// Subscriptions WS (`/gateway/v1/subscribe`) requires RFC 7692 `permessage-deflate`
  /// negotiation on the HTTP Upgrade handshake.
  #[error("Nado Subscriptions WebSocket requires RFC 7692 permessage-deflate negotiation")]
  DeflateRequired,
  /// Gateway WS v1 allows only one sequential in-flight request at a time.
  #[error("Gateway WebSocket v1 already has an in-flight request; use v2 for concurrency")]
  SequentialRequestInFlight,
  /// Another outstanding request already uses this caller-supplied identifier.
  #[error("Gateway WebSocket request ID {0} is already outstanding")]
  DuplicateRequestId(u64),
  /// Untagged requests cannot be distinguished by their response envelopes.
  #[error("an indistinguishable untagged Gateway WebSocket request is already outstanding")]
  AmbiguousRequest,
  /// Outstanding requests and undrained outcomes reached the session's fixed limit.
  #[error("Gateway WebSocket outcome capacity reached; drain outcomes before sending")]
  OutcomeCapacity,
  /// A raw Gateway response could not be decoded into the requested typed projection.
  #[cfg(feature = "serde")]
  #[error("Gateway WebSocket response could not be decoded: {0}")]
  GatewayResponse(#[from] std::boxed::Box<crate::ws::session::WsGatewayDecodeFailure>),
  /// Cannot send a request while the WebSocket session is disconnected.
  #[error("WebSocket session is not connected")]
  NotConnected,
}
