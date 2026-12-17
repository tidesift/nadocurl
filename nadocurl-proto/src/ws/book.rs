//! Deterministic Nado L2 order book state built on `tidecurl_utils::L2Book` with REST
//! `market_liquidity` snapshot seeding and `book_depth` nanosecond timestamp continuity checks.

use std::vec::Vec;

use nadocurl_types::{
  I128X18, ProductId, TimestampNs,
  gateway::query::OrderBook,
  ws::{WsBookDepthEvent, WsEvent},
};
use tidecurl_utils::L2Book;
use vitrina::View;

/// Outcome of applying a Nado order book snapshot or `book_depth` delta onto [`L2BookState`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum BookApplyOutcome {
  /// Full REST `market_liquidity` snapshot replaced the local book.
  AppliedSnapshot,
  /// Incremental `book_depth` delta chained contiguously and updated the local book.
  AppliedDelta,
  /// Delta was older than or equal to the already-applied snapshot/delta timestamp and ignored.
  IgnoredStale,
  /// Nanosecond timestamp discontinuity detected; local book was cleared and caller must
  /// re-snapshot via `market_liquidity`.
  TimestampGap {
    /// Expected predecessor `max_timestamp` (or snapshot timestamp).
    expected_prev: TimestampNs,
    /// Received `last_max_timestamp` on the incoming delta.
    received_prev: TimestampNs,
  },
  /// No REST snapshot has been applied yet; delta ignored until initialized.
  AwaitingSnapshot,
  /// Snapshot or event belonged to a different product or non-book stream.
  IgnoredOther,
}

/// Deterministic local L2 order book state for a single Nado [`ProductId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L2BookState {
  product_id: ProductId,
  book: L2Book<I128X18, I128X18>,
  last_max_timestamp: Option<TimestampNs>,
  awaiting_bridge_delta: bool,
}

impl L2BookState {
  /// Creates an unsynchronized [`L2BookState`] for `product_id`.
  #[inline]
  pub const fn new(product_id: ProductId) -> Self {
    Self {
      product_id,
      book: L2Book::new(),
      last_max_timestamp: None,
      awaiting_bridge_delta: false,
    }
  }

  /// Returns the [`ProductId`] tracked by this book.
  #[inline]
  pub const fn product_id(&self) -> ProductId {
    self.product_id
  }

  /// Returns a shared reference to the underlying [`L2Book`].
  #[inline]
  pub const fn book(&self) -> &L2Book<I128X18, I128X18> {
    &self.book
  }

  /// Returns the last applied [`TimestampNs`], or `None` before initialization or after a gap
  /// reset.
  #[inline]
  pub const fn last_max_timestamp(&self) -> Option<TimestampNs> {
    self.last_max_timestamp
  }

  /// Returns `true` when the book holds an initialized snapshot with no unrecovered gap.
  #[inline]
  pub const fn is_synced(&self) -> bool {
    self.last_max_timestamp.is_some()
  }

  /// Clears all levels and resets synchronization state.
  #[inline]
  pub fn reset(&mut self) {
    self.book.clear();
    self.last_max_timestamp = None;
    self.awaiting_bridge_delta = false;
  }

  /// Replaces the local book with a full REST `market_liquidity` [`OrderBook`] snapshot.
  ///
  /// Returns [`BookApplyOutcome::IgnoredOther`] if `snapshot.product_id()` is present and does
  /// not match `self.product_id`.
  pub fn apply_snapshot(&mut self, snapshot: &OrderBook) -> BookApplyOutcome {
    if let Some(pid) = snapshot.product_id()
      && pid != self.product_id
    {
      return BookApplyOutcome::IgnoredOther;
    }
    self.book.replace_snapshot(
      snapshot.bids().iter().map(|&[p, s]| (p, s)),
      snapshot.asks().iter().map(|&[p, s]| (p, s)),
      |size| size.is_positive(),
    );
    self.last_max_timestamp = Some(snapshot.timestamp());
    self.awaiting_bridge_delta = true;
    BookApplyOutcome::AppliedSnapshot
  }

  /// Applies an incremental `book_depth` WebSocket delta, checking nanosecond timestamp
  /// continuity via `last_max_timestamp` / `min_timestamp`.
  pub fn apply_delta(&mut self, delta: &WsBookDepthEvent) -> BookApplyOutcome {
    if delta.product_id() != self.product_id {
      return BookApplyOutcome::IgnoredOther;
    }
    let Some(last_ts) = self.last_max_timestamp else {
      return BookApplyOutcome::AwaitingSnapshot;
    };
    if delta.max_timestamp() <= last_ts {
      return BookApplyOutcome::IgnoredStale;
    }

    if self.awaiting_bridge_delta {
      let bridges = delta.min_timestamp() <= last_ts || delta.last_max_timestamp() <= last_ts;
      if !bridges {
        self.reset();
        return BookApplyOutcome::TimestampGap {
          expected_prev: last_ts,
          received_prev: delta.last_max_timestamp(),
        };
      }
    } else if delta.last_max_timestamp() != last_ts {
      self.reset();
      return BookApplyOutcome::TimestampGap {
        expected_prev: last_ts,
        received_prev: delta.last_max_timestamp(),
      };
    }

    self.book.apply_deltas(
      delta.bids().iter().map(|&[p, s]| (p, s)),
      delta.asks().iter().map(|&[p, s]| (p, s)),
      |size| size.is_positive(),
    );
    self.last_max_timestamp = Some(delta.max_timestamp());
    self.awaiting_bridge_delta = false;
    BookApplyOutcome::AppliedDelta
  }

  /// Applies a typed [`WsEvent`] if it is a `BookDepth` update for this product.
  pub fn apply_event(&mut self, event: &WsEvent) -> BookApplyOutcome {
    match event {
      WsEvent::BookDepth(delta) => self.apply_delta(delta),
      _ => BookApplyOutcome::IgnoredOther,
    }
  }

  /// Returns the best bid `(price_x18, qty_x18)`, if any.
  #[inline]
  pub fn best_bid(&self) -> Option<(I128X18, I128X18)> {
    self.book.best_bid().map(|(&p, &s)| (p, s))
  }

  /// Returns the best ask `(price_x18, qty_x18)`, if any.
  #[inline]
  pub fn best_ask(&self) -> Option<(I128X18, I128X18)> {
    self.book.best_ask().map(|(&p, &s)| (p, s))
  }

  /// Returns the inside spread `best_ask - best_bid` (`x18`) when both sides are populated.
  pub fn spread(&self) -> Option<I128X18> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    ask.checked_sub(bid)
  }

  /// Returns the overflow-free arithmetic midpoint `best_bid + (best_ask - best_bid) / 2` (`x18`)
  /// when both sides are populated.
  pub fn mid_price(&self) -> Option<I128X18> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    let diff = ask.raw().checked_sub(bid.raw())?;
    bid.checked_add(I128X18::from_raw(diff / 2))
  }

  /// Returns up to `depth` bid levels ordered highest price first.
  #[inline]
  pub fn top_bids(&self, depth: usize) -> Vec<(I128X18, I128X18)> {
    self.book.top_bids(depth)
  }

  /// Returns up to `depth` ask levels ordered lowest price first.
  #[inline]
  pub fn top_asks(&self, depth: usize) -> Vec<(I128X18, I128X18)> {
    self.book.top_asks(depth)
  }
}
