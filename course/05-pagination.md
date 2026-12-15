# 5 · When is an inventory complete?

**Goal** — Give two callers different guarantees. A dashboard may stop after the first page. An export job must receive either a complete inventory or a failure.

## Reproduce the baseline

The Python SDK recognizes a body `next` link and also synthesizes a next page from `X-Page-Page`, `X-Page-Limit`, and `X-Page-Total`. Its `get_all` helper accumulates records. Here is a small experiment you can run in any Python environment with `mistapi==0.64.2` installed. In this checkout, from `sdk/` you can use `../../mistapi_python/.venv/bin/python`. It makes no network calls. [Response parsing](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/__api_response.py) · [Python collector](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/__pagination.py)

```python
from types import SimpleNamespace as Response
from mistapi import get_all

first = Response(data=[{"name": "Paris"}, {"name": "Lyon"}], next="/page/2", status_code=200)
second = Response(data={"detail": "page two unavailable"}, next=None, status_code=503)
session = Response(mist_get=lambda path: second)
print(get_all(session, first))
```

The pinned package printed `[{'name': 'Paris'}, {'name': 'Lyon'}, 'detail']`. When the collector extends a list with a dictionary, Python iterates its keys. The consumer cannot tell from the outer list that the second request failed. Changing the container to `Vec<Site>` catches the mixed element type. You still need a rule preventing a failed page from being treated as end-of-input.

Python already supports manual, page-at-a-time access with `get_next`. Keep that ability to stop early. The redesign experiment is whether a Rust caller can also rely on a distinct error for a failed continuation.

## Design from the caller inward

Sketch the dashboard and the exporter before implementing the pager.

```rust
// A dashboard that only needs the first page
let mut pages = client.org_sites_pages(org, 2)?;
if let Some(page) = pages.next_page().await? {
    render(page.items);
}

// An exporter that needs every site
let all_sites = client.org_sites_pages(org, 2)?.collect_all().await?;
write_inventory(all_sites);
```

`render` and `write_inventory` stand for your application code. `Result<Option<Page<Site>>, MistError>` has three outcomes. `Ok(Some(..))` is data, `Ok(None)` is confirmed completion, and `Err(..)` means the inventory could not be completed. Pulling one page at a time also bounds work when the caller stops early. The collector pays the memory cost only for clients that request it.

## Build it in small steps

1. Define `SitesPager<'a>` holding `&'a MistClient`, an `OrgId`, a validated positive page size, and the next request. `'a` ties the pager to the client that owns its credentials and connection pool. Constructing the pager performs zero requests. An `async fn next_page(&mut self)` gives each in-flight advance exclusive access to the pager.
2. Parse headers on every successful list response. For the fixture, use one-based page numbers, a total **record count**, and a positive page size. If `page × limit < total`, fetch `page + 1`. When the product reaches the total, stop after the current page. Use checked integers, reject inconsistent headers such as a zero limit with a positive total, and handle absent pagination metadata according to the endpoint's documented contract. The low-level client can represent `limit=0`. The pager needs a positive size to advance.
3. For search-style endpoints add a second decoder for `{"results":[…],"next":…}`. Preserve the next URL's query parameters. Resolve relative links against the originating URL and validate scheme, host, port and allowed API path before attaching credentials. Catch cycles and cap total pages. An untrusted or repeated continuation produces an error.
4. On a failed page, return the error and make the pager terminal (or require an explicit retry operation). The collector must stop immediately. The caller consuming individual pages may already have used page one. Document that behavior.

The collector owns the pager and propagates the first error.

```rust
pub async fn collect_all(mut self) -> Result<Vec<Site>, MistError> {
    let mut sites = Vec::new();
    while let Some(page) = self.next_page().await? {
        sites.extend(page.items);
    }
    Ok(sites)
}
```

## Give retries a budget

Restart the peer with `--scenario throttle-once`. A fresh fixture process returns 429 with `Retry-After: 1` on its first list request. Add a policy that retries eligible reads, caps attempts and elapsed time, and sleeps with `tokio::time::sleep`. Honor a valid retry delay when it fits the budget. If the required wait exceeds the budget, surface the rate-limit error. Specify a bounded fallback for missing or malformed delays and handle the HTTP-date form if you support it. Inject the delay or use Tokio's paused clock in tests. Keep the same principal across attempts. Replaying a timed-out create can duplicate a resource. Make replay of writes an explicit operation-specific decision. [Python retry behavior](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/__api_request.py) · [Tokio testing time](https://tokio.rs/tokio/topics/testing)

## Checkpoint

Run the local peer in each mode and assert the following. You can count requests in its terminal, then encode those counts in a spy or an HTTP mock.

| Caller and scenario | Expected result |
| --- | --- |
| Construct then drop pager, `ok` | 0 HTTP requests |
| Read one page with size 2, `ok` | 1 request, Paris and Lyon |
| Collect with size 2, `ok` | 2 requests, Paris, Lyon, Lille |
| Collect, `fail-page-two`, retries disabled | 2 requests, typed 503 error, no complete inventory returned |
| Collect, `throttle-once`, one retry allowed, size 2 | 3 requests including the retry, all three sites |
| Simulated next link to another host | Error before any outbound call to that host |

Record request count and peak retained pages for the pull-based caller and for the collector. If you claim a memory or throughput improvement, measure the same input and report the method. A documented failure guarantee alone is a valid reason to change the design. [Next · Human login and MFA](06-auth.md)
