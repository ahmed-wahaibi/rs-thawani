mod common;

use common::{client, fixture};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn list_should_ask_for_the_cards_of_one_customer() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/payment_methods"))
        .and(header("thawani-api-key", "secret"))
        .and(query_param("customer_id", "cus_123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_method_list")))
        .expect(1)
        .mount(&server)
        .await;

    let cards = client(&server)
        .payment_methods()
        .list("cus_123")
        .await
        .unwrap();

    assert_eq!(cards.len(), 2);
    assert_eq!(cards[0].id, "card_zK5a7sd98wdwe78TbiSUyLUjann6xFx");
    assert_eq!(cards[0].masked_card.as_deref(), Some("XXXX XXXX XXXX 4242"));
    assert_eq!(
        (cards[0].expiry_month, cards[0].expiry_year),
        (Some(12), Some(2030))
    );
    assert_eq!(cards[0].brand.as_deref(), Some("Visa"));
}

#[tokio::test]
async fn list_should_read_numbers_sent_as_strings() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("payment_method_list")))
        .mount(&server)
        .await;

    let cards = client(&server)
        .payment_methods()
        .list("cus_123")
        .await
        .unwrap();

    assert_eq!(cards[1].bin, Some(445653));
    assert_eq!(
        (cards[1].expiry_month, cards[1].expiry_year),
        (Some(1), None)
    );
}

#[tokio::test]
async fn list_should_be_empty_when_the_customer_has_no_cards() {
    // Thawani answers a customer without saved cards with an error.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "success": false, "code": 4003, "description": "Payment method not found"
        })))
        .mount(&server)
        .await;

    let cards = client(&server)
        .payment_methods()
        .list("cus_123")
        .await
        .unwrap();

    assert!(cards.is_empty());
}

#[tokio::test]
async fn list_should_fail_for_a_missing_customer() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "success": false, "code": 4003, "description": "Customer not found"
        })))
        .mount(&server)
        .await;

    let error = client(&server)
        .payment_methods()
        .list("cus_missing")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}
