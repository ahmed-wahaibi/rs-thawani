mod common;

use common::{client, fixture};
use rs_thawani::TransactionStatus;
use serde_json::json;
use wiremock::matchers::{header, method, path};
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
