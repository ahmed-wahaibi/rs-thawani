mod common;

use common::{client, fixture};
use rs_thawani::{Client, CreateSession, Environment, PaymentStatus};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn create_should_post_the_session_and_return_it() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/checkout/session"))
        .and(header("thawani-api-key", "secret"))
        .and(body_json(json!({
            "client_reference_id": "rs-thawani-probe-1796889630",
            "mode": "payment",
            "products": [{"name": "Coffee beans", "quantity": 2, "unit_amount": 1500}],
            "success_url": "https://example.com/success",
            "cancel_url": "https://example.com/cancel",
            "metadata": {"customer_name": "Test"}
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session")))
        .expect(1)
        .mount(&server)
        .await;

    let session = client(&server)
        .checkout()
        .create(
            &CreateSession::new("rs-thawani-probe-1796889630")
                .success_url("https://example.com/success")
                .cancel_url("https://example.com/cancel")
                .product("Coffee beans", 2, 1500)
                .metadata("customer_name", "Test"),
        )
        .await
        .unwrap();

    assert_eq!(
        session.session_id,
        "checkout_qhe9D82w4ZiV2IK9kDqxSvmH31BcKt2ASoPdjLboJ2PmdZesI5"
    );
    assert_eq!(session.total_amount, 3000);
    assert_eq!(session.payment_status, PaymentStatus::Unpaid);
    assert_eq!(session.invoice, "20261210244185");
    assert_eq!(session.metadata["customer_name"], "Test");
    assert!(!session.is_paid());
}

#[tokio::test]
async fn create_should_send_optional_fields_only_when_set() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_json(json!({
            "client_reference_id": "order-1",
            "mode": "payment",
            "products": [],
            "success_url": "https://example.com/success",
            "cancel_url": "https://example.com/cancel",
            "metadata": {},
            "customer_id": "cus_123",
            "save_card_on_success": true,
            "expire_in_minutes": 60
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session")))
        .expect(1)
        .mount(&server)
        .await;

    let request = CreateSession::new("order-1")
        .success_url("https://example.com/success")
        .cancel_url("https://example.com/cancel")
        .customer("cus_123")
        .save_card_on_success(true)
        .expire_in_minutes(60);

    client(&server).checkout().create(&request).await.unwrap();
}

#[test]
fn unknown_payment_status_should_still_parse() {
    let status: PaymentStatus = serde_json::from_value(json!("something_new")).unwrap();

    assert_eq!(status, PaymentStatus::Unknown);
}

#[test]
fn payment_url_should_point_at_the_uat_payment_page() {
    let client = Client::new("secret", "pk_123", Environment::Uat);

    let url = client.checkout().payment_url("checkout_abc");

    assert_eq!(
        url,
        "https://uatcheckout.thawani.om/pay/checkout_abc?key=pk_123"
    );
}

#[test]
fn payment_url_should_point_at_the_production_payment_page() {
    let client = Client::new("secret", "pk_123", Environment::Production);

    let url = client.checkout().payment_url("checkout_abc");

    assert_eq!(
        url,
        "https://checkout.thawani.om/pay/checkout_abc?key=pk_123"
    );
}

#[test]
fn payment_url_should_never_contain_the_secret_key() {
    let client = Client::new("secret", "pk_123", Environment::Uat);

    assert!(
        !client
            .checkout()
            .payment_url("checkout_abc")
            .contains("secret")
    );
}

#[tokio::test]
async fn retrieve_should_get_the_session_by_id() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/checkout/session/checkout_abc"))
        .and(header("thawani-api-key", "secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session")))
        .expect(1)
        .mount(&server)
        .await;

    let session = client(&server)
        .checkout()
        .retrieve("checkout_abc")
        .await
        .unwrap();

    assert_eq!(session.client_reference_id, "rs-thawani-probe-1796889630");
}

#[tokio::test]
async fn retrieve_should_report_a_missing_session_as_not_found() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "success": false, "code": 4003, "description": "session not found"
        })))
        .mount(&server)
        .await;

    let error = client(&server)
        .checkout()
        .retrieve("checkout_missing")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
async fn retrieve_by_reference_should_get_the_session_by_client_reference() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/checkout/reference/order-1042"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session")))
        .expect(1)
        .mount(&server)
        .await;

    let session = client(&server)
        .checkout()
        .retrieve_by_reference("order-1042")
        .await
        .unwrap();

    assert_eq!(session.invoice, "20261210244185");
}

#[tokio::test]
async fn retrieve_by_reference_should_encode_the_reference() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/checkout/reference/order%2F42%20a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session")))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server)
        .checkout()
        .retrieve_by_reference("order/42 a")
        .await;

    assert!(result.is_ok());
}

#[tokio::test]
async fn retrieve_by_invoice_should_get_the_session_by_invoice_number() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/checkout/invoice/20261210244185"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session")))
        .expect(1)
        .mount(&server)
        .await;

    let session = client(&server)
        .checkout()
        .retrieve_by_invoice("20261210244185")
        .await
        .unwrap();

    assert_eq!(
        session.session_id,
        "checkout_qhe9D82w4ZiV2IK9kDqxSvmH31BcKt2ASoPdjLboJ2PmdZesI5"
    );
}

#[tokio::test]
async fn list_should_send_the_page_number_as_skip() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/checkout/session"))
        .and(query_param("limit", "2"))
        .and(query_param("skip", "10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session_list")))
        .expect(1)
        .mount(&server)
        .await;

    let sessions = client(&server).checkout().list(2, 10).await.unwrap();

    assert_eq!(sessions.len(), 2);
    assert!(sessions[1].is_paid());
}

#[tokio::test]
async fn list_should_read_null_products_and_metadata_as_empty() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session_list")))
        .mount(&server)
        .await;

    let sessions = client(&server).checkout().list(2, 0).await.unwrap();

    assert!(sessions[1].products.is_empty());
    assert!(sessions[1].metadata.is_empty());
}

#[tokio::test]
async fn cancel_should_post_with_a_zero_content_length() {
    // Thawani answers HTTP 411 when a POST has no Content-Length header.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/checkout/checkout_abc/cancel"))
        .and(header("content-length", "0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true,
            "code": 2105,
            "description": "Checkout session cancelled successfully"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server).checkout().cancel("checkout_abc").await;

    assert!(result.is_ok());
}

#[tokio::test]
async fn cancel_should_fail_for_a_missing_session() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "success": false, "code": 4003, "description": "Checkout session not found"
        })))
        .mount(&server)
        .await;

    let error = client(&server)
        .checkout()
        .cancel("checkout_missing")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
async fn list_should_ask_for_the_first_page_when_given_page_zero() {
    // Pages start at 1. Thawani treats `skip` as a page number, not an offset.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(query_param("limit", "5"))
        .and(query_param("skip", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("session_list")))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server).checkout().list(5, 0).await;

    assert!(result.is_ok());
}
