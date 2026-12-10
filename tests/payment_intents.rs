mod common;

use common::{client, fixture};
use rs_thawani::{ConfirmPaymentIntent, CreatePaymentIntent, PaymentIntentStatus};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn create_should_post_the_payment_intent_and_return_it() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/payment_intents"))
        .and(header("thawani-api-key", "secret"))
        .and(body_json(json!({
            "amount": 1000,
            "client_reference_id": "rs-thawani-pi-1796890895",
            "return_url": "https://example.com/return",
            "metadata": {"customer": "rs-thawani tests"}
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent")))
        .expect(1)
        .mount(&server)
        .await;

    let intent = client(&server)
        .payment_intents()
        .create(
            &CreatePaymentIntent::new("rs-thawani-pi-1796890895", 1000)
                .return_url("https://example.com/return")
                .metadata("customer", "rs-thawani tests"),
        )
        .await
        .unwrap();

    assert_eq!(intent.id, "pi_dVEoYwWcFGUBq4Ppj1Rt");
    assert_eq!(intent.amount, 1000);
    assert_eq!(intent.status, PaymentIntentStatus::RequiresPaymentMethod);
    assert_eq!(intent.payment_method, None);
    assert!(intent.next_action.is_none());
}

#[tokio::test]
async fn create_should_send_the_card_and_expiry_only_when_set() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_json(json!({
            "amount": 1000,
            "client_reference_id": "order-1",
            "return_url": "https://example.com/return",
            "metadata": {},
            "payment_method_id": "card_abc",
            "expire_in_minutes": 60
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent")))
        .expect(1)
        .mount(&server)
        .await;

    let request = CreatePaymentIntent::new("order-1", 1000)
        .return_url("https://example.com/return")
        .payment_method("card_abc")
        .expire_in_minutes(60);

    client(&server)
        .payment_intents()
        .create(&request)
        .await
        .unwrap();
}

#[test]
fn unknown_payment_intent_status_should_still_parse() {
    let status: PaymentIntentStatus = serde_json::from_value(json!("something_new")).unwrap();

    assert_eq!(status, PaymentIntentStatus::Unknown);
}

#[tokio::test]
async fn retrieve_should_get_the_payment_intent_by_id() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/payment_intents/pi_dVEoYwWcFGUBq4Ppj1Rt"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent")))
        .expect(1)
        .mount(&server)
        .await;

    let intent = client(&server)
        .payment_intents()
        .retrieve("pi_dVEoYwWcFGUBq4Ppj1Rt")
        .await
        .unwrap();

    assert_eq!(intent.client_reference_id, "rs-thawani-pi-1796890895");
}

#[tokio::test]
async fn retrieve_should_report_a_missing_payment_intent_as_not_found() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "success": false, "code": 4003, "description": "Payment intent not found"
        })))
        .mount(&server)
        .await;

    let error = client(&server)
        .payment_intents()
        .retrieve("pi_missing")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
async fn retrieve_by_reference_should_put_the_reference_before_the_suffix() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/payment_intents/order%2F42/reference"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent")))
        .expect(1)
        .mount(&server)
        .await;

    let intent = client(&server)
        .payment_intents()
        .retrieve_by_reference("order/42")
        .await
        .unwrap();

    assert_eq!(intent.id, "pi_dVEoYwWcFGUBq4Ppj1Rt");
}

#[tokio::test]
async fn list_should_send_the_page_number_as_skip() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/payment_intents"))
        .and(query_param("limit", "2"))
        .and(query_param("skip", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent_list")))
        .expect(1)
        .mount(&server)
        .await;

    let intents = client(&server).payment_intents().list(2, 0).await.unwrap();

    assert_eq!(intents.len(), 2);
    assert_eq!(intents[1].status, PaymentIntentStatus::Cancelled);
    assert!(intents[1].metadata.is_empty());
}

#[tokio::test]
async fn cancel_should_post_with_a_zero_content_length() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/api/v1/payment_intents/pi_dVEoYwWcFGUBq4Ppj1Rt/cancel",
        ))
        .and(header("content-length", "0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent_cancelled")))
        .expect(1)
        .mount(&server)
        .await;

    let intent = client(&server)
        .payment_intents()
        .cancel("pi_dVEoYwWcFGUBq4Ppj1Rt")
        .await
        .unwrap();

    assert_eq!(intent.status, PaymentIntentStatus::Cancelled);
}

#[tokio::test]
async fn confirm_should_post_an_empty_object() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/api/v1/payment_intents/pi_dVEoYwWcFGUBq4Ppj1Rt/confirm",
        ))
        .and(header("thawani-api-key", "secret"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent")))
        .expect(1)
        .mount(&server)
        .await;

    let intent = client(&server)
        .payment_intents()
        .confirm("pi_dVEoYwWcFGUBq4Ppj1Rt")
        .await
        .unwrap();

    assert_eq!(intent.id, "pi_dVEoYwWcFGUBq4Ppj1Rt");
}

#[tokio::test]
async fn confirm_with_should_send_the_card_and_amount() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/payment_intents/pi_abc/confirm"))
        .and(body_json(
            json!({"payment_method_id": "card_abc", "amount": 100}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent")))
        .expect(1)
        .mount(&server)
        .await;

    let confirmation = ConfirmPaymentIntent::new()
        .payment_method("card_abc")
        .amount(100);

    client(&server)
        .payment_intents()
        .confirm_with("pi_abc", &confirmation)
        .await
        .unwrap();
}

#[tokio::test]
async fn create_with_a_card_should_wait_for_confirmation() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/payment_intents"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(fixture("payment_intent_requires_confirmation")),
        )
        .mount(&server)
        .await;

    let intent = client(&server)
        .payment_intents()
        .create(
            &CreatePaymentIntent::new("rs-thawani-issue28-1796896119-pi", 1200)
                .return_url("https://example.com/return")
                .payment_method("card_OgjQ0jLEihPztKt3OCCRQdwGem"),
        )
        .await
        .unwrap();

    assert_eq!(intent.status, PaymentIntentStatus::RequiresConfirmation);
    assert_eq!(
        intent.payment_method.as_deref(),
        Some("card_OgjQ0jLEihPztKt3OCCRQdwGem")
    );
}

#[tokio::test]
async fn confirm_should_read_the_next_action() {
    // Captured from the sandbox after confirming an intent on a saved card.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/api/v1/payment_intents/pi_j9CW2LUsIFFnnybnBSXB/confirm",
        ))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(fixture("payment_intent_requires_action")),
        )
        .mount(&server)
        .await;

    let intent = client(&server)
        .payment_intents()
        .confirm("pi_j9CW2LUsIFFnnybnBSXB")
        .await
        .unwrap();

    assert_eq!(intent.status, PaymentIntentStatus::RequiresAction);
    let next = intent.next_action.unwrap();
    assert!(
        next.url
            .unwrap()
            .starts_with("https://uatcheckout.thawani.om/api/v1/pay/authorize/")
    );
    assert_eq!(
        next.return_url.as_deref(),
        Some("https://example.com/return")
    );
}

#[tokio::test]
async fn retrieve_should_read_a_succeeded_payment_intent() {
    // Captured from the sandbox after the cardholder entered the OTP.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/payment_intents/pi_j9CW2LUsIFFnnybnBSXB"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_intent_succeeded")))
        .mount(&server)
        .await;

    let intent = client(&server)
        .payment_intents()
        .retrieve("pi_j9CW2LUsIFFnnybnBSXB")
        .await
        .unwrap();

    assert_eq!(intent.status, PaymentIntentStatus::Succeeded);
    assert!(intent.next_action.is_none());
    assert_eq!(intent.amount, 1200);
}
