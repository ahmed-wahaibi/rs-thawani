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
