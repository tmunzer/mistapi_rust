# Mist Rust SDK

Use the crate locally with `mistapi = { path = "sdk" }` from a project next to this directory. The async client runs on Tokio. Applications using the examples also need Tokio with macros and a runtime, and serde_json. The generated source is included. Building the crate requires no Python or spec download.

## List sites

Choose a public hostname from [CLOUDS] or supply a trusted custom hostname. Supply an organization ID the token can read. No credentials are loaded implicitly.

```rust,no_run
use mistapi::Client;
use serde_json::Value;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let host = std::env::var("MIST_HOST")?;
    let token = std::env::var("MIST_TOKEN")?;
    let org = std::env::var("MIST_ORG_ID")?;
    let client = Client::new(&host, &token)?;
    let sites: Vec<Value> = client.list_org_sites(&org)
        .query(&[("page", 1), ("limit", 100)])
        .decode().await?;
    for site in sites {
        println!("{}", site["name"]);
    }
    Ok(())
}
```

Find methods on [Client] by searching Cargo docs for the original operationId. Path arguments are individual strings. Supply query parameters as key/value pairs and JSON bodies with `.json(&payload)`. Use `.multipart(mistapi::multipart::Form::new().part(...))` for uploads. The caller chooses the schema and media type. Required query keys and explicitly required bodies are checked before sending. Use `.decode::<T>()` for Serde types or `.send()` for headers, empty responses and downloads.

For array endpoints returning all three X-Page headers, use `client.list_org_sites(&org).collect_pages::<Value>(100).await?`. The helper owns page and limit and fails on missing headers, changing totals, short pages or later errors. It cannot provide a consistent snapshot during concurrent changes. Handle body-based next links separately.

[Error::Http] retains the status and numeric Retry-After seconds. Redirects are disabled. The request deadline is 60 seconds. There is no application retry loop. Enable the `mistapi` tracing target at debug level for operation ID, elapsed time and status. Configure a subscriber in the application and avoid logging raw requests, profiles or responses.

## Custom hosts

[Client::new] and [Client::sign_in] accept a hostname with an optional port.
[CLOUDS] lists the public clouds for discovery. Both constructors also accept
hosts outside that list, so use trusted configuration for both destinations.

REST uses HTTPS. Streaming uses WSS and replaces a leading `api.` with
`api-ws.`, preserving the port. Other hostnames are reused as supplied.
Only call [Client::with_websocket_host] if the streaming endpoint differs.

```rust,no_run
# fn example(token: &str) -> Result<(), mistapi::Error> {
use mistapi::Client;

// Streaming defaults to api-ws.example.test.
let client = Client::new("api.example.test", token)?;

// Optional override for a separate streaming endpoint.
let client = client.with_websocket_host("stream.example.test")?;
# Ok(())
# }
```

For password sessions, apply the same override to the client returned after
sign-in or MFA verification. The streaming host receives the token for token
sessions and only cookies valid for that host for password sessions.

## User sessions

```rust,no_run
use mistapi::{Client, Error, Login};
async fn authenticate(host: &str, email: &str, password: &str,
                      prompt: impl FnOnce() -> String) -> Result<Client, Error> {
    match Client::sign_in(host, email, password).await? {
        Login::Ready(client) => Ok(client),
        Login::NeedsCode(challenge) => challenge.verify(&prompt()).await,
    }
}
```

The client posts to /api/v1/login and reads /api/v1/self with an isolated cookie jar. A challenge is single-use and expires locally after five minutes. Drop it to cancel. Verification posts to /api/v1/login/two_factor and requires a matching identity with affirmative MFA status and a privileges array on /self. Missing MFA evidence fails closed. SSO and token challenges are unsupported. Use `get_self()` to inspect user privileges and select authorized resources. Mist enforces scope. A token constructor performs no network check. Validate organization tokens with an appropriate scoped read.

Close subscriptions first. Then `client.sign_out().await?` consumes the client and posts to /api/v1/logout for password sessions. It does not revoke tokens.

## Streaming

```rust,no_run
use mistapi::{Client, Error, websocket::channels};
async fn watch(client: &Client) -> Result<(), Error> {
    let site = "00000000-0000-4000-8000-000000000001".parse().unwrap();
    let mut stream = client.subscribe(&channels::site_client_stats(site)).await?;
    if let Some(event) = stream.next_event().await? {
        println!("{}", event["event"]);
        stream.close().await?;
    }
    Ok(())
}
```

The handwritten WSS transport waits up to 20 seconds for connection and a matching acknowledgement. It uses the token or cookies valid for the regional streaming host. Each socket has one channel. The caller drives reads and receives JSON envelopes in wire order. A disconnect ends the stream. Resubscription is explicit and may miss or repeat events. The small channel table in src/websocket.rs generates helper functions independently of OpenAPI. Pass a custom channel string for new channels.

## Updating REST bindings

Run from the repository root with Python 3.10 or later. The default downloads the pinned Mist OpenAPI JSON and verifies SHA-256. For offline use, pass a bundled JSON path to either generator command.

```sh
python3 tools/generate.py
python3 tools/generate.py --check
python3 -m unittest discover -s tools
cd sdk
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo doc --no-deps
```

The upstream revision and SHA-256 live in `tools/openapi.json`. Run `make update-openapi` to refresh both from upstream master and regenerate. Review changes in src/generated.rs and the cloud catalog. Keep generated output with the crate. Python mistapi 0.64.2 served as a behavior reference. Tests use synthetic loopback peers.

## License

The crate includes the MIT license in `LICENSE` and upstream notices in `THIRD_PARTY_NOTICES`.
