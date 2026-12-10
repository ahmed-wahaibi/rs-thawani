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
