//! Synchronous and asynchronous HTTP clients for Nado Gateway v1/v2, Archive v1, Trigger v1, and
//! Rewards v1 REST APIs built on [`tidecurl_transport`] and [`nadocurl_proto`].

use nadocurl_proto::{
  DecodeError, EncodeError, EncodedRequest, EndpointConfigError, EndpointOptions, EndpointTier,
  Endpoints, Environment, NadoResponseHeaders,
};
#[cfg(feature = "serde")]
use nadocurl_proto::{DefaultJsonCodec, HttpOperation, JsonCodec};
pub use tidecurl_transport::FailedResponse;
#[cfg(any(feature = "ureq", feature = "reqwest"))]
use tidecurl_transport::HttpClientOptions;
#[cfg(feature = "reqwest")]
use tidecurl_transport::ReqwestTransport;
#[cfg(feature = "ureq")]
use tidecurl_transport::UreqTransport;
#[cfg(feature = "serde")]
use tidecurl_transport::http_types::Response;
use tidecurl_transport::{
  AsyncHttpTransport, HttpOptionsError, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
  http_types::{HeaderMap, header::CONTENT_TYPE},
};
use vitrina::View;

/// Error returned by [`SyncHttpClient`] and [`AsyncHttpClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum HttpClientError<E> {
  /// Nado endpoint configuration validation failed.
  #[error("invalid Nado endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// HTTP transport option or header validation failed.
  #[error("invalid HTTP client options or header: {0}")]
  Options(#[from] HttpOptionsError),

  /// Encoding the Nado HTTP operation failed before any network I/O.
  #[error("failed to encode Nado HTTP request: {0}")]
  Encode(#[from] EncodeError),

  /// The backing HTTP transport failed (DNS, TCP, TLS, timeout, or I/O error).
  #[error("HTTP transport failed: {0}")]
  Transport(#[source] E),

  /// Decoding the HTTP response status or body failed, retaining the full raw HTTP response.
  #[error("failed to decode Nado HTTP response: {0}")]
  Decode(#[from] FailedResponse<DecodeError>),
}

/// What is known about a failed HTTP operation's effect on the venue.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
#[non_exhaustive]
pub enum HttpDisposition {
  /// The request was rejected locally before it was handed to the transport.
  NotSent,
  /// The transport received the request, but its effect cannot be determined from the response.
  Unknown,
  /// The venue returned a structured rejection. The error retains the full response.
  Answer,
}

impl<E> HttpClientError<E> {
  /// Classifies the operation without implying that it is safe to repeat.
  ///
  /// Transport failures, malformed responses, server errors, and timeout responses are
  /// indeterminate after handoff. Structured rejections retain their raw response in
  /// [`HttpClientError::Decode`].
  pub fn disposition(&self) -> HttpDisposition {
    match self {
      Self::EndpointConfig(_) | Self::Options(_) | Self::Encode(_) => HttpDisposition::NotSent,
      Self::Transport(_) => HttpDisposition::Unknown,
      Self::Decode(failed) => match failed.error() {
        DecodeError::Api(api) => {
          let status = failed.response().status_code();
          let code = api.code().map(|code| code.get());
          let message = api.message().to_ascii_lowercase();
          if status == 408
            || status >= 500
            || code.is_some_and(|code| code == 408 || code == 5000 || (500..600).contains(&code))
            || message.contains("timeout")
            || message.contains("timed out")
          {
            HttpDisposition::Unknown
          } else {
            HttpDisposition::Answer
          }
        }
        _ => HttpDisposition::Unknown,
      },
    }
  }
}

/// Converts a protocol-layer [`EncodedRequest`] into a wire-ready [`RawHttpRequest`] targeting
/// `endpoints`.
///
/// Resolves the target base URL across Gateway v1/v2, Archive v1/v2, Trigger v1, and Rewards v1,
/// and attaches `Content-Type` whenever the request carries a body.
pub fn build_raw_request(
  endpoints: &Endpoints,
  request: EncodedRequest,
) -> Result<RawHttpRequest, HttpOptionsError> {
  let method = request.method();
  let url = endpoints.resolve_url(request.service(), request.path_and_query());
  let body = request.body().clone();
  let content_type = body.content_type();

  let mut raw = RawHttpRequest::new(method, url.as_str()).with_body(body);
  if let Some(ct) = content_type {
    raw = raw.try_with_header(CONTENT_TYPE.as_str(), ct)?;
  }
  Ok(raw)
}

/// Extracts Nado rate-limit response headers (`Retry-After`, `X-RateLimit-Remaining`,
/// `X-RateLimit-Reset`) from an HTTP [`HeaderMap`].
///
/// Accepts `response.headers()` from either a successful
/// [`http::Response`](tidecurl_transport::http_types::Response) or a failed
/// [`FailedResponse::response`].
pub fn parse_response_headers(headers: &HeaderMap) -> NadoResponseHeaders {
  NadoResponseHeaders::parse(
    headers
      .iter()
      .filter_map(|(name, value)| value.to_str().ok().map(|v| (name.as_str(), v))),
  )
}

/// Synchronous Nado HTTP client backed by any [`SyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct SyncHttpClient<T> {
  endpoints: Endpoints,
  transport: T,
}

impl<T> SyncHttpClient<T> {
  /// Constructs a client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      transport,
    }
  }

  /// Constructs a client targeting the canonical Unified URLs of `environment` using `transport`.
  #[inline]
  pub fn official(environment: Environment, transport: T) -> Self {
    Self::new(Endpoints::for_environment(environment), transport)
  }

  /// Constructs a client targeting the canonical URLs of `(environment, tier)` using `transport`.
  #[inline]
  pub fn official_with_tier(environment: Environment, tier: EndpointTier, transport: T) -> Self {
    Self::new(
      Endpoints::for_environment_and_tier(environment, tier),
      transport,
    )
  }

  /// Validates `options` and constructs a client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Returns the validated Nado [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: SyncHttpTransport> SyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] synchronously and returns the raw response.
  pub fn send_encoded(
    &self,
    request: EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request)?;
    self.transport.send(raw).map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using the default JSON codec,
  /// preserving HTTP status, version, and headers in [`http::Response`](Response).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_with_codec(operation, &DefaultJsonCodec::default())
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using a custom [`JsonCodec`],
  /// preserving HTTP status, version, and headers in [`http::Response`](Response).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let response = self.send_encoded(encoded)?;
    response
      .decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))
      .map_err(HttpClientError::from)
  }
}

/// Asynchronous Nado HTTP client backed by any [`AsyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct AsyncHttpClient<T> {
  endpoints: Endpoints,
  transport: T,
}

impl<T> AsyncHttpClient<T> {
  /// Constructs an async client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      transport,
    }
  }

  /// Constructs an async client targeting the canonical Unified URLs of `environment` using
  /// `transport`.
  #[inline]
  pub fn official(environment: Environment, transport: T) -> Self {
    Self::new(Endpoints::for_environment(environment), transport)
  }

  /// Constructs an async client targeting the canonical URLs of `(environment, tier)` using
  /// `transport`.
  #[inline]
  pub fn official_with_tier(environment: Environment, tier: EndpointTier, transport: T) -> Self {
    Self::new(
      Endpoints::for_environment_and_tier(environment, tier),
      transport,
    )
  }

  /// Validates `options` and constructs an async client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Returns the validated Nado [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: AsyncHttpTransport> AsyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] asynchronously and returns the raw response.
  pub async fn send_encoded(
    &self,
    request: EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request)?;
    self
      .transport
      .send(raw)
      .await
      .map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using the default
  /// JSON codec, preserving HTTP status, version, and headers in [`http::Response`](Response).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self
      .execute_with_codec(operation, &DefaultJsonCodec::default())
      .await
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using a custom
  /// [`JsonCodec`], preserving HTTP status, version, and headers in [`http::Response`](Response).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let response = self.send_encoded(encoded).await?;
    response
      .decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))
      .map_err(HttpClientError::from)
  }
}

/// Blocking Nado HTTP client backed by [`tidecurl_transport::UreqTransport`].
#[cfg(feature = "ureq")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "ureq"))))]
pub type UreqHttpClient = SyncHttpClient<UreqTransport>;

#[cfg(feature = "ureq")]
impl UreqHttpClient {
  /// Creates a blocking `ureq` client targeting Nado Ink Mainnet (Unified tier) with default
  /// transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Creates a blocking `ureq` client targeting Nado Ink Sepolia Testnet (Unified tier) with
  /// default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Creates a blocking `ureq` client targeting `environment` (Unified tier) with default
  /// transport settings.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::official(environment, UreqTransport::new())
  }

  /// Creates a blocking `ureq` client targeting `(environment, tier)` with default transport
  /// settings.
  #[inline]
  pub fn for_environment_and_tier(environment: Environment, tier: EndpointTier) -> Self {
    Self::official_with_tier(environment, tier, UreqTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `ureq` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = UreqTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}

/// Asynchronous Nado HTTP client backed by [`tidecurl_transport::ReqwestTransport`].
///
/// Nado's WAF requires `Accept-Encoding` to include `gzip`, `br`, or `deflate` on v1 endpoints.
/// Because `tidecurl-transport`'s `reqwest` build leaves automatic decompression disabled, the
/// [`ReqwestHttpClient`] constructors attach `Accept-Encoding: deflate` by default whenever the
/// caller has not configured `Accept-Encoding` explicitly.
#[cfg(feature = "reqwest")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "reqwest"))))]
pub type ReqwestHttpClient = AsyncHttpClient<ReqwestTransport>;

#[cfg(feature = "reqwest")]
fn reqwest_options_with_accept_encoding(http: &HttpClientOptions) -> HttpClientOptions {
  use tidecurl_transport::http_types::{HeaderValue, header::ACCEPT_ENCODING};

  if http.default_headers().contains_key(ACCEPT_ENCODING) {
    http.clone()
  } else {
    http
      .clone()
      .with_header(ACCEPT_ENCODING, HeaderValue::from_static("deflate"))
  }
}

#[cfg(feature = "reqwest")]
impl ReqwestHttpClient {
  /// Creates an async `reqwest` client targeting Nado Ink Mainnet (Unified tier) with default
  /// transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Creates an async `reqwest` client targeting Nado Ink Sepolia Testnet (Unified tier) with
  /// default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Creates an async `reqwest` client targeting `environment` (Unified tier) with default
  /// transport settings.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::for_environment_and_tier(environment, EndpointTier::Unified)
  }

  /// Creates an async `reqwest` client targeting `(environment, tier)` with default transport
  /// settings.
  #[inline]
  pub fn for_environment_and_tier(environment: Environment, tier: EndpointTier) -> Self {
    let http = reqwest_options_with_accept_encoding(&HttpClientOptions::new());
    let transport = ReqwestTransport::from_options(&http)
      .expect("default ReqwestTransport options with Accept-Encoding header must be valid");
    Self::official_with_tier(environment, tier, transport)
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `reqwest` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let http = reqwest_options_with_accept_encoding(http);
    let transport = ReqwestTransport::from_options(&http)?;
    Ok(Self::new(endpoints, transport))
  }
}
