use reqwest::{
    Method, RequestBuilder, Response, StatusCode, Url,
    cookie::{CookieStore, Jar},
    header::{AUTHORIZATION, HeaderValue, RETRY_AFTER},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Known public cloud hosts. Clients also accept trusted custom hosts.
pub const CLOUDS: &[&str] = &[
    "api.mist.com",
    "api.gc1.mist.com",
    "api.ac2.mist.com",
    "api.gc2.mist.com",
    "api.gc4.mist.com",
    "api.eu.mist.com",
    "api.gc3.mist.com",
    "api.ac6.mist.com",
    "api.gc6.mist.com",
    "api.ac5.mist.com",
    "api.gc5.mist.com",
    "api.gc7.mist.com",
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid Mist hostname or port")]
    Cloud,
    #[error("invalid credentials or unverified session")]
    Auth,
    #[error("invalid path argument or missing required query parameter or body")]
    Argument,
    #[error("Mist returned HTTP {status}")]
    Http {
        status: StatusCode,
        retry_after_seconds: Option<u64>,
    },
    #[error("HTTP transport or decoding error: {0}")]
    Transport(#[source] reqwest::Error),
    #[error("invalid or inconsistent pagination")]
    Pagination,
    #[error("WebSocket transport error")]
    Socket,
    #[error("WebSocket subscription rejected or unexpected acknowledgement")]
    Subscription,
    #[error("invalid WebSocket message")]
    Frame,
    #[error("WebSocket connection or subscription timed out")]
    Timeout,
}
impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self::Transport(e.without_url())
    }
}

pub(crate) enum Credentials {
    Token(HeaderValue),
    Session(Arc<Jar>),
}
/// Explicitly trusted endpoints. Only supply hosts from trusted configuration.
pub struct Endpoints {
    base: Url,
    stream: Url,
}

fn origin(host: &str) -> Result<Url, Error> {
    // Accept a hostname and optional port, never a URL, user info or path.
    if host.is_empty()
        || host.ends_with(':')
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
    {
        return Err(Error::Cloud);
    }
    let url = Url::parse(&format!("https://{host}/")).map_err(|_| Error::Cloud)?;
    let name = url.host_str().ok_or(Error::Cloud)?;
    if url.port() == Some(0)
        || name.len() > 253
        || name.split('.').any(|label| {
            label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-')
        })
    {
        return Err(Error::Cloud);
    }
    Ok(url)
}

impl Endpoints {
    /// Use HTTPS for REST. Derive the WSS host by replacing a leading
    /// `api.` with `api-ws.`, otherwise use the same host.
    pub fn custom(host: &str) -> Result<Self, Error> {
        let base = origin(host)?;
        let mut stream = base.clone();
        if let Some(domain) = base.host_str().and_then(|h| h.strip_prefix("api.")) {
            stream
                .set_host(Some(&format!("api-ws.{domain}")))
                .map_err(|_| Error::Cloud)?;
        }
        Ok(Self { base, stream })
    }

    /// Override the streaming host. Token authentication sends the token to this host.
    pub fn with_websocket_host(mut self, host: &str) -> Result<Self, Error> {
        self.stream = origin(host)?;
        Ok(self)
    }

    pub fn token(self, token: &str) -> Result<Client, Error> {
        if token.is_empty() || token.chars().any(char::is_whitespace) {
            return Err(Error::Auth);
        }
        let mut auth = HeaderValue::from_str(&format!("Token {token}")).map_err(|_| Error::Auth)?;
        auth.set_sensitive(true);
        Client::build(self, Credentials::Token(auth))
    }
}

const STREAM_PATH: &str = "/api-ws/v1/stream";

pub struct Client {
    pub(crate) base: Url,
    pub(crate) credentials: Credentials,
    http: reqwest::Client,
    pub(crate) stream: Url,
}

impl Client {
    /// Configure a token without contacting Mist. The first request checks its scope.
    /// Supply a trusted public or custom hostname, optionally with a port.
    pub fn new(host: &str, token: &str) -> Result<Self, Error> {
        Endpoints::custom(host)?.token(token)
    }

    /// Override the derived streaming host for future subscriptions.
    /// Only use a trusted destination. Token clients send their token to this host.
    pub fn with_websocket_host(mut self, host: &str) -> Result<Self, Error> {
        self.stream = origin(host)?;
        self.stream.set_path(STREAM_PATH);
        Ok(self)
    }
    pub(crate) fn build(endpoints: Endpoints, credentials: Credentials) -> Result<Self, Error> {
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(60))
            .user_agent(concat!("mistapi-rust/", env!("CARGO_PKG_VERSION")));
        if let Credentials::Session(jar) = &credentials {
            builder = builder.cookie_provider(jar.clone());
        }
        let mut stream = endpoints.stream;
        stream.set_path(STREAM_PATH);
        Ok(Self {
            base: endpoints.base,
            stream,
            http: builder.build()?,
            credentials,
        })
    }

    pub(crate) fn operation(
        &self,
        id: &'static str,
        method: Method,
        path: &str,
        args: &[&str],
        required: &'static [&'static str],
        body_required: bool,
    ) -> Call<'_> {
        let mut url = self.base.clone();
        let mut values = args.iter();
        let mut invalid = false;
        {
            let mut segments = url.path_segments_mut().expect("HTTP base");
            segments.clear();
            for part in path[1..].split('/') {
                let value = if part.starts_with('{') {
                    values.next().copied().unwrap_or("")
                } else {
                    part
                };
                invalid |= matches!(value, "" | "." | "..") || value.chars().any(char::is_control);
                segments.push(value);
            }
        }
        let request = self.http.request(method, url);
        Call {
            client: self,
            id,
            request,
            invalid,
            required,
            body_required,
        }
    }

    fn authenticate(&self, request: &mut reqwest::Request) -> Result<(), Error> {
        match &self.credentials {
            Credentials::Token(token) => {
                request.headers_mut().insert(AUTHORIZATION, token.clone());
            }
            Credentials::Session(jar) => {
                if let Some(cookies) = jar.cookies(request.url()) {
                    // Mist uses both csrftoken and region-suffixed cookie names.
                    let mut tokens = cookies
                        .to_str()
                        .map_err(|_| Error::Auth)?
                        .split("; ")
                        .filter_map(|s| s.split_once('='))
                        .filter(|(name, _)| *name == "csrftoken" || name.starts_with("csrftoken."))
                        .map(|(_, value)| value);
                    let Some(csrf) = tokens.next() else {
                        return Ok(());
                    };
                    if tokens.next().is_some() {
                        return Err(Error::Auth);
                    }
                    let mut header = HeaderValue::from_str(csrf).map_err(|_| Error::Auth)?;
                    header.set_sensitive(true);
                    request.headers_mut().insert("X-CSRFToken", header);
                }
            }
        }
        Ok(())
    }
}

/// A generated operation, sent only when explicitly executed.
#[must_use]
pub struct Call<'a> {
    client: &'a Client,
    id: &'static str,
    request: RequestBuilder,
    invalid: bool,
    required: &'static [&'static str],
    body_required: bool,
}
impl Call<'_> {
    pub fn query(mut self, params: &impl Serialize) -> Self {
        self.request = self.request.query(params);
        self
    }
    pub fn json(mut self, value: &(impl Serialize + ?Sized)) -> Self {
        self.request = self.request.json(value);
        self
    }
    pub fn multipart(mut self, form: reqwest::multipart::Form) -> Self {
        self.request = self.request.multipart(form);
        self
    }

    /// Return a successful response, retaining headers and binary downloads.
    pub async fn send(self) -> Result<Response, Error> {
        let mut request = self.request.build()?;
        if self.invalid
            || (self.body_required && request.body().is_none())
            || self
                .required
                .iter()
                .any(|key| !request.url().query_pairs().any(|(k, _)| k == *key))
        {
            return Err(Error::Argument);
        }
        self.client.authenticate(&mut request)?;
        let start = Instant::now();
        let result = self.client.http.execute(request).await;
        tracing::debug!(operation=self.id,elapsed_ms=start.elapsed().as_millis() as u64,status=?result.as_ref().ok().map(Response::status),"Mist request");
        let response = result?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::Http {
                status,
                retry_after_seconds: response
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|v| v.to_str().ok()?.parse().ok()),
            });
        }
        Ok(response)
    }
    pub async fn decode<T: DeserializeOwned>(self) -> Result<T, Error> {
        Ok(self.send().await?.json().await?)
    }

    /// Collect GET arrays with Mist X-Page headers. Supply filters but omit page and limit.
    pub async fn collect_pages<T: DeserializeOwned>(self, limit: u32) -> Result<Vec<T>, Error> {
        let template = self.request.try_clone().ok_or(Error::Pagination)?.build()?;
        if limit == 0
            || template.method() != Method::GET
            || template
                .url()
                .query_pairs()
                .any(|(k, _)| matches!(k.as_ref(), "page" | "limit"))
        {
            return Err(Error::Pagination);
        }
        let mut all = Vec::new();
        let mut page = 1u64;
        let mut expected = None;
        loop {
            let call = Self {
                request: self.request.try_clone().ok_or(Error::Pagination)?,
                ..self
            };
            let response = call
                .query(&[("page", page), ("limit", u64::from(limit))])
                .send()
                .await?;
            let number = |key: &str| {
                response
                    .headers()
                    .get(key)
                    .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
                    .ok_or(Error::Pagination)
            };
            let total = number("x-page-total")?;
            if number("x-page-page")? != page
                || number("x-page-limit")? != u64::from(limit)
                || *expected.get_or_insert(total) != total
            {
                return Err(Error::Pagination);
            }
            let batch = response.json::<Vec<T>>().await?;
            let remaining = total
                .checked_sub(all.len() as u64)
                .ok_or(Error::Pagination)?;
            if batch.len() as u64 != remaining.min(u64::from(limit)) {
                return Err(Error::Pagination);
            }
            all.extend(batch);
            if all.len() as u64 == total {
                return Ok(all);
            }
            page = page.checked_add(1).ok_or(Error::Pagination)?;
        }
    }
}
