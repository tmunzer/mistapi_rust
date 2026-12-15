# mistapi_rust

An async Rust SDK for Juniper Mist with generated REST bindings, token and password authentication, MFA, pagination and WebSocket subscriptions.

[SDK usage](sdk/README.md) · [Automation and releases](RELEASING.md) · [Changelog](CHANGELOG.md)

## Install from Git

```toml
[dependencies]
mistapi = { git = "https://github.com/tmunzer/mistapi_rust.git", branch = "main" }
```

## Learn Rust by designing a Mist SDK

Your first program prints a site name. By the end, a caller should be able to select a Mist cloud, authenticate, read an organization's sites page by page, and subscribe to client statistics for one of those sites. You will generate the REST binding from Mist's OpenAPI document and rehearse shipping the crate to another Rust project.

The Python SDK is your reference for Mist behavior and your starting point for design experiments. Each experiment asks what a caller should experience. For example, if page two fails, can a caller tell which sites it actually observed? Write the desired caller code and a failure test before choosing the Rust implementation.

## Start here

The [Rust SDK](sdk/README.md) now includes the shared client, generated REST operations and WebSocket support. The course below describes the original starter and remains available for reference. Run the example, then follow [Lesson 1 · Your first Rust library](course/01-first-library.md).

```sh
cd sdk
cargo run --example first_site
cargo test
```

Expected output includes `Paris (00000000-0000-4000-8000-000000000001)` and passing SDK tests. The lesson includes Rust setup and a Homebrew PATH fix. You can complete the course with synthetic data. Only Cargo dependencies and the full upstream spec need to be available locally or downloaded.

## Course map

Work in order. Each row ends with something you can demonstrate. Lessons 1–3 suit a first weekend. Budget several sessions each for authentication, streaming, and expanding the generator to the full spec. Use the checkpoints to set your pace.

| Lesson | Rust you learn | What you can demonstrate |
| --- | --- | --- |
| 1. [Your first library](course/01-first-library.md) | Cargo, structs, methods, ownership, borrowing, unit tests | Explain a move error and fix it without copying a site |
| 2. [Types at the API boundary](course/02-types.md) | Enums, pattern matching, newtypes, traits, modules, visibility | A site ID passed to an organization method fails to compile |
| 3. [From JSON to domain types](course/03-json.md) | Serde derives, iterators, generics, `Option`, `Result`, `?` | Decode three sites, tolerate a new field, reject a malformed record |
| 4. [An asynchronous HTTP client](course/04-http.md) | Futures, Tokio, error enums, reusable clients | A token-authenticated GET against a local peer distinguishes 401, 403, and invalid JSON shape |
| 5. [Pagination and retries](course/05-pagination.md) | Stateful iteration, borrowing across `.await`, checked arithmetic | Stop after one page, collect all three sites, and expose failure on page two |
| 6. [Human login and MFA](course/06-auth.md) | Enums carrying data, consuming methods, cookie-jar ownership | A pending login can complete a challenge, and only a verified session can list sites |
| 7. [WebSocket subscriptions](course/07-websockets.md) | Async streams, bounded channels, `select!`, task shutdown | Subscribe, receive, handle a slow reader, and close a local socket |
| 8. [Generate REST bindings](course/08-generation.md) | Cargo binary packages, JSON traversal, deterministic code emission | Regenerate `list_org_sites`, run the same contract tests, account for the full spec |
| 9. [Ship and maintain the crate](course/09-release.md) | Cargo features, rustdoc, SemVer, crates.io | Build the archive, use it in a fresh consumer, and rehearse publishing |

## What would you improve?

Pick a script you have actually written with the Python SDK. Sketch the six or so lines you wish its caller could use. What should happen if credentials expire halfway through, a supervisor cancels the task, or Mist adds a field? Pick the one outcome that matters most to that script and turn it into a failing test. Carry that use case alongside the course inventory example.

These three experiments give you starting points.

| Consumer problem | Design to try | Evidence that would justify keeping it |
| --- | --- | --- |
| An inventory script needs a complete result, while a dashboard only needs page one. | Offer a pull-based pager plus an explicit collector. | The dashboard makes one request. The collector returns a typed error on page two. |
| Both a TUI and an unattended job need authentication. | The caller owns prompts. Represent a pending challenge as a value with a limited set of methods. | A test completes MFA with supplied input. A job given a bad token returns promptly without reading stdin. |
| An event consumer occasionally falls behind. | Choose whether to pull directly from the socket or use a bounded reader task with observable loss. | A burst test demonstrates bounded buffering, observable delivery behavior, and timely shutdown. |

Keep a small decision log as you go. For each choice record the caller's task, the Python behavior you observed, two Rust call sites you considered, a test or measurement, and the cost of the one you kept. Include one Python behavior you would keep and why. You can replace any proposed Rust design with one that passes the behavioral checkpoint. An example of a real baseline experiment is in [lesson 5](course/05-pagination.md).

## Scope of the capstone

The core comparison covers REST requests, cloud selection, token and human sessions, pagination, error behavior, streaming, generated operations, and packaging. After the capstone, use the same experiments to decide which Python conveniences to bring over. Candidates include a blocking facade for scripts, OS keyring and Vault credential providers, proxy configuration, additional channel families, and higher-level device utilities. Measure demand or write a consumer example before adding each public API.

The course uses the adjacent Python checkout at version **0.64.2** and its pinned **OpenAPI 3.1.0** document, Mist API version **2611.1.0**. The runnable fixtures live under [course/labs](course/labs). They intentionally model a few behaviors for teaching. The upstream pin lets you examine each real operation and repeat comparisons after it changes. [Python SDK snapshot](https://github.com/tmunzer/mistapi_python/tree/31e86b8dec954da11e2de13781ae6e32d6377d10) · [Mist OpenAPI snapshot](https://github.com/mistsys/mist_openapi/tree/41b0b1b1e1e89ea70e8f6cc5c13c48994c267eef)

## License

[MIT](LICENSE) · [Upstream notices](sdk/THIRD_PARTY_NOTICES)
