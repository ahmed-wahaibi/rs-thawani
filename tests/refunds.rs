mod common;

use common::{client, fixture};
use rs_thawani::{CreateRefund, TransactionStatus};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn retrieve_should_get_the_refund_by_id() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/refunds/2026121085805"))
        .and(header("thawani-api-key", "secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("refund")))
        .expect(1)
        .mount(&server)
        .await;

    let refund = client(&server)
        .refunds()
        .retrieve("2026121085805")
        .await
        .unwrap();

    assert_eq!(refund.payment_id.as_deref(), Some("2026121085804"));
    assert_eq!(refund.amount, 990);
    assert_eq!(refund.status, TransactionStatus::Successful);
    assert_eq!(refund.reason.as_deref(), Some("Bytes order refund"));
}

#[tokio::test]
async fn retrieve_should_report_a_missing_refund_as_not_found() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "success": false, "code": 4003, "description": "Refund not found"
        })))
        .mount(&server)
        .await;

    let error = client(&server).refunds().retrieve("999").await.unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
async fn list_should_send_the_page_number_as_skip() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/refunds"))
        .and(query_param("limit", "2"))
        .and(query_param("skip", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("refund_list")))
        .expect(1)
        .mount(&server)
        .await;

    let refunds = client(&server).refunds().list(2, 0).await.unwrap();

    assert_eq!(refunds.len(), 2);
    assert_eq!(refunds[1].refund_id, "2026121085801");
    assert_eq!(refunds[1].metadata["refund_reference"], "GFR-4");
}

#[tokio::test]
async fn create_should_post_a_full_refund() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/refunds"))
        .and(header("thawani-api-key", "secret"))
        .and(body_json(json!({
            "payment_id": "2026121085804",
            "reason": "Bytes order refund",
            "metadata": {"refund_reference": "bytes-refund-P32MU5qwkfykYdhUYDn5sk"}
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("refund")))
        .expect(1)
        .mount(&server)
        .await;

    let refund = client(&server)
        .refunds()
        .create(
            &CreateRefund::new("2026121085804", "Bytes order refund")
                .metadata("refund_reference", "bytes-refund-P32MU5qwkfykYdhUYDn5sk"),
        )
        .await
        .unwrap();

    assert_eq!(refund.refund_id, "2026121085805");
    assert_eq!(refund.amount, 990);
}

#[tokio::test]
async fn create_should_send_the_amount_for_a_partial_refund() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_json(json!({
            "payment_id": "2026121085804",
            "reason": "One item returned",
            "metadata": {},
            "amount": 500
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("refund")))
        .expect(1)
        .mount(&server)
        .await;

    let request = CreateRefund::new("2026121085804", "One item returned").amount(500);

    client(&server).refunds().create(&request).await.unwrap();
}

#[tokio::test]
async fn create_should_surface_the_already_refunded_code() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "success": false, "code": 4301, "description": "Payment already refunded"
        })))
        .mount(&server)
        .await;

    let error = client(&server)
        .refunds()
        .create(&CreateRefund::new("2026121085804", "Paid twice"))
        .await
        .unwrap_err();

    assert_eq!(error.as_api().unwrap().code, Some(4301));
}

#[tokio::test]
async fn create_should_read_a_same_day_refund_that_ignored_the_amount() {
    // Captured from the sandbox: 400 baisa of a 1000 baisa payment was asked
    // for on the day of the payment. Thawani voided the whole payment.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_json(json!({
            "payment_id": "2026121085919",
            "reason": "rs-thawani issue 28",
            "metadata": {"issue": "28"},
            "amount": 400
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("refund_created")))
        .expect(1)
        .mount(&server)
        .await;

    let refund = client(&server)
        .refunds()
        .create(
            &CreateRefund::new("2026121085919", "rs-thawani issue 28")
                .metadata("issue", "28")
                .amount(400),
        )
        .await
        .unwrap();

    assert_eq!(refund.amount, 1000);
    assert_eq!(refund.refund_id, "2026121085921");
    assert_eq!(refund.status, TransactionStatus::Successful);
}
