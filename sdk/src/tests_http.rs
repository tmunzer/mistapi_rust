use crate::{CLOUDS, Client, Error, Login, StatusCode, client::Credentials, multipart};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};

async fn peer(
    replies: Vec<(&'static str, &'static str)>,
    session: bool,
) -> (Client, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut client = if session {
        Client::build(
            crate::Endpoints::custom("api.example.test").unwrap(),
            Credentials::Session(Default::default()),
        )
    } else {
        Client::new(CLOUDS[0], "synthetic")
    }
    .unwrap();
    client.base = format!("http://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    let task = tokio::spawn(async move {
        let mut requests = vec![];
        for (status, body) in replies {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            loop {
                assert!(stream.read_buf(&mut bytes).await.unwrap() > 0);
                let text = String::from_utf8_lossy(&bytes);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .lines()
                        .find_map(|s| s.strip_prefix("content-length: "))
                        .map_or(0, |s| s.parse::<usize>().unwrap());
                    if body.len() >= length {
                        requests.push(text.into_owned());
                        break;
                    }
                }
            }
            let reply = format!(
                "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
        requests
    });
    (client, task)
}

#[test]
fn cloud_validation() {
    for host in CLOUDS {
        assert!(Client::new(host, "test").is_ok())
    }
    for host in ["api.example.test:invalid", "https://api.mist.com", ""] {
        assert!(matches!(Client::new(host, "test"), Err(Error::Cloud)));
    }
    assert!(matches!(Client::new(CLOUDS[0], "a\nb"), Err(Error::Auth)));
}

#[tokio::test]
async fn wire_format() {
    let (c, task) = peer(
        vec![
            ("200 OK", "[]"),
            ("201 Created", "{}"),
            ("204 No Content", ""),
        ],
        false,
    )
    .await;
    assert!(matches!(
        c.list_org_sites("..").send().await,
        Err(Error::Argument)
    ));
    assert!(matches!(
        c.get_gateway_default_config().send().await,
        Err(Error::Argument)
    ));
    c.list_org_sites("a/b?#")
        .query(&[("name", "a b&c")])
        .decode::<Vec<Value>>()
        .await
        .unwrap();
    c.create_org_site("org")
        .json(&json!({"name":"Paris"}))
        .send()
        .await
        .unwrap();
    c.import_org_assets("org")
        .multipart(multipart::Form::new().text("file", "data"))
        .send()
        .await
        .unwrap();
    let requests = task.await.unwrap();
    assert!(requests[0].starts_with("GET /api/v1/orgs/a%2Fb%3F%23/sites?name=a+b%26c HTTP"));
    assert!(
        requests
            .iter()
            .all(|s| s.contains("authorization: Token synthetic"))
    );
    assert!(requests[1].starts_with("POST /api/v1/orgs/org/sites "));
    assert!(requests[1].ends_with(r#"{"name":"Paris"}"#));
    assert!(requests[2].contains("multipart/form-data; boundary="));
}

const FIRST: &str = "200 OK\r\nX-Page-Page: 1\r\nX-Page-Limit: 1\r\nX-Page-Total: 2";
#[tokio::test]
async fn pagination() {
    for success in [true, false] {
        let second = if success {
            (
                "200 OK\r\nX-Page-Page: 2\r\nX-Page-Limit: 1\r\nX-Page-Total: 2",
                "[2]",
            )
        } else {
            ("429 Slow\r\nRetry-After: 3", "private detail")
        };
        let (c, task) = peer(vec![(FIRST, "[1]"), second], false).await;
        let result = c
            .list_org_sites("org")
            .query(&[("name", "Paris")])
            .collect_pages::<u64>(1)
            .await;
        if success {
            assert_eq!(result.unwrap(), [1, 2])
        } else {
            assert!(matches!(
                result,
                Err(Error::Http {
                    status: StatusCode::TOO_MANY_REQUESTS,
                    retry_after_seconds: Some(3)
                })
            ));
        }
        assert!(task.await.unwrap()[1].contains("?name=Paris&page=2&limit=1"));
    }
}

const COOKIE: &str =
    "200 OK\r\nSet-Cookie: csrftoken.region=csrf; Path=/\r\nSet-Cookie: sessionid=demo; Path=/";
const PENDING: &str = r#"{"id":"user","two_factor_required":true,"two_factor_passed":false}"#;
const VERIFIED: &str =
    r#"{"id":"user","two_factor_required":true,"two_factor_passed":true,"privileges":[]}"#;

#[tokio::test]
async fn password_and_mfa() {
    for (login, profile) in [("{}", PENDING), (PENDING, r#"{"admin_id":"user"}"#)] {
        let (c, task) = peer(
            vec![
                (COOKIE, login),
                ("200 OK", profile),
                ("200 OK", "{}"),
                ("200 OK", VERIFIED),
                ("204 No Content", ""),
            ],
            true,
        )
        .await;
        let Login::NeedsCode(challenge) = c.begin("user", "password").await.unwrap() else {
            panic!()
        };
        challenge
            .verify("123456")
            .await
            .unwrap()
            .sign_out()
            .await
            .unwrap();
        let req = task.await.unwrap();
        assert!(req[2].starts_with("POST /api/v1/login/two_factor "));
        assert!(req[2].contains("sessionid=demo") && req[2].contains("x-csrftoken: csrf"));
        assert!(req[4].starts_with("POST /api/v1/logout "));
    }
}

#[tokio::test]
async fn unverified_session_is_rejected() {
    for profile in [
        PENDING,
        r#"{"admin_id":"user","privileges":[]}"#,
        r#"{"id":"other","two_factor_required":true,"two_factor_passed":true,"privileges":[]}"#,
    ] {
        let (c, task) = peer(
            vec![
                (COOKIE, "{}"),
                ("200 OK", PENDING),
                ("200 OK", "{}"),
                ("200 OK", profile),
            ],
            true,
        )
        .await;
        let Login::NeedsCode(challenge) = c.begin("user", "password").await.unwrap() else {
            panic!()
        };
        assert!(matches!(challenge.verify("123456").await, Err(Error::Auth)));
        task.await.unwrap();
    }
}
