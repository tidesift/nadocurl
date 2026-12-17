# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Added

- Initialize the three-crate `nadocurl` workspace (`nadocurl-types`, `nadocurl-proto`, `nadocurl`) and CI workflows.
- Implement Layer 0 `nadocurl-types` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, native `packvec` `ThinVec<T>` & `Utf8Bytes`, `vitrina::View`, lossless `Decimal` + `I128X18`/`U128X18` fixed-point types, `serde`, and `strict-serde`) covering 32-byte subaccounts, 128-bit bit-packed `OrderAppendix` with Builder Fee attribution, 64-bit `OrderNonce`, Gateway v1/v2, Archive, Trigger, Rewards, and WebSocket v1/v2 & Subscriptions models with offline unit tests.
- Implement Layer 1A `nadocurl-proto` on `tidecurl-utils` (`no_std` core + independent `alloc`/`std` tiers, `#![forbid(unsafe_code)]`) providing multi-tier Ink Mainnet/Sepolia endpoint validation, dual-window IP/Edge/Wallet rate-limit tracking, zero-crypto EIP-712 per-product/endpoint signing seams, transport-blind Gateway v1/v2, Archive v1, Trigger v1, and Rewards v1 `HttpOperation`s, deterministic `L2BookState`, and Subscriptions/Gateway WebSocket session state machines with mandatory RFC 7692 `permessage-deflate` enforcement.
