# 4 · Send the first asynchronous request

**Goal** — Fetch two named sites from the lab server with a token. Make a wrong token, insufficient scope, and a malformed successful response distinguishable to the caller.

## Observe the contract before writing Rust

In a second terminal, from the **course root**, run `python3 course/labs/mist_fixture.py`. It serves synthetic JSON on `127.0.0.1:8765` until you press Ctrl-C. Use curl in your first terminal to inspect the response.

```sh
curl -si -H 'Authorization: Token workshop-token' \
  'http://127.0.0.1:8765/api/v1/orgs/00000000-0000-4000-8000-000000000010/sites?limit=2&page=1'
```

Expect HTTP 200, two site records (Paris and Lyon), `X-Page-Page: 1`, `X-Page-Limit: 2`, and `X-Page-Total: 3`. Remove the header to see 401. Use the same token with a different organization UUID to see 403. Mist uses the `Token` authorization scheme for these API tokens. The public cloud uses HTTPS. The course peer uses loopback HTTP and accepts the literal synthetic token above. [Python request implementation](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/__api_request.py)

## Write one executable request

Add an async runtime, HTTP client, and error support to the library.

```sh
cargo add tokio@1 --features macros,rt-multi-thread,time
cargo add reqwest@0.13 --features json,query
cargo add thiserror@2
```

Create `examples/sites_http.rs` with the following **worked first request**. It requires the `OrgId` parsing and display implementations from lesson 2.

```rust
use mistapi::OrgId;
use reqwest::{Client, redirect::Policy};
use std::{error::Error, time::Duration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let org: OrgId = "00000000-0000-4000-8000-000000000010".parse()?;
    let http = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(5))
        .build()?;
    let url = format!("http://127.0.0.1:8765/api/v1/orgs/{org}/sites");
    let response = http.get(url)
        .header("Authorization", "Token workshop-token")
        .query(&[("limit", 2), ("page", 1)])
        .send().await?
        .error_for_status()?;
    let sites: Vec<serde_json::Value> = response.json().await?;
    for site in sites {
        println!("{}", site["name"]);
    }
    Ok(())
}
```

Run `cargo run --example sites_http`. JSON string values print with quotation marks. In the typed version they will print as `Paris` and `Lyon`. `#[tokio::main]` supplies the runtime that polls futures. Unlike a JS function returning a Promise, calling a Rust `async fn` constructs a future whose body runs when polled. Each `.await` lets the runtime run other work while I/O is pending. The first await receives the response headers. The second reads the body. `Box<dyn Error>` gives this short executable one return type for several errors. Library callers will need a type they can match. [Tokio tutorial](https://tokio.rs/tokio/tutorial/hello-tokio) · [Reqwest client](https://docs.rs/reqwest/latest/reqwest/struct.Client.html)

**Cancellation experiment** — Python’s `mistapi.arun` wraps a synchronous request with `asyncio.to_thread`. Cancelling the waiter can leave its worker running. A Rust caller awaiting the request future directly can drop that future on timeout. Try wrapping your GET in `tokio::time::timeout` with a deliberately slow test peer. Check what happens to the caller and what the server still receives. Once bytes have been sent, even cancellation cannot establish whether the server finished an operation. [Python async helper](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/__init__.py)

## Turn the example into a library operation

1. Add `src/client.rs`. Have `MistClient` own a `reqwest::Client`, a validated base URL, and its credential state. Reusing the client reuses its connection pool. Provide a cloud/token constructor. Give the lab example a constructor that fixes the host to loopback and accepts a dummy token. Declare `workshop = []` under `[features]` in the manifest and gate that constructor with `#[cfg(feature = "workshop")]`. Run the refactored example with `cargo run --features workshop --example sites_http`. For default builds, declare `required-features = ["workshop"]` in its `[[example]]` entry. Keep redirects disabled for credential-bearing requests.
2. Implement `list_org_sites(&self, org: OrgId, limit: Option<u32>, page: Option<u32>)`. Construct a relative path from the parsed UUID and use `.query()` for optional query values. Omit `None` and serialize `Some(0)` as zero where the spec allows it. The pinned Python binding uses `if limit:`, so it drops an explicitly supplied zero. This makes a small wire-level improvement you can test independently of what zero means to a deployment. [Python binding](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/api/v1/orgs/sites.py)
3. Check the HTTP status **before** decoding a success body. Save the pagination headers before `.json()` consumes the response. Decode to `Vec<WireSite>`, convert it as in lesson 3, and return `Result<Page<Site>, MistError>`. Keep status and relevant response metadata accessible when useful. Provide a lower-level JSON operation for consumers who need fields outside the inventory model.
4. Handle 401, 403, 429, other non-success status (including redirects), transport failure, decoding failure, and invalid inventory data. Only print at the example boundary. Derive `thiserror::Error` on the public error enum. Start with these four variants and extend them as the tests require.

```rust
#[derive(Debug, thiserror::Error)]
pub enum MistError {
    #[error("Mist rejected the credentials")]
    Unauthorized,
    #[error("credential has no access to this resource")]
    Forbidden,
    #[error("unexpected HTTP status {0}")]
    Http(reqwest::StatusCode),
    #[error("response does not match the expected schema")]
    Decode(#[source] reqwest::Error),
}
```

Use `.map_err(MistError::Decode)?` on `.json()` and a separate mapping on `.send()`. Both can return `reqwest::Error`. A blanket `From` conversion would lose where the error arose. Keep credentials, cookies, and raw bodies out of `Debug` and error output. `HeaderValue::set_sensitive(true)` helps with header formatting. A separate token string also needs redacted formatting wherever it is retained.

**Checkpoint** — Change `sites_http` to call your public method with the workshop client. Check the 200/401/403 cases using only dummy tokens. Restart the peer with `--scenario malformed`. The call should produce `Decode` and no sites. Write assertions for these observations using a local test server or fixture responses so they can run again during generation. [Reqwest builder options](https://docs.rs/reqwest/latest/reqwest/struct.ClientBuilder.html) · [Next · Pagination and retries](05-pagination.md)
