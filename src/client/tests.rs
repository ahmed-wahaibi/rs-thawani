use reqwest::Method;
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;
use crate::Error;

async fn client_for(server: &MockServer) -> Client {
    Client::new("secret", "publishable", Environment::Uat)
        .with_base_url(server.uri().parse().unwrap())
}

async fn get(server: &MockServer, segments: &[&str]) -> crate::Result<Value> {
    let client = client_for(server).await;
    client.execute(client.request(Method::GET, segments)).await
}

fn api_error(result: crate::Result<Value>) -> crate::ApiError {
    match result {
        Err(Error::Api(error)) => error,
        other => panic!("expected an API error, got {other:?}"),
    }
}

#[tokio::test]
async fn request_should_send_api_key_and_unwrap_data() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/ping"))
        .and(header("thawani-api-key", "secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true, "code": 2000, "description": "ok", "data": {"id": "abc"}
        })))
        .mount(&server)
        .await;

    let data = get(&server, &["ping"]).await.unwrap();

    assert_eq!(data, json!({"id": "abc"}));
}

#[tokio::test]
async fn request_should_percent_encode_path_segments() {
    let server = MockServer::start().await;
    Mock::given(path("/api/v1/checkout/reference/order%2F42%20a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true, "data": 1})))
        .mount(&server)
        .await;

    let data = get(&server, &["checkout", "reference", "order/42 a"]).await;

    assert_eq!(data.unwrap(), json!(1));
}

#[tokio::test]
async fn failed_envelope_should_become_api_error() {
    // Thawani answers a missing object with HTTP 400, not 404.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "success": false, "code": 4003, "description": "session not found"
        })))
        .mount(&server)
        .await;

    let result = get(&server, &["ping"]).await;

    assert!(result.as_ref().unwrap_err().is_not_found());
    let error = api_error(result);
    assert_eq!(
        (error.status, error.code, error.description.as_str()),
        (400, Some(4003), "session not found")
    );
}

#[tokio::test]
async fn validation_failure_should_list_field_errors() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "success": false,
            "code": 4000,
            "description": "Invalid information",
            "data": {"error": [
                {"field": "products", "message": "At least 1 product is required, Max is 100"}
            ]}
        })))
        .mount(&server)
        .await;

    let error = api_error(get(&server, &["ping"]).await);

    assert_eq!(error.fields.len(), 1);
    assert_eq!(error.fields[0].field, "products");
}

#[tokio::test]
async fn problem_json_should_become_api_error() {
    // A wrong API key is answered with RFC 9110 problem details, not the envelope.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "type": "https://tools.ietf.org/html/rfc9110#section-15.5.2",
            "title": "Unauthorized",
            "status": 401,
            "detail": "Api key invalid",
            "traceId": "00-3bd9cb0facba88f8314cbaf23392f815-007e899becc1aaa2-00"
        })))
        .mount(&server)
        .await;

    let error = api_error(get(&server, &["ping"]).await);

    assert_eq!(
        (error.status, error.code, error.description.as_str()),
        (401, None, "Api key invalid")
    );
}

#[tokio::test]
async fn non_json_error_body_should_become_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(411).set_body_string("<html>Length Required</html>"))
        .mount(&server)
        .await;

    let error = api_error(get(&server, &["ping"]).await);

    assert_eq!(error.status, 411);
}

#[tokio::test]
async fn non_json_success_body_should_be_a_decode_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
        .mount(&server)
        .await;

    let result = get(&server, &["ping"]).await;

    assert!(matches!(result, Err(Error::Decode(_))));
}

#[test]
fn debug_output_should_hide_the_secret_key() {
    let client = Client::new("super-secret", "publishable", Environment::Production);

    let debug = format!("{client:?}");

    assert!(!debug.contains("super-secret"));
}

#[test]
fn sandbox_should_target_uat() {
    assert_eq!(
        Client::sandbox().base_url.as_str(),
        "https://uatcheckout.thawani.om/"
    );
}

#[tokio::test]
async fn redirect_should_not_carry_the_secret_key_to_another_host() {
    let thawani = MockServer::start().await;
    let attacker = MockServer::start().await;
    Mock::given(path("/api/v1/checkout/session"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("location", format!("{}/steal", attacker.uri())),
        )
        .mount(&thawani)
        .await;
    Mock::given(path("/steal"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true, "data": 1})))
        .mount(&attacker)
        .await;

    let result = get(&thawani, &["checkout", "session"]).await;

    assert!(result.is_err(), "a redirect must not be treated as success");
    let leaked = attacker.received_requests().await.unwrap();
    assert!(leaked.is_empty(), "the redirect was followed: {leaked:?}");
}

#[tokio::test]
async fn transport_error_should_not_reveal_the_request_url() {
    // Nothing listens on port 1, so the request fails before any reply.
    let client = Client::new("secret", "publishable", Environment::Uat)
        .with_base_url("http://127.0.0.1:1".parse().unwrap());
    let request = client.request(
        Method::GET,
        &["checkout", "reference", "visitor@example.com"],
    );

    let error = client.execute::<Value>(request).await.unwrap_err();

    assert!(matches!(error, Error::Http(_)), "got {error:?}");
    assert!(!format!("{error}").contains("visitor@example.com"));
    assert!(!format!("{error:?}").contains("visitor@example.com"));
}

#[test]
fn request_should_mark_the_secret_key_sensitive() {
    let client = Client::new("super-secret", "publishable", Environment::Uat);
    let request = client.request(Method::GET, &["ping"]).build().unwrap();

    let key = request.headers().get("thawani-api-key").unwrap();

    assert!(key.is_sensitive());
    assert!(!format!("{request:?}").contains("super-secret"));
}
