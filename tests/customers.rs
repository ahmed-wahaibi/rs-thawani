mod common;

use common::{client, fixture};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn create_should_post_the_client_customer_id() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/customers"))
        .and(header("thawani-api-key", "secret"))
        .and(body_json(json!({"client_customer_id": "user-42"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("customer")))
        .expect(1)
        .mount(&server)
        .await;

    let customer = client(&server).customers().create("user-42").await.unwrap();

    assert_eq!(customer.id, "cus_4an7764RAw7Mddl1");
    assert_eq!(customer.customer_client_id, "rs-thawani-probe-1796890315");
}

#[tokio::test]
async fn retrieve_should_get_the_customer_by_id() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/customers/cus_4an7764RAw7Mddl1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("customer")))
        .expect(1)
        .mount(&server)
        .await;

    let customer = client(&server)
        .customers()
        .retrieve("cus_4an7764RAw7Mddl1")
        .await
        .unwrap();

    assert_eq!(customer.id, "cus_4an7764RAw7Mddl1");
}

#[tokio::test]
async fn retrieve_should_treat_a_reply_without_data_as_not_found() {
    // For an unknown customer Thawani answers HTTP 200 with success true
    // and no data at all.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true, "code": 2000, "description": "Customers retrieved successfully"
        })))
        .mount(&server)
        .await;

    let error = client(&server)
        .customers()
        .retrieve("cus_missing")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}
