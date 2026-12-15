#![doc = include_str!("../README.md")]
mod auth;
mod client;
#[rustfmt::skip]
mod generated;
mod ids;
pub mod websocket;
pub use auth::{Challenge, Login};
pub use client::{CLOUDS, Call, Client, Endpoints, Error};
pub use generated::API_VERSION;
pub use ids::OrgId;
pub use reqwest::{Response, StatusCode, multipart};
#[cfg(test)]
mod tests_http;

/// A site as seen by a caller listing an organization's sites.
#[derive(Debug, PartialEq, Eq)]
pub struct Site {
    id: String,
    name: String,
}

impl Site {
    pub fn new(id: String, name: String) -> Self {
        Self { id, name }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn rename(&mut self, name: String) {
        self.name = name;
    }
}

#[cfg(test)]
mod tests {
    use super::Site;

    #[test]
    fn two_reads_can_borrow_the_same_name() {
        let site = Site::new("site-1".to_owned(), "Paris".to_owned());
        let first = site.name();
        let second = site.name();
        assert_eq!((first, second), ("Paris", "Paris"));
    }
    #[test]
    fn rename_preserves_identity() {
        let mut site = Site::new("site-1".to_owned(), "Paris".to_owned());
        site.rename("Paris HQ".to_owned());
        assert_eq!(site.name(), "Paris HQ");
        assert_eq!(site.id(), "site-1");
    }
}
