# 7 · A subscription with a lifetime

**Goal** — Use an authenticated WebSocket, recognize when a subscription is ready, and let a caller stop it. A successful upgrade and a successful channel subscription are two separate events.

## Read the first three frames

Open [stream.jsonl](labs/stream.jsonl). The first line acknowledges the requested channel. The next two carry synthetic sample data. Parse each line as JSON and track the state `AwaitingAck → Ready → Closed`. Feed the same parser an unexpected channel ack, `subscribe_failed`, a malformed frame, and a disconnect before ack. Write down which outcomes the consumer can distinguish.

The Python session maps `api.eu.mist.com` to `api-ws.eu.mist.com`, connects to `wss://api-ws.eu.mist.com/api-ws/v1/stream`, and subscribes with `{"subscribe":"/sites/{site_id}/stats/clients"}`. Use the selected cloud's approved streaming host. A token handshake uses `Authorization: Token …`. A human session needs the appropriate cookies for the approved streaming origin. Reqwest and tungstenite manage separate connections. Apply the verified cookie scope and policy explicitly when constructing that handshake. [Python streaming transport](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/websockets/__ws_client.py) · [Site channels](https://github.com/tmunzer/mistapi_python/blob/31e86b8dec954da11e2de13781ae6e32d6377d10/src/mistapi/websockets/sites.py)

## Connect two real local sockets

In `sdk/`, add the dependencies for this lesson and start the supplied peer, which accepts one connection per run.

```sh
cargo add tokio@1 --features net,sync
cargo add tokio-tungstenite@0.29 --features rustls-tls-webpki-roots
cargo add futures-util@0.3 --features sink
cp ../course/labs/ws_peer.rs examples/ws_peer.rs
cargo run --example ws_peer
```

Leave that terminal open. In a second terminal create `sdk/examples/first_stream.rs`. This client prints each text frame until the peer closes the socket.

```rust
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use std::error::Error;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut request = "ws://127.0.0.1:8766/api-ws/v1/stream".into_client_request()?;
    request.headers_mut().insert("Authorization", "Token workshop-token".parse()?);
    let (mut socket, _) = connect_async(request).await?;
    let channel = "/sites/00000000-0000-4000-8000-000000000001/stats/clients";
    let command = json!({"subscribe": channel});
    socket.send(Message::text(command.to_string())).await?;
    while let Some(frame) = socket.next().await {
        match frame? {
            Message::Text(text) => println!("{text}"),
            Message::Close(_) => break,
            _ => {}
        }
    }
    Ok(())
}
```

Run `cargo run --example first_stream`. Expect an ack, sample 1, sample 2, and termination. Restart the peer before each connection. Try an unknown channel and a wrong token separately. One fails inside the stream and one fails the HTTP upgrade. The production constructor should use WSS with TLS verification. [Tungstenite async connections](https://docs.rs/tokio-tungstenite/latest/tokio_tungstenite/fn.connect_async.html)

## Design the consumer API

A `Stream` resembles an async generator in Python or an async iterator in JS. `StreamExt::next` returns a future for its next item. `SinkExt::send` awaits a write. Start with an owned `Subscription` and a `next_event(&mut self)` method so the caller controls the pace. Parse protocol frames into events, preserve unknown payload fields, and surface typed terminal errors. Acknowledgements should match the subscription's channel.

A direct reader does little work while its caller is busy. If timely ping/pong or ack deadlines matter, experiment with one background task that owns the socket, services control frames, and sends events through `tokio::sync::mpsc::channel(16)`. A spawned Tokio task may outlive the calling function. `async move` transfers what it needs, and `Send` allows it to move across runtime threads. Keep its `JoinHandle` so shutdown can wait for it. [Tokio spawning](https://tokio.rs/tokio/tutorial/spawning) · [Tokio channels](https://tokio.rs/tokio/tutorial/channels)

**Experiment** — With queue capacity 1 and a paused consumer, send 100 numbered events. A blocking `send().await` applies backpressure but can also stall the task servicing control frames. Another policy uses `try_send` and exposes the count of dropped events or terminates with an overflow error. A full queue cannot reliably carry its own loss notification. Keep the count separately or return a terminal error when the receiver drains. Choose one policy, state its consequences, and assert exactly what the slow consumer observes. The Python implementation has configurable queues and counts dropped messages internally. Your test should show what the caller can observe directly.

**Recovery exercise** — Use `tokio::select!` to race a read, a shutdown signal, and the ack deadline. On an eligible transient disconnect, back off with a bounded attempt count, rebuild the handshake, and resubscribe. Mark readiness only after a fresh matching ack. Explicit close, denied credentials, and permanent subscription rejection should end the attempt. A reconnect may lose or repeat events. Document the delivery guarantee your client can actually provide.

**Checkpoint** — Tests cover handshake rejection, wrong channel, ack timeout, two valid data frames, overflow, and explicit close during reconnect. Closing should stop further connection attempts and allow the reader task to finish. Put the REST-only and streaming consumer snippets in your decision log and count the tasks each owns. [Tokio select](https://tokio.rs/tokio/tutorial/select) · [Next · Generate REST bindings](08-generation.md)
