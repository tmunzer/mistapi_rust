# 6 · Model a pending login

**Goal** — Support a service token and a human login without making library code read from a terminal. Use Rust's ownership rules to express what the caller may do at each step.

## Start with the two consumers

A scheduled job already has a scoped token and an organization ID. It constructs a token client and validates access with an appropriate read in that organization. A human may need to enter a second factor after the password is accepted. A TUI, a CLI and a test can all supply that code differently. The Python session combines prompts, credential sources, login, and HTTP state. In your design the example executable obtains secrets, and the library owns the protocol exchange. [Python APISession](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/__api_session.py)

Let the caller handle either login outcome.

```rust
let client = match login.begin(email, password).await? {
    LoginOutcome::Ready(client) => client,
    LoginOutcome::NeedsCode(pending) => {
        let code = ask_user_for_code()?;
        pending.verify(&code).await?
    }
};
let sites = client.org_sites_pages(org, 2)?.collect_all().await?;
```

`ask_user_for_code` belongs to the application. `enum LoginOutcome { Ready(MistClient), NeedsCode(PendingLogin) }` is a sum type, similar to a discriminated union in TypeScript. Both variants carry their own data. A `PendingLogin` owns the HTTP client and cookie jar created for this one login attempt. Provide `verify(self, code: &str)` on that type. Taking `self` consumes the pending value, so a caller cannot submit it twice. A wrong code can end this attempt. A design allowing another try should return fresh pending state explicitly. Compare this with a single client exposing `authenticated: bool`. Try writing the same invalid call on each.

## Walk the wire protocol

Run the peer in its default mode. The lab credentials are `learner@example.test`, `workshop-password`, and code `123456`. Its sessions expire after 120 seconds. Follow the same HTTP client and jar through each row. Treat the peer's fixed expiry, dummy credentials, and simplified response fields as fixture behavior.

| Call | What to send and observe | Your next state |
| --- | --- | --- |
| `POST /api/v1/login` | JSON `email` and `password`. Capture the session and CSRF cookies from `Set-Cookie`. | Candidate session |
| `GET /api/v1/self` | Use that jar. The fixture supplies an identity, `two_factor_required: true`, `two_factor_passed: false`. | `NeedsCode` |
| `POST /api/v1/login/two_factor` | Same cookies, `X-CSRFToken` from this jar, JSON `{"two_factor":"123456"}`. | Candidate for verification |
| `GET /api/v1/self` | Verify identity, challenge completion, and available privileges. For the fixture both MFA fields are now true. | `Ready` |
| `GET /api/v1/orgs/{org_id}/sites` | Use the authorized organization, the same jar, and no token header. | First typed inventory |
| `POST /api/v1/logout` | Use the same jar and CSRF header. End local use and stop streams, even on an upstream error. | Closed |

[Login and identity source](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/__api_session.py) · [Juniper second-factor endpoint](https://www.juniper.net/documentation/us/en/software/mist/api/http/api/admins/login/two-factor)

## Implement one boundary at a time

1. Enable cookie support with `cargo add reqwest@0.13 --features cookies`. Create one `Arc<reqwest::cookie::Jar>` per login. `Arc::clone(&jar)` gives the HTTP client and the session state shared ownership of the same jar. Use `.cookie_provider(Arc::clone(&jar))` on the client builder. A second client with a new jar loses the pending session. [Reqwest cookie provider](https://docs.rs/reqwest/latest/reqwest/struct.ClientBuilder.html)
2. Put the CSRF lookup in a single method. The lab uses `csrftoken`. The Python cloud catalog also has regional names such as `csrftoken.eu`. Select the matching cookie for this cloud and origin and send its value in `X-CSRFToken` on the appropriate requests. Use a cookie parser for individual `Set-Cookie` values and let the jar manage domain, path and expiry.
3. Write a **pure function** that classifies a decoded identity response. For an identified user with `required=true, passed=false`, produce a challenge. With `required=true, passed=true`, allow readiness after identity verification. For an explicit no-challenge flow, test its documented evidence separately. If fields are contradictory or a previous challenge has no evidence of completion, return a protocol error. Add these cases as table-driven tests. A successful OTP HTTP status alone cannot construct a ready client.
4. Keep authentication separate from scope. A verified identity can have zero organization grants. Tests should reject an organization-wide action based only on a site grant. Let Mist decide the effective permission on each request and convey 403 even if earlier privilege data looked sufficient. Start a fresh jar for a separate user and a separate auth mode for token clients. An organization token may need an organization-scoped read for validation. A user-token workflow that encounters a required factor must expose the challenge or an explicit unsupported-policy error.
5. Add `logout(self)` on the user-session handle. Dropping a handle releases local resources. An explicit async method gives the caller a chance to await remote logout. Decide how shared clients and active subscriptions are invalidated. The simplest first version keeps the session owner unique and lets operations borrow it.

## Checkpoint

Build a `login_lab` example. Use a fake input function for your automated test. Test wrong password, wrong OTP, expired or cancelled challenge, missing CSRF, two independent jars, verified identity with no suitable grant, and successful logout followed by a denied request. The peer exercises the main MFA flow. Use pure fixtures for no-challenge, ambiguous responses, and site-only grants. Add a `compile_fail` doctest for calling `org_sites_pages` on a `PendingLogin`. A failed service-token test should return without prompting or trying password credentials.

In your decision log, explain how your application could later supply credentials from Keychain or Vault without changing the HTTP or OTP logic. SSO/browser-based login is a separate protocol extension with its own provider-specific tests. [Next · WebSocket subscriptions](07-websockets.md)
