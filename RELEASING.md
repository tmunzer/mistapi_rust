# Maintaining mistapi

Run Make from the repository root with stable Rust (including rustfmt and
Clippy), Python 3.10+, tar and an authenticated GitHub CLI. Cargo uses
`sdk/Cargo.lock`. The library builds without downloading the OpenAPI spec.

## Continuous integration

The CI workflow runs on pull requests, pushes to main or master, manual dispatch
and release tags. Linux runs `make check package` for generator tests, Rust tests
and examples, exact regeneration, formatting, Clippy, rustdoc and Cargo archive
verification. macOS runs the Rust tests. Tests use loopback peers and require
no Mist credentials. The generation check needs access to raw.githubusercontent.com.

## Updating Mist

The update workflow runs daily at 05:17 UTC and when its workflow file changes on the default branch. To run it immediately,
select **Update Mist OpenAPI** in Actions. It follows the same upstream master
branch as the Python SDK, resolves the full commit hash, downloads that immutable
JSON and records its SHA-256 in `tools/openapi.json`. Unchanged spec bytes keep
the existing pin. The update job runs the Linux checks before creating or
refreshing a single PR on `automation/mist-openapi`. Reserve that branch for
automation. Review removed operations, changed parameters and cloud changes.

Enable GitHub Actions and allow Actions to create pull requests in the repository
settings. The built-in token can open the PR. GitHub may require a maintainer to
review the diff and approve the PR workflow run. For unattended PR checks on
bot pushes, configure `OAS_PR_TOKEN` as a fine-grained token limited to this repository
with contents and pull requests write access. No automatic merge is configured.

- `make generate` regenerates from the existing pin.
- `make update-openapi` refreshes the pin and bindings locally.
- `make check package` verifies the result. For offline comparison against a
  downloaded file, use `python3 tools/generate.py --check /path/to/mist.openapi.json`.

A failed update leaves the default branch untouched. Fix the generator with a
regression test and rerun the workflow. To undo a merged update, revert the pin
and generated file together.

## Releasing

The SDK version in `sdk/Cargo.toml` is independent of the Mist API version.
Protect release tags and configure required reviewers for the GitHub `release`
environment before enabling releases.

1. For the initial 0.1.0 release, review the existing notes. For later versions,
   add notes under Unreleased in `CHANGELOG.md` and run
   `make prepare-release VERSION=0.1.1` with the intended higher version.
   Review the manifest, lockfile and changelog in a PR.
2. On the clean, reviewed commit run `make check package` and
   `make release-check TAG=v0.1.0` with the matching tag. The latter runs
   `cargo publish --dry-run` and uploads nothing.
3. When ready, create and push the matching annotated tag, for example
   `git tag -a v0.1.0 -m "mistapi 0.1.0"` and `git push origin v0.1.0`.
   The workflow reruns CI, checks the tag and release notes, rehearses publishing
   and creates a GitHub release containing the crate and SHA-256 checksum.

Crates.io publishing is disabled by default. To enable it, confirm ownership or
availability of the crate name, configure the protected `crates-io` environment
with a scoped `CARGO_REGISTRY_TOKEN` secret and set the repository variable
`PUBLISH_CRATES_IO` to `true`. Only the separate job after the GitHub release
uses that secret. The documentation URL in Cargo metadata targets docs.rs
once the crate is published.

If a job fails, inspect the tag and any existing GitHub release or registry
version before retrying failed jobs. Never move a published tag or reuse a
published version. Ship a corrected version for fixes.
