# 2 · Types at the API boundary

**Goal** — Make a wrong organization/site call fail during compilation and an invalid configuration fail before a request. You will meet modules, tuples with names, traits, and exhaustive matching.

## Give identifiers distinct types

Python's `listOrgSites(session, org_id: str)` can receive a string containing a site UUID. TypeScript aliases such as `type OrgId = string` also accept another plain string. In Rust, `type OrgId = String` has the same limitation. A tuple struct creates a **new type**. Wrapping a parsed UUID also verifies the input syntax once.

Run `cargo add uuid@1` and create `src/ids.rs`. Implement the organization ID first.

```rust
use std::{fmt, str::FromStr};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrgId(Uuid);

impl FromStr for OrgId {
    type Err = uuid::Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse::<Uuid>().map(Self)
    }
}

impl fmt::Display for OrgId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(out)
    }
}
```

A trait describes behavior, much like a Go interface. An `impl Trait for Type` explicitly supplies that behavior. `FromStr` lets callers use `"…".parse::<OrgId>()`. `::<>` selects a generic type argument explicitly. `Result<T, E>` holds either a value `Ok(T)` or an error `Err(E)`. Here `map(Self)` wraps the UUID only on success. The private field prevents bypassing validation. `Display` makes `format!("{org}")` possible. `Copy` is appropriate for these small UUID values. A `String` owns an allocation and uses move semantics.

Add `mod ids;` and `pub use ids::{OrgId, SiteId};` to `src/lib.rs`. Implement `SiteId` following the same pattern. `mod` includes a module in the crate, and `pub use` exposes the selected names to consumers. Change the `Site` field and constructor to take a `SiteId` and make `id()` return `SiteId` by value. Update the example and tests from lesson 1. Use valid synthetic UUIDs such as the ones in [sites.json](labs/sites.json). In a test, `.parse().unwrap()` expresses that the hard-coded fixture must be valid.

## Let the compiler check the consumer contract

Put this in a `///` documentation comment on `OrgId`. Rustdoc compiles fenced `compile_fail` examples and expects a compiler error. First make the call compile with an `OrgId`, then change just the argument type as shown. This avoids passing the test accidentally because of a misspelled import.

````text
/// ```compile_fail
/// use mistapi::{OrgId, SiteId};
/// fn list_sites(_: OrgId) {}
/// let site: SiteId = "00000000-0000-4000-8000-000000000001".parse().unwrap();
/// list_sites(site);
/// ```
````

Run `cargo test --doc`. Also add a runtime test that `"Paris".parse::<OrgId>().is_err()`. These answer different questions. The compiler checks which kind of identifier the caller supplies. Parsing checks what came in from a string. Neither establishes that a credential has access to that organization.

## Represent the cloud

In `src/cloud.rs` define a `Cloud` enum. Start with `Global01` and `Emea01`. Implement `api_host(self) -> &'static str` by matching each variant. `'static` is appropriate for string literals stored in the binary. Implement `FromStr` for the exact hostnames and give unknown values a small error type. Add the public exports in `lib.rs`.

```rust
match self {
    Self::Global01 => "api.mist.com",
    Self::Emea01 => "api.eu.mist.com",
}
```

Extend this to all **12** `servers` in the pinned Mist document. From `sdk/`, if you have the adjacent Python checkout, this command prints all twelve hosts.

```sh
python3 -c 'import json; print(*(s["url"] for s in json.load(open("../../mistapi_python/mist_openapi/mist.openapi.json"))["servers"]), sep="\n")'
```

Otherwise use the same document at the source link below. Keep the REST and WebSocket hosts together when you add streaming. Use that single catalog to test each supported host’s round trip. An unknown host or a URL with user information, a port, or a path must produce an error before credentials are attached. The local HTTP peer in lesson 4 uses a distinct test constructor. [Mist server list](https://github.com/mistsys/mist_openapi/blob/41b0b1b1e1e89ea70e8f6cc5c13c48994c267eef/mist.openapi.json) · [Python cloud metadata](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/__api_session.py)

## Checkpoint

Run `cargo test`. From the library's consumer side you should be able to parse an `OrgId` and print it, read a `SiteId` from a site, and select a documented cloud. Your decision log should show the original and proposed signatures, one extra line that validation costs the caller, and the wrong call it eliminates. [Rust Book on traits](https://doc.rust-lang.org/book/ch10-02-traits.html) · [Next · From JSON to domain types](03-json.md)
