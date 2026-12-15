use crate::{Client, Endpoints, Error, client::Credentials};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

#[derive(PartialEq)]
enum Mfa {
    Unknown,
    NotRequired,
    Pending,
    Passed,
}

pub enum Login {
    Ready(Client),
    NeedsCode(Challenge),
}

/// Dropping this value cancels the local attempt. A code can be tried once.
pub struct Challenge {
    client: Client,
    identity: String,
    started: Instant,
}

impl Endpoints {
    /// Start a password session on the configured endpoints.
    pub async fn sign_in(self, email: &str, password: &str) -> Result<Login, Error> {
        let client = Client::build(self, Credentials::Session(Default::default()))?;
        client.begin(email, password).await
    }
}

impl Client {
    /// Sign in on a trusted public or custom hostname, optionally with a port.
    pub async fn sign_in(host: &str, email: &str, password: &str) -> Result<Login, Error> {
        Endpoints::custom(host)?.sign_in(email, password).await
    }
    pub(crate) async fn begin(self, email: &str, password: &str) -> Result<Login, Error> {
        let login: Value = self
            .login()
            .json(&json!({"email":email,"password":password}))
            .decode()
            .await?;
        let initial = mfa(&login)?;
        let (id, state, privileges) = self.verify_identity().await?;
        let passed = match (initial, state) {
            (Mfa::Pending, _) | (_, Mfa::Pending) => false,
            (Mfa::Unknown, Mfa::Unknown) => return Err(Error::Auth),
            _ => true,
        };
        if passed && !privileges {
            return Err(Error::Auth);
        }
        if passed {
            Ok(Login::Ready(self))
        } else {
            Ok(Login::NeedsCode(Challenge {
                client: self,
                identity: id,
                started: Instant::now(),
            }))
        }
    }
    async fn verify_identity(&self) -> Result<(String, Mfa, bool), Error> {
        let profile: Value = self.get_self().decode().await?;
        let id = profile
            .get("admin_id")
            .unwrap_or(&profile["id"])
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(Error::Auth)?;
        Ok((
            id.to_owned(),
            mfa(&profile)?,
            profile["privileges"].is_array(),
        ))
    }
    pub async fn sign_out(self) -> Result<(), Error> {
        if matches!(self.credentials, Credentials::Session(_)) {
            self.logout().send().await?;
        }
        Ok(())
    }
}
impl Challenge {
    pub async fn verify(self, code: &str) -> Result<Client, Error> {
        if self.started.elapsed() >= Duration::from_secs(300) || code.is_empty() {
            return Err(Error::Auth);
        }
        self.client
            .two_factor()
            .json(&json!({"two_factor":code}))
            .send()
            .await?;
        let (id, passed, privileges) = self.client.verify_identity().await?;
        if passed != Mfa::Passed || !privileges || id != self.identity {
            return Err(Error::Auth);
        }
        Ok(self.client)
    }
}

fn mfa(value: &Value) -> Result<Mfa, Error> {
    let obj = value.as_object().ok_or(Error::Auth)?;
    match (obj.get("two_factor_required"), obj.get("two_factor_passed")) {
        (None, None) => Ok(Mfa::Unknown),
        (Some(Value::Bool(false)), None | Some(Value::Bool(_))) => Ok(Mfa::NotRequired),
        (Some(Value::Bool(true)), Some(Value::Bool(passed))) => {
            Ok(if *passed { Mfa::Passed } else { Mfa::Pending })
        }
        _ => Err(Error::Auth),
    }
}
