# 9 · Ship the crate you can support

**Goal** — Prove a stranger can install, understand, and use the SDK from its packaged contents. The capstone ends at a publish dry run. The final section describes the real release when you choose to make it.

## Start with the downstream program

Write a tiny consumer outside this repository. Give it a command to list every site in an authorized organization and a second command to watch client stats for one site. Read credentials in the executable, pass them to the SDK, print an actionable error on failed page two, and stop the subscription on Ctrl-C. Run the consumer against the local peers while your workshop feature is available. After packaging, compile its public cloud call sites and run the pure ID-parsing example using only the archive. This catches the classic “works in my checkout” mistake.

In the SDK, put a short `//!` crate-level example in `src/lib.rs`. Mark a network example `no_run` so rustdoc compiles it. Retain runnable pure examples such as parsing IDs. Document the chosen cloud, authorization scheme, error cases, retry defaults, when a paginated request occurs, queue overflow, and how to shut down a stream. State which operations and authentication modes this version supports. [Rustdoc documentation tests](https://doc.rust-lang.org/rustdoc/write-documentation/documentation-tests.html)

## Prepare the first release candidate

1. Choose the public package name and check its availability on crates.io. The starter uses `mistapi` as a local working name. Choose the version, description, license you are entitled to use, repository, and README. Put these in `sdk/Cargo.toml`. Set `rust-version` only after running the tests on that minimum toolchain with your resolved dependencies. A Rust edition specifies language rules. The minimum supported Rust version (MSRV) is your support promise.
2. Move fixtures needed by SDK tests **inside** the package, for example `sdk/tests/fixtures/sites.json`. Update `include_str!` paths. Move classroom-only examples such as the loopback peer back into course materials or package the sample data they use. Use a package `include` list if it makes the archive clearer. Inspect the upstream spec license and preserve applicable notices in redistributed source or generated material.
3. Introduce a `websocket` feature if you want REST-only consumers to skip the streaming dependency. Make stream-only dependencies optional and gate exports with `#[cfg(feature = "websocket")]`. In `Cargo.toml` use `[[example]]` entries with `required-features` for examples that depend on optional features. Keep workshop credentials and loopback-only constructors confined to tests or course examples before publishing. A private in-crate test harness can still inject a local endpoint.
4. Replace the starter's `publish = false` with `publish = ["crates-io"]` in the release candidate when you are ready for the rehearsal. If you initialize a Git repo, commit your intended release contents first so Cargo can check the working tree. Keep release credentials out of manifests and fixtures.

## Rehearse locally

Once the features are in place, run these checks from `sdk/`.

```sh
cargo fmt --check
cargo clippy --all-features --all-targets -- -D warnings
cargo test --no-default-features
cargo test --all-features
cargo test --all-features --doc
cargo doc --all-features --no-deps
cargo package --list
cargo package
cargo publish --dry-run
```

Read `target/doc/mistapi/index.html` (adjust for your final crate name). Inspect the archive under `target/package/`. Extract the actual `.crate` file into a temporary directory with `tar -xzf`. From that directory create `cargo new consumer --bin --vcs none`, then from inside `consumer/` run `cargo add --path ../mistapi-0.1.0`, adjusting the name and version. Import `OrgId`, parse a fixture UUID, print it, and run it. Next compile your documented token-based caller. Enable the `websocket` feature explicitly for the stream example. Run the packaged library tests from the extracted crate too. This reveals missing fixture paths even when Cargo's package verification built the library successfully. [Cargo publishing guide](https://doc.rust-lang.org/cargo/reference/publishing.html) · [Cargo features](https://doc.rust-lang.org/cargo/reference/features.html)

For CI, repeat formatting, Clippy, tests, rustdoc, and package verification on a clean checkout. Add a separate job that regenerates from the pinned input into a fresh directory and compares the complete generated tree, including new or removed files. Run the test matrix for minimum supported and stable Rust with the feature combinations you advertise. For each spec update, review the coverage report, wire changes, and public API diff. Removing a method or making an optional input required can break consumers even when the SDK itself compiles. [Cargo SemVer compatibility](https://doc.rust-lang.org/cargo/reference/semver.html)

## When you decide to publish

Sign in to crates.io and verify the account email. For a manual release use a scoped registry token and `cargo login`, then run `cargo publish` for the reviewed version. A published version is permanent. If you find a regression, fix it in a new version. Yanking limits new dependency resolutions. Existing locks may retain the yanked version. After publication, repeat the consumer smoke test with `cargo add <published-name>@<version>` and inspect the rendered crate docs on docs.rs. Tag the source commit and record the upstream spec revision and behavior changes in the release notes. [Cargo publishing and yanking](https://doc.rust-lang.org/cargo/reference/publishing.html) · [docs.rs builds](https://docs.rs/about)

## Capstone review

| Demonstration | Evidence to keep |
| --- | --- |
| A downstream caller lists all sites and can stop after the first page. | Successful full export, first-page request count, page-two failure result |
| A TUI can drive MFA and a job can use a scoped token. | Separate session tests showing no prompts, explicit scope failure, no leaked fixture secrets |
| A subscription closes and handles a slow reader by the published rule. | Acknowledgement, burst, cancellation, and reconnect test results |
| A spec update can be reviewed mechanically. | Pinned input, coverage counts, generated diff, and consumer tests |
| A new project can use the distributed SDK. | Extracted-package smoke test, dry run, and examples that build |
| The redesign earns its complexity. | At least two before/after call sites, reproducible observations, one design you rejected and why |

Finish by writing a short release note **for someone who knows the Python SDK**. Show how to do one familiar job in Rust, what new guarantee the caller gets, and what remains outside the current release. That note doubles as a test of whether your redesign made the SDK easier to use.
