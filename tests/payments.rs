mod common;

use common::{client, fixture};
use rs_thawani::TransactionStatus;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn list_for_invoice_should_filter_by_checkout_invoice() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/payments"))
        .and(header("thawani-api-key", "secret"))
        .and(query_param("checkout_invoice", "20261210244183"))
        .and(query_param("limit", "5"))
        .and(query_param("skip", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_list")))
        .expect(1)
        .mount(&server)
        .await;

    let payments = client(&server)
        .payments()
        .list_for_invoice("20261210244183", 5, 1)
        .await
        .unwrap();

    assert_eq!(payments.len(), 1);
    assert_eq!(payments[0].payment_id, "2026121085863");
    assert_eq!(payments[0].status, TransactionStatus::Successful);
    assert_eq!((payments[0].amount, payments[0].fee), (21450, 321));
}

#[tokio::test]
async fn list_for_payment_intent_should_filter_by_payment_intent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/payments"))
        .and(query_param("payment_intent", "pi_123"))
        .and(query_param("limit", "5"))
        .and(query_param("skip", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_list")))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server)
        .payments()
        .list_for_payment_intent("pi_123", 5, 0)
        .await;

    assert!(result.is_ok());
}

#[tokio::test]
async fn retrieve_should_get_the_payment_by_id() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/payments/2026121085863"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment")))
        .expect(1)
        .mount(&server)
        .await;

    let payment = client(&server)
        .payments()
        .retrieve("2026121085863")
        .await
        .unwrap();

    assert_eq!(payment.masked_card.as_deref(), Some("4242 42XX XXXX 4242"));
    assert_eq!(payment.checkout_invoice.as_deref(), Some("20261210244183"));
    assert!(!payment.refunded);
}

#[tokio::test]
async fn retrieve_should_read_the_refunds_of_a_refunded_payment() {
    // Refunds nested in a payment come without a payment_id of their own.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_refunded")))
        .mount(&server)
        .await;

    let payment = client(&server)
        .payments()
        .retrieve("2026121085804")
        .await
        .unwrap();

    assert!(payment.refunded);
    assert_eq!(payment.refunds.len(), 1);
    assert_eq!(payment.refunds[0].refund_id, "2026121085805");
    assert_eq!(payment.refunds[0].payment_id, None);
}

#[tokio::test]
async fn retrieve_should_report_a_missing_payment_as_not_found() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
            "success": false, "code": 4003, "description": "Payment not found"
        })))
        .mount(&server)
        .await;

    let error = client(&server)
        .payments()
        .retrieve("999")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
async fn list_for_payment_intent_should_read_a_payment_without_an_invoice() {
    // Captured from the sandbox: a charge made through a payment intent
    // names the intent and has no checkout invoice.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(query_param("payment_intent", "pi_j9CW2LUsIFFnnybnBSXB"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_list_for_intent")))
        .mount(&server)
        .await;

    let payments = client(&server)
        .payments()
        .list_for_payment_intent("pi_j9CW2LUsIFFnnybnBSXB", 5, 1)
        .await
        .unwrap();

    assert_eq!(
        payments[0].payment_intent.as_deref(),
        Some("pi_j9CW2LUsIFFnnybnBSXB")
    );
    assert_eq!(payments[0].checkout_invoice, None);
    assert_eq!((payments[0].amount, payments[0].fee), (1200, 18));
    assert_eq!(payments[0].status, TransactionStatus::Successful);
}
