<div align="center">

<h1>nadocurl-types</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**Pure `no_std` wire data models and `serde` codecs for Nado.**

Typed models for Nado's REST and WebSocket APIs with zero HTTP transport, I/O runtime, or cryptographic dependencies.

</div>

---

## What it is

`nadocurl-types` holds the pure Layer 0 wire data models for Nado: strongly-typed identifiers, closed and open enumerations, lossless base-10 / x18 decimals, Gateway/Archive/Trigger REST models (spot, perps, orderbook, funding, subaccount health, isolated positions, NLP), and WebSocket frames.

The crate uses `#![forbid(unsafe_code)]`, supports `no_std` with independent `alloc` and `std`
tiers, and contains no sockets, HTTP client, async runtime, or signing dependencies.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## License

`nadocurl-types` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](../LICENSE-APACHE), [LICENSE-MIT](../LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[github-badge]: https://img.shields.io/badge/github-tidesift%2Fnadocurl-1E3A8A?style=flat-square&logo=github&logoColor=93C5FD&labelColor=0F141C
[crates-badge]: https://img.shields.io/crates/v/nadocurl-types?style=flat-square&logo=rust&logoColor=93C5FD&label=crates.io&labelColor=0F141C&color=2563EB
[docs-badge]: https://img.shields.io/docsrs/nadocurl-types?style=flat-square&logo=docsdotrs&logoColor=93C5FD&label=docs.rs&labelColor=0F141C&color=1D4ED8
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/nadocurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=93C5FD&label=ci&labelColor=0F141C
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/nadocurl?style=flat-square&logo=codecov&logoColor=60A5FA&label=coverage&labelColor=0F141C
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-263449?style=flat-square&labelColor=0F141C

[github-url]: https://github.com/tidesift/nadocurl
[crates-url]: https://crates.io/crates/nadocurl-types
[docs-url]: https://docs.rs/nadocurl-types
[ci-url]: https://github.com/tidesift/nadocurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/nadocurl
