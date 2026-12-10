//! Checks against Thawani's UAT sandbox, using the test keys from their docs.
//! These need the network, so they are skipped by default. Run them with:
//!
//! ```text
//! cargo test --test live -- --ignored
//! ```

use std::time::{SystemTime, UNIX_EPOCH};

use rs_thawani::{
    Client, ConfirmPaymentIntent, CreatePaymentIntent, CreateRefund, CreateSession,
    PaymentIntentStatus, PaymentStatus,
};

/// A reference nobody else in the shared sandbox will be using.
fn unique(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("rs-thawani-{prefix}-{nanos}")
}

/// A customer and card saved in the sandbox on 2026-12-10 by paying a
/// session with Thawani's test card. Saving a card takes a browser, so the
/// tests reuse this one. If the sandbox is ever wiped, pay a new session
/// with `save_card_on_success(true)` and update these two ids.
const SAVED_CARD_CUSTOMER: &str = "cus_0iuO8hc2ollSHwgQ";
const SAVED_CARD: &str = "card_OgjQ0jLEihPztKt3OCCRQdwGem";
/// A payment intent charged on that card the same day, OTP entered by hand.
const SUCCEEDED_INTENT: &str = "pi_j9CW2LUsIFFnnybnBSXB";

/// Removes a customer made by a test. Uses a plain HTTP call so tests do
/// not depend on endpoints that are tested elsewhere.
async fn cleanup_customer(customer_id: &str) -> reqwest::Result<()> {
    reqwest::Client::new()
        .delete(format!(
            "https://uatcheckout.thawani.om/api/v1/customers/{customer_id}"
        ))
        .header("thawani-api-key", "rRQ26GcsZzoEhbrP2HZvLYDbn9C9et")
        .send()
        .await?;
    Ok(())
}

fn new_payment_intent(reference: &str) -> CreatePaymentIntent {
    CreatePaymentIntent::new(reference, 1000)
        .return_url("https://example.com/return")
        .metadata("customer", "rs-thawani tests")
}

fn new_session(reference: &str) -> CreateSession {
    CreateSession::new(reference)
        .success_url("https://example.com/success")
        .cancel_url("https://example.com/cancel")
        .product("Coffee beans", 2, 1500)
        .metadata("customer_name", "rs-thawani tests")
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn create_session() {
    let reference = unique("create");

    let session = Client::sandbox()
        .checkout()
        .create(&new_session(&reference))
        .await
        .unwrap();

    assert_eq!(session.client_reference_id, reference);
    assert_eq!(session.total_amount, 3000);
    assert_eq!(session.payment_status, PaymentStatus::Unpaid);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn create_session_without_products_is_rejected() {
    let request = CreateSession::new(unique("invalid"))
        .success_url("https://example.com/success")
        .cancel_url("https://example.com/cancel");

    let error = Client::sandbox()
        .checkout()
        .create(&request)
        .await
        .unwrap_err();

    let api = error.as_api().expect("an API error");
    assert_eq!(api.code, Some(4000));
    assert_eq!(api.fields[0].field, "products");
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn payment_url_opens_the_hosted_page() {
    let client = Client::sandbox();
    let session = client
        .checkout()
        .create(&new_session(&unique("pay-url")))
        .await
        .unwrap();

    let page = reqwest::get(client.checkout().payment_url(&session.session_id))
        .await
        .unwrap();

    assert!(page.status().is_success());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_session() {
    let client = Client::sandbox();
    let created = client
        .checkout()
        .create(&new_session(&unique("retrieve")))
        .await
        .unwrap();

    let fetched = client
        .checkout()
        .retrieve(&created.session_id)
        .await
        .unwrap();

    assert_eq!(fetched.session_id, created.session_id);
    assert_eq!(fetched.invoice, created.invoice);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_missing_session_is_not_found() {
    let error = Client::sandbox()
        .checkout()
        .retrieve("checkout_does_not_exist")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_session_by_reference() {
    let client = Client::sandbox();
    let reference = unique("by-reference");
    let created = client
        .checkout()
        .create(&new_session(&reference))
        .await
        .unwrap();

    let fetched = client
        .checkout()
        .retrieve_by_reference(&reference)
        .await
        .unwrap();

    assert_eq!(fetched.session_id, created.session_id);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_session_by_invoice() {
    let client = Client::sandbox();
    let created = client
        .checkout()
        .create(&new_session(&unique("by-invoice")))
        .await
        .unwrap();

    let fetched = client
        .checkout()
        .retrieve_by_invoice(&created.invoice)
        .await
        .unwrap();

    assert_eq!(fetched.session_id, created.session_id);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_sessions() {
    let client = Client::sandbox();

    // The sandbox is shared, so this also proves that sessions created by
    // other integrations parse correctly.
    let big_page = client.checkout().list(50, 1).await.unwrap();
    let first_two = client.checkout().list(2, 1).await.unwrap();
    let second_single = client.checkout().list(1, 2).await.unwrap();

    assert_eq!(big_page.len(), 50);
    // Only sizes are compared: other integrations create sessions in the
    // shared sandbox all the time, so ids shift between calls.
    assert_eq!(first_two.len(), 2);
    assert_eq!(second_single.len(), 1);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn cancel_session() {
    let client = Client::sandbox();
    let created = client
        .checkout()
        .create(&new_session(&unique("cancel")))
        .await
        .unwrap();

    client.checkout().cancel(&created.session_id).await.unwrap();

    let fetched = client
        .checkout()
        .retrieve(&created.session_id)
        .await
        .unwrap();
    assert_eq!(fetched.payment_status, PaymentStatus::Cancelled);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn create_customer() {
    let client = Client::sandbox();
    let reference = unique("customer");

    let customer = client.customers().create(&reference).await.unwrap();

    assert!(customer.id.starts_with("cus_"));
    assert_eq!(customer.customer_client_id, reference);
    // Leave the shared sandbox as we found it. Deleting is covered by its
    // own test, so a failure here is not this test's concern.
    let _ = cleanup_customer(&customer.id).await;
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_customer() {
    let client = Client::sandbox();
    let created = client
        .customers()
        .create(&unique("retrieve-customer"))
        .await
        .unwrap();

    let fetched = client.customers().retrieve(&created.id).await.unwrap();

    assert_eq!(fetched, created);
    let _ = cleanup_customer(&created.id).await;
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_missing_customer_is_not_found() {
    let error = Client::sandbox()
        .customers()
        .retrieve("cus_does_not_exist")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_customers() {
    let client = Client::sandbox();

    let first_page = client.customers().list(3, 1).await.unwrap();
    let second_page = client.customers().list(3, 2).await.unwrap();

    assert_eq!(first_page.len(), 3);
    assert_eq!(second_page.len(), 3);
    assert_ne!(first_page, second_page);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_customers_page_zero_is_the_first_page() {
    // Sent as it is, `skip=0` makes the sandbox answer HTTP 500.
    let result = Client::sandbox().customers().list(1, 0).await;

    assert_eq!(result.unwrap().len(), 1);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn delete_customer() {
    let client = Client::sandbox();
    let created = client
        .customers()
        .create(&unique("delete-customer"))
        .await
        .unwrap();

    client.customers().delete(&created.id).await.unwrap();

    let after = client.customers().retrieve(&created.id).await;
    assert!(after.unwrap_err().is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn delete_missing_customer_is_not_found() {
    let error = Client::sandbox()
        .customers()
        .delete("cus_does_not_exist")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

/// A paid session that somebody left in the shared sandbox. Paying needs a
/// browser and a test card, so the tests borrow one instead of making it.
async fn any_paid_invoice(client: &Client) -> String {
    client
        .checkout()
        .list(100, 1)
        .await
        .unwrap()
        .into_iter()
        .find(|session| session.is_paid())
        .expect("a paid session in the sandbox")
        .invoice
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_payments_for_invoice() {
    let client = Client::sandbox();
    let invoice = any_paid_invoice(&client).await;

    let payments = client
        .payments()
        .list_for_invoice(&invoice, 10, 1)
        .await
        .unwrap();

    assert!(!payments.is_empty());
    assert_eq!(
        payments[0].checkout_invoice.as_deref(),
        Some(invoice.as_str())
    );
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_payments_for_unknown_invoice_is_empty() {
    let payments = Client::sandbox()
        .payments()
        .list_for_invoice("000", 10, 1)
        .await
        .unwrap();

    assert!(payments.is_empty());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_payment() {
    let client = Client::sandbox();
    let invoice = any_paid_invoice(&client).await;
    let listed = client
        .payments()
        .list_for_invoice(&invoice, 1, 1)
        .await
        .unwrap()
        .remove(0);

    let fetched = client
        .payments()
        .retrieve(&listed.payment_id)
        .await
        .unwrap();

    assert_eq!(fetched.payment_id, listed.payment_id);
    assert_eq!(fetched.amount, listed.amount);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_missing_payment_is_not_found() {
    let error = Client::sandbox()
        .payments()
        .retrieve("999")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_missing_refund_is_not_found() {
    let error = Client::sandbox()
        .refunds()
        .retrieve("999")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_and_retrieve_refunds() {
    let client = Client::sandbox();

    let refunds = client.refunds().list(5, 1).await.unwrap();
    let fetched = client
        .refunds()
        .retrieve(&refunds[0].refund_id)
        .await
        .unwrap();

    assert_eq!(refunds.len(), 5);
    assert_eq!(fetched, refunds[0]);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn refund_of_a_missing_payment_is_not_found() {
    let error = Client::sandbox()
        .refunds()
        .create(&CreateRefund::new("999", "rs-thawani test"))
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn refund_of_a_refunded_payment_is_rejected() {
    // Borrows a payment that is already refunded, so nothing changes for
    // whoever owns it.
    let client = Client::sandbox();
    let refunded = client.refunds().list(1, 1).await.unwrap().remove(0);
    let payment_id = refunded
        .payment_id
        .expect("a payment id on a listed refund");

    let error = client
        .refunds()
        .create(&CreateRefund::new(payment_id, "rs-thawani test"))
        .await
        .unwrap_err();

    assert_eq!(error.as_api().unwrap().code, Some(4301));
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_payment_methods_of_a_customer_without_cards_is_empty() {
    let client = Client::sandbox();
    let customer = client
        .customers()
        .create(&unique("no-cards"))
        .await
        .unwrap();

    let cards = client.payment_methods().list(&customer.id).await.unwrap();

    assert!(cards.is_empty());
    let _ = cleanup_customer(&customer.id).await;
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_payment_methods_of_a_missing_customer_is_not_found() {
    let error = Client::sandbox()
        .payment_methods()
        .list("cus_does_not_exist")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn delete_missing_payment_method_is_not_found() {
    let error = Client::sandbox()
        .payment_methods()
        .delete("card_does_not_exist")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn create_payment_intent() {
    let reference = unique("intent");

    let intent = Client::sandbox()
        .payment_intents()
        .create(&new_payment_intent(&reference))
        .await
        .unwrap();

    assert!(intent.id.starts_with("pi_"));
    assert_eq!(intent.client_reference_id, reference);
    assert_eq!(intent.amount, 1000);
    assert_eq!(intent.status, PaymentIntentStatus::RequiresPaymentMethod);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn create_payment_intent_below_the_minimum_is_rejected() {
    let request = CreatePaymentIntent::new(unique("intent-small"), 1)
        .return_url("https://example.com/return");

    let error = Client::sandbox()
        .payment_intents()
        .create(&request)
        .await
        .unwrap_err();

    assert_eq!(error.as_api().unwrap().fields[0].field, "amount");
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_payment_intent() {
    let client = Client::sandbox();
    let created = client
        .payment_intents()
        .create(&new_payment_intent(&unique("intent-retrieve")))
        .await
        .unwrap();

    let fetched = client
        .payment_intents()
        .retrieve(&created.id)
        .await
        .unwrap();

    assert_eq!(fetched.id, created.id);
    assert_eq!(fetched.amount, created.amount);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_missing_payment_intent_is_not_found() {
    let error = Client::sandbox()
        .payment_intents()
        .retrieve("pi_does_not_exist")
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn retrieve_payment_intent_by_reference() {
    let client = Client::sandbox();
    let reference = unique("intent-by-reference");
    let created = client
        .payment_intents()
        .create(&new_payment_intent(&reference))
        .await
        .unwrap();

    let fetched = client
        .payment_intents()
        .retrieve_by_reference(&reference)
        .await
        .unwrap();

    assert_eq!(fetched.id, created.id);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_payment_intents() {
    // Other integrations' intents are in here too, so this also proves
    // that intents we did not create parse correctly.
    let intents = Client::sandbox()
        .payment_intents()
        .list(50, 1)
        .await
        .unwrap();

    assert_eq!(intents.len(), 50);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn cancel_payment_intent() {
    let client = Client::sandbox();
    let created = client
        .payment_intents()
        .create(&new_payment_intent(&unique("intent-cancel")))
        .await
        .unwrap();

    let cancelled = client.payment_intents().cancel(&created.id).await.unwrap();

    assert_eq!(cancelled.id, created.id);
    assert_eq!(cancelled.status, PaymentIntentStatus::Cancelled);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn confirm_payment_intent_without_a_card_changes_nothing() {
    let client = Client::sandbox();
    let created = client
        .payment_intents()
        .create(&new_payment_intent(&unique("intent-confirm")))
        .await
        .unwrap();

    let confirmed = client.payment_intents().confirm(&created.id).await.unwrap();

    assert_eq!(confirmed.status, PaymentIntentStatus::RequiresPaymentMethod);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn confirm_payment_intent_with_a_missing_card_is_not_found() {
    let client = Client::sandbox();
    let created = client
        .payment_intents()
        .create(&new_payment_intent(&unique("intent-confirm-card")))
        .await
        .unwrap();

    let error = client
        .payment_intents()
        .confirm_with(
            &created.id,
            &ConfirmPaymentIntent::new().payment_method("card_does_not_exist"),
        )
        .await
        .unwrap_err();

    assert!(error.is_not_found());
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn list_payment_methods_returns_the_saved_card() {
    let cards = Client::sandbox()
        .payment_methods()
        .list(SAVED_CARD_CUSTOMER)
        .await
        .unwrap();

    let card = cards.iter().find(|card| card.id == SAVED_CARD).unwrap();
    assert_eq!(card.bin, Some(424242));
    assert_eq!(card.brand.as_deref(), Some("Visa"));
    assert_eq!(card.customer.as_ref().unwrap().id, SAVED_CARD_CUSTOMER);
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn confirm_payment_intent_on_a_saved_card_asks_for_approval() {
    let client = Client::sandbox();
    let created = client
        .payment_intents()
        .create(&new_payment_intent(&unique("intent-saved-card")).payment_method(SAVED_CARD))
        .await
        .unwrap();
    assert_eq!(created.status, PaymentIntentStatus::RequiresConfirmation);

    let confirmed = client.payment_intents().confirm(&created.id).await.unwrap();

    // The charge itself needs the cardholder to enter an OTP at this URL.
    assert_eq!(confirmed.status, PaymentIntentStatus::RequiresAction);
    let next = confirmed.next_action.expect("a next action");
    assert!(
        next.url
            .expect("a URL to send the customer to")
            .contains("/pay/authorize/")
    );

    // Nothing was charged, so tidy up.
    client.payment_intents().cancel(&created.id).await.unwrap();
}

#[tokio::test]
#[ignore = "talks to the UAT sandbox"]
async fn succeeded_payment_intent_has_a_payment() {
    let client = Client::sandbox();

    let intent = client
        .payment_intents()
        .retrieve(SUCCEEDED_INTENT)
        .await
        .unwrap();
    let payments = client
        .payments()
        .list_for_payment_intent(SUCCEEDED_INTENT, 5, 1)
        .await
        .unwrap();

    assert_eq!(intent.status, PaymentIntentStatus::Succeeded);
    assert_eq!(intent.payment_method.as_deref(), Some(SAVED_CARD));
    assert_eq!(payments.len(), 1);
    assert_eq!(payments[0].amount, intent.amount);
    assert_eq!(
        payments[0].payment_intent.as_deref(),
        Some(SUCCEEDED_INTENT)
    );
}
