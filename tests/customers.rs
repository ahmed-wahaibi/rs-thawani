mod common;

use common::{client, fixture};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path, query_param};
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

#[tokio::test]
async fn list_should_send_the_page_number_as_skip() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/customers"))
        .and(query_param("limit", "2"))
        .and(query_param("skip", "3"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("customer_list")))
        .expect(1)
        .mount(&server)
        .await;

    let customers = client(&server).customers().list(2, 3).await.unwrap();

    assert_eq!(customers.len(), 2);
    assert_eq!(customers[0].id, "cus_varLYnm2MWc8YfGW");
}

#[tokio::test]
async fn list_should_ask_for_the_first_page_when_given_page_zero() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(query_param("skip", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("customer_list")))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server).customers().list(2, 0).await;

    assert!(result.is_ok());
}

#[tokio::test]
async fn delete_should_send_delete_for_the_customer() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/api/v1/customers/cus_4an7764RAw7Mddl1"))
        .and(header("thawani-api-key", "secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true, "code": 2003, "description": "Customer deleted successfully"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server)
        .customers()
        .delete("cus_4an7764RAw7Mddl1")
        .await;

    assert!(result.is_ok());
}

#[tokio::test]
async fn delete_should_report_a_missing_customer_as_not_found() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "success": false, "code": 4003, "description": "Customer not found"
        })))
        .mount(&server)
        .await;

    let error = client(&server)
        .customers()
        .delete("cus_missing")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}
