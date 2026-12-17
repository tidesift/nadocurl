//! Nado dual-window IP, Edge, and Wallet rate-limit accounting built on
//! `tidecurl_utils::SlidingWindowBudget`.
//!
//! Nado enforces concurrent 10-second burst and 1-minute sustained weight limits across three
//! independent buckets:
//! - Standard IP (Gateway v1 & Archive v1): `400 / 10s` and `2_400 / min`
//! - Edge / Cached IP (`/v1/edge/*` & cached Archive price feeds): `2_000 / 10s` and `12_000 / min`
//! - Wallet Execute (`POST /v1/execute` & WS execute): `100 / 10s` and `600 / min`

use core::time::Duration;

use tidecurl_utils::parse_retry_after_secs;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{SlidingWindowBudget, SlidingWindowConfig};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::{
  EDGE_IP_RATE_LIMIT_PER_10S, EDGE_IP_RATE_LIMIT_PER_MIN, ONE_MINUTE_WINDOW_MS,
  STANDARD_IP_RATE_LIMIT_PER_10S, STANDARD_IP_RATE_LIMIT_PER_MIN, TEN_SECOND_WINDOW_MS,
  WALLET_RATE_LIMIT_PER_10S, WALLET_RATE_LIMIT_PER_MIN,
};
use crate::network::{RETRY_AFTER_HEADER, X_RATELIMIT_REMAINING_HEADER, X_RATELIMIT_RESET_HEADER};

/// Logical Nado rate-limit accounting bucket.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum RateLimitBucket {
  /// Standard IP bucket for Gateway v1, Gateway v2, Archive v1, Trigger queries, and Rewards
  /// (`400 / 10s`, `2_400 / min`).
  #[view(str = "standard_ip")]
  StandardIp,
  /// High-throughput cached Edge IP bucket (`/v1/edge/*` and cached Archive prices:
  /// `2_000 / 10s`, `12_000 / min`).
  #[view(str = "edge_ip")]
  EdgeIp,
  /// Per-wallet signed execute bucket (`100 / 10s`, `600 / min`).
  #[view(str = "wallet_execute")]
  WalletExecute,
}

impl core::fmt::Display for RateLimitBucket {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Parsed Nado rate-limit response headers (`Retry-After`, `X-RateLimit-Remaining`,
/// `X-RateLimit-Reset`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, get(const, attrs(inline)))]
pub struct NadoResponseHeaders {
  /// Optional retry-after backoff duration emitted on HTTP `429` responses.
  retry_after: Option<Duration>,
  /// Optional server-reported remaining allowance in the current window.
  ratelimit_remaining: Option<u32>,
  /// Optional server-reported window reset timestamp or duration in seconds.
  ratelimit_reset_secs: Option<u64>,
}

impl NadoResponseHeaders {
  /// Parses Nado rate-limit headers from any `(name, value)` iterator using ASCII case-insensitive
  /// matching.
  pub fn parse<I, K, V>(headers: I) -> Self
  where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
  {
    let mut out = Self::default();
    for (name, value) in headers {
      let key = name.as_ref();
      let val = value.as_ref().trim();
      if key.eq_ignore_ascii_case(RETRY_AFTER_HEADER) {
        out.retry_after = parse_retry_after_secs(val);
      } else if key.eq_ignore_ascii_case(X_RATELIMIT_REMAINING_HEADER) {
        out.ratelimit_remaining = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case(X_RATELIMIT_RESET_HEADER) {
        out.ratelimit_reset_secs = val.parse::<u64>().ok();
      }
    }
    out
  }
}

/// Atomic dual-window (10-second burst + 1-minute sustained) sliding-window weight budget.
///
/// Acquisition checks both windows before mutating either, so a rejected request never consumes
/// weight from the non-exhausted window.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualWindowBudget {
  burst: SlidingWindowBudget,
  sustained: SlidingWindowBudget,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl DualWindowBudget {
  /// Creates a [`DualWindowBudget`] from explicit burst and sustained [`SlidingWindowConfig`]s.
  #[inline]
  pub const fn new(burst: SlidingWindowConfig, sustained: SlidingWindowConfig) -> Self {
    Self {
      burst: SlidingWindowBudget::new(burst),
      sustained: SlidingWindowBudget::new(sustained),
    }
  }

  /// Creates the canonical Nado Standard IP budget (`400 / 10s`, `2_400 / min`).
  #[inline]
  pub const fn standard_ip() -> Self {
    Self::new(
      SlidingWindowConfig::new(STANDARD_IP_RATE_LIMIT_PER_10S, TEN_SECOND_WINDOW_MS),
      SlidingWindowConfig::new(STANDARD_IP_RATE_LIMIT_PER_MIN, ONE_MINUTE_WINDOW_MS),
    )
  }

  /// Creates the canonical Nado Edge / Cached IP budget (`2_000 / 10s`, `12_000 / min`).
  #[inline]
  pub const fn edge_ip() -> Self {
    Self::new(
      SlidingWindowConfig::new(EDGE_IP_RATE_LIMIT_PER_10S, TEN_SECOND_WINDOW_MS),
      SlidingWindowConfig::new(EDGE_IP_RATE_LIMIT_PER_MIN, ONE_MINUTE_WINDOW_MS),
    )
  }

  /// Creates the canonical Nado Wallet Execute budget (`100 / 10s`, `600 / min`).
  #[inline]
  pub const fn wallet_execute() -> Self {
    Self::new(
      SlidingWindowConfig::new(WALLET_RATE_LIMIT_PER_10S, TEN_SECOND_WINDOW_MS),
      SlidingWindowConfig::new(WALLET_RATE_LIMIT_PER_MIN, ONE_MINUTE_WINDOW_MS),
    )
  }

  /// Returns the burst (10-second) window configuration.
  #[inline]
  pub const fn burst_config(&self) -> SlidingWindowConfig {
    self.burst.config()
  }

  /// Returns the sustained (1-minute) window configuration.
  #[inline]
  pub const fn sustained_config(&self) -> SlidingWindowConfig {
    self.sustained.config()
  }

  /// Returns the minimum remaining weight across both active windows at `now_ms`.
  #[inline]
  pub fn remaining(&mut self, now_ms: u64) -> u32 {
    self
      .burst
      .remaining(now_ms)
      .min(self.sustained.remaining(now_ms))
  }

  /// Returns `true` if `weight` units can be acquired immediately from both windows at `now_ms`.
  #[inline]
  pub fn can_acquire(&mut self, now_ms: u64, weight: u32) -> bool {
    self.retry_after(now_ms, weight).is_none()
  }

  /// Returns `None` if `weight` fits in both windows at `now_ms`, or `Some(wait)` with the longer
  /// required backoff across the burst and sustained windows.
  pub fn retry_after(&mut self, now_ms: u64, weight: u32) -> Option<Duration> {
    let burst_wait = self.burst.retry_after(now_ms, weight);
    let sustained_wait = self.sustained.retry_after(now_ms, weight);
    match (burst_wait, sustained_wait) {
      (None, None) => None,
      (Some(w), None) | (None, Some(w)) => Some(w),
      (Some(a), Some(b)) => Some(a.max(b)),
    }
  }

  /// Atomically consumes `weight` units from both windows at `now_ms`, or leaves both untouched
  /// and returns the required wait [`Duration`].
  pub fn try_acquire(&mut self, now_ms: u64, weight: u32) -> Result<(), Duration> {
    if let Some(wait) = self.retry_after(now_ms, weight) {
      return Err(wait);
    }
    let _ = self.burst.try_acquire(now_ms, weight);
    let _ = self.sustained.try_acquire(now_ms, weight);
    Ok(())
  }

  /// Reconciles both windows with authoritative Nado response headers at `now_ms`.
  pub fn sync_from_headers(&mut self, now_ms: u64, headers: &NadoResponseHeaders) {
    if let Some(retry) = headers.retry_after() {
      let secs = retry.as_secs();
      self.burst.block_for_secs(now_ms, secs);
      self.sustained.block_for_secs(now_ms, secs);
    }
    if let Some(remaining) = headers.ratelimit_remaining() {
      let reset_ms = headers
        .ratelimit_reset_secs()
        .map(|s| s.saturating_mul(1_000));
      self
        .sustained
        .reconcile_server_remaining(now_ms, remaining, reset_ms);
    }
  }

  /// Clears all recorded usage and cooldown state across both windows.
  #[inline]
  pub fn clear(&mut self) {
    self.burst.clear();
    self.sustained.clear();
  }
}

/// Multi-bucket deterministic Nado rate-limit tracker covering Standard IP, Edge IP, and Wallet
/// Execute budgets independently.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitTracker {
  standard_ip: DualWindowBudget,
  edge_ip: DualWindowBudget,
  wallet_execute: DualWindowBudget,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl RateLimitTracker {
  /// Creates a [`RateLimitTracker`] initialized to Nado's documented production limits.
  #[inline]
  pub const fn nado_default() -> Self {
    Self {
      standard_ip: DualWindowBudget::standard_ip(),
      edge_ip: DualWindowBudget::edge_ip(),
      wallet_execute: DualWindowBudget::wallet_execute(),
    }
  }

  /// Creates a [`RateLimitTracker`] with custom per-bucket [`DualWindowBudget`]s.
  #[inline]
  pub const fn new(
    standard_ip: DualWindowBudget,
    edge_ip: DualWindowBudget,
    wallet_execute: DualWindowBudget,
  ) -> Self {
    Self {
      standard_ip,
      edge_ip,
      wallet_execute,
    }
  }

  /// Returns a shared reference to the budget for `bucket`.
  #[inline]
  pub const fn bucket(&self, bucket: RateLimitBucket) -> &DualWindowBudget {
    match bucket {
      RateLimitBucket::StandardIp => &self.standard_ip,
      RateLimitBucket::EdgeIp => &self.edge_ip,
      RateLimitBucket::WalletExecute => &self.wallet_execute,
    }
  }

  /// Returns a mutable reference to the budget for `bucket`.
  #[inline]
  pub const fn bucket_mut(&mut self, bucket: RateLimitBucket) -> &mut DualWindowBudget {
    match bucket {
      RateLimitBucket::StandardIp => &mut self.standard_ip,
      RateLimitBucket::EdgeIp => &mut self.edge_ip,
      RateLimitBucket::WalletExecute => &mut self.wallet_execute,
    }
  }

  /// Returns remaining available weight in `bucket` at `now_ms`.
  #[inline]
  pub fn remaining(&mut self, bucket: RateLimitBucket, now_ms: u64) -> u32 {
    self.bucket_mut(bucket).remaining(now_ms)
  }

  /// Returns `None` if `weight` is immediately available in `bucket`, or `Some(wait)` otherwise.
  #[inline]
  pub fn retry_after(
    &mut self,
    bucket: RateLimitBucket,
    now_ms: u64,
    weight: u32,
  ) -> Option<Duration> {
    self.bucket_mut(bucket).retry_after(now_ms, weight)
  }

  /// Atomically consumes `weight` units from `bucket` at `now_ms`.
  #[inline]
  pub fn try_acquire(
    &mut self,
    bucket: RateLimitBucket,
    now_ms: u64,
    weight: u32,
  ) -> Result<(), Duration> {
    self.bucket_mut(bucket).try_acquire(now_ms, weight)
  }

  /// Reconciles `bucket` with authoritative response headers at `now_ms`.
  #[inline]
  pub fn sync_from_headers(
    &mut self,
    bucket: RateLimitBucket,
    now_ms: u64,
    headers: &NadoResponseHeaders,
  ) {
    self.bucket_mut(bucket).sync_from_headers(now_ms, headers);
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Default for RateLimitTracker {
  #[inline]
  fn default() -> Self {
    Self::nado_default()
  }
}
