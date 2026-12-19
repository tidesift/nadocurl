<div align="center">

<h1>nadocurl</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**A Sans-I/O Nado API client family for Rust.**

Pure `no_std` wire data models, transport-blind Gateway/Archive/Trigger REST & WebSocket protocol and Ink L2 EIP-712 signing cores, pluggable HTTP & WebSocket drivers, and an optional CLI.

</div>

---

## Introduction

`nadocurl` splits Nado's wire models and protocol logic from I/O using a flat three-crate Sans-I/O
workspace architecture covering cross-margin spot & perpetuals, money markets, isolated positions, NLP Vault, bit-packed Builder Fee order appendix, and Ink L2 EIP-712 signing:

| Crate | Role |
|-------|------|
| [`nadocurl`] | Umbrella facade re-exporting `nadocurl-types`, `nadocurl-proto`, and optional `tidecurl-transport` sync/async HTTP (`ureq` / `reqwest`) and WebSocket (`tungstenite` / `tokio-tungstenite`) clients |
| [`nadocurl-proto`] | Transport-blind Sans-I/O protocol core (endpoint resolution across Gateway/Archive/Trigger/Rewards services, typed REST/WS codecs, 128-bit order appendix codecs, and Ink L2 EIP-712 signing) |
| [`nadocurl-types`] | Pure `no_std` wire data models and `serde` / `strict-serde` codecs for Nado's REST and WebSocket APIs |

## Status

**Pre-release (`0.0.1`).** Under active development; the public API may change before `1.0`.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## Disclaimer

This project is an independent, unofficial open-source SDK developed by the TideSift Authors. It is not affiliated with, endorsed by, sponsored by, or officially connected to Nado or any of its affiliates. All product names, trademarks, and registered trademarks are the property of their respective owners.

This software is provided "as is" and "as available", without warranty of any kind, express or implied, including but not limited to warranties of merchantability, fitness for a particular purpose, accuracy, reliability, or uninterrupted operation.

Digital asset, perpetual futures, and derivatives trading involve substantial risk of loss and are not suitable for every user. You are solely responsible for your API credentials, private keys, trading strategies, order execution, risk management, and compliance with Nado's terms of service and applicable laws and regulations in your jurisdiction. Test thoroughly on testnet (where available) or with small amounts before using real funds.

Nothing in this repository constitutes financial, investment, legal, or tax advice. To the maximum extent permitted by applicable law, the authors and contributors shall not be liable for any direct, indirect, incidental, special, consequential, or punitive damages, including trading losses, missed executions, liquidations, or loss of funds or data, arising out of or in connection with the use of or inability to use this software, even if advised of the possibility of such damages.

## License

`nadocurl` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[`nadocurl`]: https://crates.io/crates/nadocurl
[`nadocurl-proto`]: https://crates.io/crates/nadocurl-proto
[`nadocurl-types`]: https://crates.io/crates/nadocurl-types
[github-badge]: https://img.shields.io/badge/github-tidesift%2Fnadocurl-1E3A8A?style=flat-square&logo=github&logoColor=93C5FD&labelColor=0F141C
[crates-badge]: https://img.shields.io/crates/v/nadocurl?style=flat-square&logo=rust&logoColor=93C5FD&label=crates.io&labelColor=0F141C&color=2563EB
[docs-badge]: https://img.shields.io/docsrs/nadocurl?style=flat-square&logo=docsdotrs&logoColor=93C5FD&label=docs.rs&labelColor=0F141C&color=1D4ED8
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/nadocurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=93C5FD&label=ci&labelColor=0F141C
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/nadocurl?style=flat-square&logo=codecov&logoColor=60A5FA&label=coverage&labelColor=0F141C
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-263449?style=flat-square&labelColor=0F141C

[github-url]: https://github.com/tidesift/nadocurl
[crates-url]: https://crates.io/crates/nadocurl
[docs-url]: https://docs.rs/nadocurl
[ci-url]: https://github.com/tidesift/nadocurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/nadocurl
