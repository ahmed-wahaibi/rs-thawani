#![allow(dead_code)]

use rs_thawani::{Client, Environment};
use serde_json::Value;
use wiremock::MockServer;

/// A client pointed at the mock server.
pub fn client(server: &MockServer) -> Client {
    Client::new("secret", "publishable", Environment::Uat)
        .with_base_url(server.uri().parse().unwrap())
}

/// A response captured from the UAT sandbox, stored in `tests/fixtures`.
pub fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}
