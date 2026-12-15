//! Copy to sdk/examples/ws_peer.rs in lesson 7.
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::error::Error;
use tokio::net::TcpListener;
use tokio_tungstenite::{
    accept_hdr_async,
    tungstenite::{
        Message,
        handshake::server::{ErrorResponse, Request, Response},
        http::StatusCode,
    },
};

const CHANNEL: &str = "/sites/00000000-0000-4000-8000-000000000001/stats/clients";
const FRAMES: &str = include_str!("../../course/labs/stream.jsonl");

#[allow(
    clippy::result_large_err,
    reason = "Tungstenite requires its HTTP error response in the handshake callback."
)]
fn handshake(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    let token = request
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok());
    if request.uri().path() == "/api-ws/v1/stream" && token == Some("Token workshop-token") {
        return Ok(response);
    }
    let mut denied = ErrorResponse::new(Some("expected workshop endpoint and token".to_owned()));
    *denied.status_mut() = StatusCode::UNAUTHORIZED;
    Err(denied)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:8766").await?;
    println!("Listening for one workshop client on ws://127.0.0.1:8766/api-ws/v1/stream");
    let (tcp, _) = listener.accept().await?;
    let mut socket = accept_hdr_async(tcp, handshake).await?;
    let first = socket.next().await.ok_or("closed before subscription")??;
    let command: Value = serde_json::from_str(first.to_text()?)?;
    if command == json!({"subscribe": CHANNEL}) {
        for frame in FRAMES.lines() {
            socket.send(Message::text(frame.to_owned())).await?;
        }
    } else {
        let denied = json!({"event": "subscribe_failed", "detail": "unknown fixture channel"});
        socket.send(Message::text(denied.to_string())).await?;
    }
    socket.close(None).await?;
    Ok(())
}
