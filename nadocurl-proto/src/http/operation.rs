//! Transport-blind Nado HTTP operation trait, encoded request envelope, and response decoders
//! built on `tidecurl_utils`.

#[cfg(any(feature = "std", feature = "alloc"))]
use nadocurl_types::Utf8Bytes;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use nadocurl_types::{ApiError, Empty, EnvelopeError, GatewayResponse, rewards::RewardsResponse};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use serde::de::DeserializeOwned;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{EncodedBody, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::{
  HttpStatusError, JsonCodec,
  http::{is_success_status, trim_ascii_whitespace},
};
use vitrina::View;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use crate::error::{ApiErrorResponse, DecodeError, EncodeError};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{network::EndpointService, rate_limit::RateLimitBucket};

/// Authentication class required by a Nado REST operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum AuthRequirement {
  /// Public unauthenticated read endpoint (Gateway queries, Gateway v2, Archive, Rewards).
  #[view(str = "public")]
  Public,
  /// Requires an EIP-712 signature embedded inside the JSON request body (Gateway executes,
  /// Trigger executes, and `list_trigger_orders`).
  #[view(str = "eip712-signed")]
  Eip712Signed,
}

/// Transport-blind serialized Nado HTTP request ready for transport dispatch.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "transport-blind HTTP request carries full routing, auth, and rate-limit metadata"
      )
    )
  ),
  get(const, attrs(inline))
)]
pub struct EncodedRequest {
  /// Target logical Nado REST service.
  service: EndpointService,
  /// HTTP method (`GET` or `POST`).
  method: HttpMethod,
  /// Relative path and optional query string joined onto `Endpoints::base_url_for(service)`.
  #[view(get(const = false))]
  path_and_query: Utf8Bytes,
  /// Serialized HTTP request body (`EncodedBody::Empty` or `EncodedBody::Json`).
  body: EncodedBody,
  /// Authentication requirement for this operation.
  auth: AuthRequirement,
  /// Rate-limit accounting bucket (`StandardIp`, `EdgeIp`, or `WalletExecute`).
  bucket: RateLimitBucket,
  /// Weight charged against `bucket`.
  weight: u32,
  /// Whether retrying on transport ambiguity is safe without deduplication.
  idempotent: bool,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl EncodedRequest {
  /// Returns `true` if this request carries an EIP-712 signed payload.
  #[inline]
  pub const fn requires_eip712_signature(&self) -> bool {
    matches!(self.auth, AuthRequirement::Eip712Signed)
  }
}

/// Transport-blind Nado REST operation encoding requests and decoding responses through a
/// pluggable [`JsonCodec`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub trait HttpOperation {
  /// Strongly-typed response decoded on success.
  type Response;

  /// Validates invariants and encodes this operation into an [`EncodedRequest`].
  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError>;

  /// Decodes an HTTP response `(status, body)` into [`Self::Response`] or a structured
  /// [`DecodeError`].
  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError>;
}

/// Decodes a non-2xx Nado HTTP response into [`DecodeError::Api`] (when the body matches
/// `GatewayResponse` failure or `RewardsResponse` error) or [`DecodeError::HttpStatus`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_nado_error<C: JsonCodec>(status: u16, body: &[u8], codec: &C) -> DecodeError {
  let trimmed = trim_ascii_whitespace(body);
  if !trimmed.is_empty() {
    if let Ok(env) = codec.decode_slice::<GatewayResponse<Empty>>(trimmed)
      && let Err(EnvelopeError::Api(api_err)) = env.into_optional_data()
    {
      return DecodeError::Api(ApiErrorResponse::new(status, api_err));
    }
    if let Ok(rewards) = codec.decode_slice::<RewardsResponse<Empty>>(trimmed)
      && let Some(msg) = rewards.error()
    {
      return DecodeError::Api(ApiErrorResponse::new(
        status,
        ApiError::new(None, Utf8Bytes::copy_from_str(msg)),
      ));
    }
  }
  DecodeError::HttpStatus(HttpStatusError::from_bytes(status, body))
}

/// Decodes a uniform Nado `GatewayResponse<T>` (`{"status": "success"|"failure", "data"?, ...}`),
/// requiring `data` to be present on success.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_gateway_response<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_nado_error(status, body, codec));
  }
  let envelope: GatewayResponse<T> = codec.decode_slice(body)?;
  envelope.into_data().map_err(|err| match err {
    EnvelopeError::Api(api_err) => DecodeError::Api(ApiErrorResponse::new(status, api_err)),
    other => DecodeError::Envelope(other),
  })
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
pub(crate) fn decode_gateway_optional_response<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<Option<T>, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_nado_error(status, body, codec));
  }
  let envelope: GatewayResponse<T> = codec.decode_slice(body)?;
  envelope.into_optional_data().map_err(|err| match err {
    EnvelopeError::Api(api_err) => DecodeError::Api(ApiErrorResponse::new(status, api_err)),
    other => DecodeError::Envelope(other),
  })
}

/// Decodes a void Nado `GatewayResponse<Empty>` where `"data"` may be omitted, `null`, or `{}`.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_gateway_void<C: JsonCodec>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<Empty, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_nado_error(status, body, codec));
  }
  let envelope: GatewayResponse<Empty> = codec.decode_slice(body)?;
  envelope
    .into_optional_data()
    .map(|opt| opt.unwrap_or(Empty))
    .map_err(|err| match err {
      EnvelopeError::Api(api_err) => DecodeError::Api(ApiErrorResponse::new(status, api_err)),
      other => DecodeError::Envelope(other),
    })
}

/// Decodes a direct JSON response (used by Gateway v2 and Archive v1 endpoints).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_plain_json<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_nado_error(status, body, codec));
  }
  codec.decode_slice(body).map_err(DecodeError::from)
}

/// Decodes a Nado Rewards Service `RewardsResponse<T>` envelope.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_rewards_response<C: JsonCodec, T: DeserializeOwned + Clone>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_nado_error(status, body, codec));
  }
  let envelope: RewardsResponse<T> = codec.decode_slice(body)?;
  if let Some(msg) = envelope.error() {
    return Err(DecodeError::Api(ApiErrorResponse::new(
      status,
      ApiError::new(None, Utf8Bytes::copy_from_str(msg)),
    )));
  }
  envelope
    .data()
    .cloned()
    .ok_or(DecodeError::Envelope(EnvelopeError::MissingData))
}
