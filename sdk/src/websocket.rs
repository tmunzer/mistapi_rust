//! One acknowledged subscription per socket. Reads are driven by the caller.
use crate::{Client, Error, client::Credentials};
use futures_util::{SinkExt, StreamExt};
use reqwest::{
    cookie::CookieStore,
    header::{AUTHORIZATION, COOKIE},
};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest, http::Request},
};

pub struct Subscription {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl Client {
    fn handshake(&self) -> Result<Request<()>, Error> {
        let mut url = self.stream.clone();
        url.set_scheme("wss").map_err(|_| Error::Cloud)?;
        let mut request = url
            .as_str()
            .into_client_request()
            .map_err(|_| Error::Socket)?;
        match &self.credentials {
            Credentials::Token(token) => {
                request.headers_mut().insert(AUTHORIZATION, token.clone());
            }
            Credentials::Session(jar) => {
                let mut cookies = jar.cookies(&self.stream).ok_or(Error::Auth)?;
                cookies.set_sensitive(true);
                request.headers_mut().insert(COOKIE, cookies);
            }
        }
        Ok(request)
    }

    /// Subscribe to a Mist channel such as `/sites/{site_id}/stats/clients`.
    pub async fn subscribe(&self, channel: &str) -> Result<Subscription, Error> {
        let request = self.handshake()?;
        timeout(
            Duration::from_secs(20),
            Subscription::open(request, channel),
        )
        .await
        .map_err(|_| Error::Timeout)?
    }
}

impl Subscription {
    async fn open(request: Request<()>, channel: &str) -> Result<Self, Error> {
        let (socket, _) = connect_async(request).await.map_err(|_| Error::Socket)?;
        let mut stream = Self { socket };
        let command = json!({"subscribe":channel});
        stream
            .socket
            .send(Message::text(command.to_string()))
            .await
            .map_err(|_| Error::Socket)?;
        let ack = stream.next_event().await?.ok_or(Error::Subscription)?;
        if ack["event"] != "channel_subscribed" || ack["channel"] != channel {
            return Err(Error::Subscription);
        }
        Ok(stream)
    }

    /// Read the full JSON envelope. A clean remote close returns None.
    pub async fn next_event(&mut self) -> Result<Option<Value>, Error> {
        while let Some(frame) = self.socket.next().await {
            let message = frame.map_err(|_| Error::Socket)?;
            match message {
                Message::Close(_) => return Ok(None),
                Message::Ping(_) => {
                    self.socket.flush().await.map_err(|_| Error::Socket)?;
                    continue;
                }
                Message::Pong(_) | Message::Frame(_) => continue,
                Message::Binary(_) | Message::Text(_) => {}
            }
            let value: Value =
                serde_json::from_slice(&message.into_data()).map_err(|_| Error::Frame)?;
            if value["event"] == "subscribe_failed" {
                return Err(Error::Subscription);
            }
            return Ok(Some(value));
        }
        Ok(None)
    }
    pub async fn close(mut self) -> Result<(), Error> {
        self.socket.close(None).await.map_err(|_| Error::Socket)
    }
}

/// Channel paths from the Mist Python SDK 0.64.2. Custom paths can also be
/// passed directly to [super::Client::subscribe].
pub mod channels {
    use uuid::Uuid;

    macro_rules! channels {
        ($($name:ident($($arg:ident),+) => $path:literal;)*) => {
            $(
                #[doc = concat!(" `", $path, "`")]
                pub fn $name($($arg: Uuid),+) -> String { format!($path) }
            )*
        };
    }

    channels! {
        org_pcaps(org) => "/orgs/{org}/pcaps";
        org_insights(org) => "/orgs/{org}/insights/summary";
        org_mxedge_stats(org) => "/orgs/{org}/stats/mxedges";
        org_mxedges(org) => "/orgs/{org}/mxedges";
        site_client_stats(site) => "/sites/{site}/stats/clients";
        site_device_stats(site) => "/sites/{site}/stats/devices";
        site_devices(site) => "/sites/{site}/devices";
        site_mxedge_stats(site) => "/sites/{site}/stats/mxedges";
        site_mxedges(site) => "/sites/{site}/mxedges";
        site_pcaps(site) => "/sites/{site}/pcaps";
        device_commands(site,device) => "/sites/{site}/devices/{device}/cmd";
        map_assets(site,map) => "/sites/{site}/stats/maps/{map}/assets";
        map_clients(site,map) => "/sites/{site}/stats/maps/{map}/clients";
        map_sdk_clients(site,map) => "/sites/{site}/stats/maps/{map}/sdkclients";
        map_unconnected_clients(site,map) => "/sites/{site}/stats/maps/{map}/unconnected_clients";
        map_discovered_assets(site,map) => "/sites/{site}/stats/maps/{map}/discovered_assets";
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_async;

    #[test]
    fn custom_endpoints() {
        use crate::Endpoints;
        for (host, expected) in [
            ("api.example.test:8443", "api-ws.example.test:8443"),
            ("gateway.example.test", "gateway.example.test"),
            ("myapi.example.test", "myapi.example.test"),
        ] {
            let client = Client::new(host, "sample").unwrap();
            assert_eq!(client.base.as_str(), format!("https://{host}/"));
            assert_eq!(
                client.handshake().unwrap().uri().to_string(),
                format!("wss://{expected}/api-ws/v1/stream")
            );
        }
        let client = Client::new("api.example.test", "sample")
            .unwrap()
            .with_websocket_host("stream.example.test:9443")
            .unwrap();
        let request = client.handshake().unwrap();
        assert_eq!(
            request.uri(),
            "wss://stream.example.test:9443/api-ws/v1/stream"
        );
        assert_eq!(request.headers()[AUTHORIZATION], "Token sample");
        let endpoints = Endpoints::custom("api.example.test").unwrap();
        let jar = std::sync::Arc::new(reqwest::cookie::Jar::default());
        let client = Client::build(endpoints, Credentials::Session(jar.clone()))
            .unwrap()
            .with_websocket_host("stream.example.test:9443")
            .unwrap();
        jar.add_cookie_str("sessionid=local; Secure; Path=/", &client.base);
        assert!(matches!(client.handshake(), Err(Error::Auth)));
        jar.add_cookie_str(
            "sessionid=shared; Secure; Domain=example.test; Path=/",
            &client.base,
        );
        let request = client.handshake().unwrap();
        assert_eq!(
            request.uri(),
            "wss://stream.example.test:9443/api-ws/v1/stream"
        );
        assert_eq!(request.headers()[COOKIE], "sessionid=shared");
        assert_eq!(client.base.as_str(), "https://api.example.test/");
    }

    #[tokio::test]
    async fn invalid_hosts() {
        for host in [
            "",
            "http://host",
            "user@host",
            "host/path",
            "host?query",
            "host#fragment",
            "host:0",
            "host:65536",
            "bad..host",
            "host\n",
        ] {
            assert!(
                matches!(Client::new(host, "sample"), Err(Error::Cloud)),
                "{host:?}"
            );
            assert!(matches!(
                Client::sign_in(host, "user", "password").await,
                Err(Error::Cloud)
            ));
            assert!(
                Client::new("api.example.test", "sample")
                    .unwrap()
                    .with_websocket_host(host)
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn stream() {
        let client = Client::new("api.eu.mist.com", "sample").unwrap();
        let request = client.handshake().unwrap();
        assert_eq!(request.uri(), "wss://api-ws.eu.mist.com/api-ws/v1/stream");
        assert_eq!(request.headers()[AUTHORIZATION], "Token sample");
        for channel in ["/sites/demo/stats/clients", "/unexpected", "/denied"] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let req = format!("ws://{}/", listener.local_addr().unwrap())
                .into_client_request()
                .unwrap();
            let peer = tokio::spawn(async move {
                let mut ws = accept_async(listener.accept().await.unwrap().0)
                    .await
                    .unwrap();
                let cmd = ws.next().await.unwrap().unwrap();
                assert_eq!(cmd, Message::text(json!({"subscribe":channel}).to_string()));
                let event = if channel == "/denied" {
                    "subscribe_failed"
                } else {
                    "channel_subscribed"
                };
                ws.send(Message::text(
                    json!({"event":event,"channel":"/sites/demo/stats/clients"}).to_string(),
                ))
                .await
                .unwrap();
                if channel.starts_with("/sites") {
                    ws.send(Message::text(r#"{"data":1}"#)).await.unwrap();
                    ws.close(None).await.unwrap();
                }
            });
            let stream = Subscription::open(req, channel).await;
            if channel.starts_with("/sites") {
                let mut stream = stream.unwrap();
                assert_eq!(stream.next_event().await.unwrap().unwrap()["data"], 1);
                assert!(stream.next_event().await.unwrap().is_none());
            } else {
                assert!(matches!(stream, Err(Error::Subscription)))
            }
            peer.await.unwrap();
        }
    }
}
