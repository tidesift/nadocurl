# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

## 0.0.2 (2026-12-28)

### Fixed

- Align `nadocurl-types`, `nadocurl-proto`, and `nadocurl` wire models, routes, and transport defaults with live Nado Ink Mainnet and Ink Sepolia Testnet endpoints under `strict-serde`:
  - `nadocurl-types`: add `TradingStatus::{SoftReduceOnly, NotTradable}`, `ProductType::Perp` alias `"perpetual"`, `WsStreamType::Default` / `WsStreamSpec::Default`, transparent `WsSubscriptionsList`, untagged `WsGatewayRequest` / `WsV2GatewayRequest` (with `CancelOrdersExecute` / `CancelProductOrdersExecute` `id`), nested `SubaccountOrders::product_orders`, `NlpPool::open_orders`, `OpenOrder::id`, `SpotBalanceAmount::last_cumulative_funding_x18`, `SpotBalance`-typed `NlpLockedBalances`, address-list `OrderSigners`, `DynamicFeeQuoteKind` / `DynamicFeeQuote`, numeric-or-string `Decimal` deserialization for V2 REST (`V2Asset`, `V2OrderBook`, `V2Ticker`, `V2Trade` Unix-second timestamps, and `V2Contract` open-interest/funding-interval fields), live Archive v1 schemas (`ArchiveBalance`, `ArchiveBalancePair`, `ArchiveProduct`, `IndexedTxPayload`, `EventsLimit`, `OraclePricesResponse`, `PerpPricesResponse`, `MarketSnapshotsQuery`, `MarketSnapshotsResponse`, `IsolatedSubaccountsResponse`, `PortfolioResponse`, `SequencerBacklog` `backlog` tag and throughput fields, `NlpSnapshot` mint/burn quote totals, and extra fields on `MatchEvent`, `HistoricalOrder`, `SubaccountEvent`, `FundingRate`, and `MarketSnapshot`), and live Rewards v1 schemas (`RewardsQuery`, `RewardsSummary`, `PointsLeaderboardResponse`, and `XStockMetadata`).
  - `nadocurl-proto`: route `GetV2Tickers`, `GetV2Contracts`, and `GetV2Trades` to `EndpointService::ArchiveV2`, rewrite `EdgeQuery` payloads to Nado's `cached_*` query variants on `/edge/query`, switch `GetRewardsSummary` and `GetPointsLeaderboard` to `POST /rewards/v1` and `GetXStocksMetadata` to `GET /rewards/v1/xstocks/markets`, fix Legacy/DirectTokyo `RewardsV1` base URLs, and align `WsGatewaySession` v2 with untagged JSON frames and embedded execute correlation IDs.
  - `nadocurl`: attach `Accept-Encoding: deflate` by default in `ReqwestHttpClient` constructors when callers do not configure `Accept-Encoding`, satisfying Nado's WAF requirement without requiring response decompression.

### Changed

- **Breaking:** `WsGatewaySession` no longer implements `Clone`; `poll_outbound` marks requests handed to the transport, and duplicate IDs or overlapping ambiguous requests are rejected. When multiple requests are outstanding, `next_response()` returns `RawResponseRequired`: use `client.next_raw_response(None)?.expect("frame")` for sync clients or `client.next_raw_response().await?` for async clients, inspect `reply.request()`, then project with `reply.decode::<PlaceOrderResponse, _>(&codec)`. Batch projections return `UseDecodeBatch` with the original reply recoverable through `into_parts()`; call `reply.decode_batch(&codec)` for positional results. After a terminal error, drain `session_mut().poll_outcome()` for `NotSent` or `Unknown` outcomes.
- **Breaking:** Gateway WebSocket clients' `into_transport()` returns `Result` and retains the client when requests or outcomes remain; `into_parts()` settles pending requests and retains the session. Async idle reads drive ping and timeout deadlines, and their transports must support cancellation-safe reads.
- **Breaking:** Decimal parsing and serde retain exact input precision, including exponent notation, and reject unrepresentable values or floating-point-only adapters instead of rounding.
- `HttpClientError::disposition()` distinguishes local `NotSent`, an uncertain `Unknown`, and a venue rejection `Answer`; failed responses retain their raw details. Nado internal error code `5000` is `Unknown`, including in HTTP 200 responses.
- **Breaking:** Trigger history retains flat and nested criteria, textual and OTC pending statuses, optional leverage, and millisecond timestamps; Archive matches and trigger history now use `RecordedOrder`, whose appendix may be absent. Trigger-history cursors serialize as numeric Unix seconds.
- **Breaking** `WithdrawCollateralV2::new` now requires a destination. Use `EvmAddress::ZERO` for the owner. The signed appendix is zero. Set any unsigned fee cap with `WithdrawCollateralV2Execute::with_max_fee_x18`. Both withdrawal V2 types reject unknown fields to prevent losing a misplaced fee cap.
- **Breaking** `TransferQuoteV2` aliases `TransferQuote`. Use the `TransferQuote` variants of `Eip712PrimaryType` and `NadoSignPayload` for both versions. `sign_transfer_quote_v2` and `TransferQuoteV2Execute::new` require a final `max_fee_x18` argument outside the signed transaction. The shared transaction and V2 execute reject unknown fields.
- **Breaking** `AddOrderSigner::signer()` and `DeleteOrderSigner::signer()` return the full 32-byte `Subaccount` field. Constructors accept an `EvmAddress` and append twelve zero bytes. Use `signer().owner()` for the address.
- **Breaking:** Trigger price conditions and dependencies now use the nested venue shape; dependency updates take old and new digests. Trigger placement returns the digest and echoed ID, and cancellation responses retain optional details.
- Correct Gateway query boolean and simulation transaction representations and account for simulation pre-state weight.
- **Breaking:** Candlestick stream timestamps are raw `i64` values; liquidation events expose `product_ids()` for all affected products. Fill and position-change subscriptions no longer require authentication.
- **Breaking:** Batch placement returns `PlaceOrdersResponse` with a result for each submitted position; missing and contradictory results are reported as unknown. Gateway cancellations are no longer marked safe to retry.
- **Breaking:** Withdrawal v1 and v2 amounts now use `gateway::TokenAmount::from_raw`, in the underlying token's smallest units, instead of `U128X18`; wallet weights follow the `spot_leverage` option.
- **Breaking:** Preserve the full HTTP response (status, version, headers, and raw body on decode failure) in `nadocurl::http`:
  - `SyncHttpClient::execute`, `SyncHttpClient::execute_with_codec`, `AsyncHttpClient::execute`, and `AsyncHttpClient::execute_with_codec` now return `Result<http::Response<Op::Response>, HttpClientError<T::Error>>` (call `.into_body()` for the decoded payload).
  - `HttpClientError::Decode` now wraps `FailedResponse<DecodeError>` (re-exported at `nadocurl::FailedResponse` and `nadocurl::http::FailedResponse`) via `RawHttpResponse::decode_with`; bare `DecodeError` no longer converts into `HttpClientError`.
  - `parse_response_headers` now takes `&http::HeaderMap` instead of `&RawHttpResponse`, allowing callers to parse Nado rate-limit headers from both successful `http::Response` values and failed `FailedResponse` responses.
  - `send_encoded` is unchanged.

### Added

- Add zero-secret live public wire verification (`nadocurl/tests/live_wire.rs`, `.github/workflows/live-public.yml`) under `strict-serde` across sync (`ureq`), async (`reqwest`), and sync/async WebSockets (`tungstenite`, `tokio-tungstenite`) on Nado Ink Mainnet and Ink Sepolia Testnet, paired with an offline exhaustive `HttpOperation` coverage guard (`nadocurl/tests/live_coverage_guard.rs`) and sanitized offline wire regression fixtures (`nadocurl-types/tests/live_fixtures.rs`).
- Initialize the three-crate `nadocurl` workspace (`nadocurl-types`, `nadocurl-proto`, `nadocurl`) and CI workflows.
- Implement Layer 0 `nadocurl-types` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, native `packvec` `ThinVec<T>` & `Utf8Bytes`, `vitrina::View`, lossless `Decimal` + `I128X18`/`U128X18` fixed-point types, `serde`, and `strict-serde`) covering 32-byte subaccounts, 128-bit bit-packed `OrderAppendix` with Builder Fee attribution, 64-bit `OrderNonce`, Gateway v1/v2, Archive, Trigger, Rewards, and WebSocket v1/v2 & Subscriptions models with offline unit tests.
- Implement Layer 1A `nadocurl-proto` on `tidecurl-utils` (`no_std` core + independent `alloc`/`std` tiers, `#![forbid(unsafe_code)]`) providing multi-tier Ink Mainnet/Sepolia endpoint validation, dual-window IP/Edge/Wallet rate-limit tracking, zero-crypto EIP-712 per-product/endpoint signing seams, transport-blind Gateway v1/v2, Archive v1, Trigger v1, and Rewards v1 `HttpOperation`s, deterministic `L2BookState`, and Subscriptions/Gateway WebSocket session state machines with mandatory RFC 7692 `permessage-deflate` enforcement.
- Implement Layer 2 HTTP and WebSocket clients in `nadocurl` built on `tidecurl-transport` (`0.0.1`), gated behind optional features (`transport`, `ureq`, `reqwest`, `tungstenite`, `tokio-tungstenite`):
  - `nadocurl::http`: `SyncHttpClient<T>`, `AsyncHttpClient<T>`, `UreqHttpClient`, `ReqwestHttpClient`, `build_raw_request`, `parse_response_headers`, and `HttpClientError<E>` routing Gateway v1/v2, Archive v1, Trigger v1, and Rewards v1 operations across Unified, Legacy, and Direct Tokyo endpoint tiers.
  - `nadocurl::ws`: `SyncWsClient<T>`, `AsyncWsClient<T>`, `SyncGatewayWsClient<T>`, `AsyncGatewayWsClient<T>`, concrete `Tungstenite*` / `TokioTungstenite*` aliases, `WsClientOptions`, `build_connect_options`, and `WsClientError<E>` driving Nado Subscriptions WS (`/gateway/v1/subscribe` with mandatory RFC 7692 `permessage-deflate` header negotiation) and Gateway Execution WS v1/v2 (`/gateway/v1/ws` & `/gateway/ws/v2`) with automatic RFC 6455 Ping/Pong and monotonic heartbeat timers.
