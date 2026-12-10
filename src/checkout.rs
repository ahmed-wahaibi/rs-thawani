//! Checkout sessions: the hosted payment page flow.

use reqwest::Method;
use reqwest::header::CONTENT_LENGTH;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Client, Result, null_as_default};

/// One line of a checkout session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Product {
    /// Name shown to the customer. Thawani allows up to 40 characters.
    pub name: String,
    /// How many of this product, from 1 to 100.
    pub quantity: u32,
    /// Price of one unit in baisa. 1 OMR is 1000 baisa.
    pub unit_amount: u64,
}

/// Whether a checkout session has been paid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PaymentStatus {
    /// The customer has not paid yet.
    Unpaid,
    /// The payment went through. Safe to fulfil the order.
    Paid,
    /// The session was cancelled.
    Cancelled,
    /// A status this version of the crate does not know about.
    #[serde(other)]
    Unknown,
}

/// A checkout session, as returned by Thawani.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Session {
    /// Thawani's id for the session. Needed to build the payment page URL.
    pub session_id: String,
    /// The reference you supplied when creating the session.
    pub client_reference_id: String,
    /// The customer this session belongs to, if you attached one.
    pub customer_id: Option<String>,
    /// What the customer is buying.
    #[serde(default, deserialize_with = "null_as_default")]
    pub products: Vec<Product>,
    /// Sum of all products in baisa.
    pub total_amount: u64,
    /// Currency code. Thawani only charges in `OMR`.
    pub currency: String,
    /// Where the customer lands after paying.
    pub success_url: Option<String>,
    /// Where the customer lands after cancelling.
    pub cancel_url: Option<String>,
    /// Whether the session has been paid.
    pub payment_status: PaymentStatus,
    /// The session mode, normally `payment`.
    pub mode: String,
    /// Invoice number Thawani generated for the session.
    pub invoice: String,
    /// Whether the card is saved to the customer once the payment succeeds.
    #[serde(default)]
    pub save_card_on_success: bool,
    /// The key and value pairs you attached to the session.
    #[serde(default, deserialize_with = "null_as_default")]
    pub metadata: Map<String, Value>,
    /// When the session was created, as sent by Thawani (UTC, ISO 8601).
    pub created_at: String,
    /// When the session stops accepting payment (UTC, ISO 8601).
    pub expire_at: String,
}

impl Session {
    /// True once the customer has paid.
    pub fn is_paid(&self) -> bool {
        self.payment_status == PaymentStatus::Paid
    }
}

/// Everything needed to create a checkout session.
///
/// Thawani requires a success URL, a cancel URL and at least one product.
/// The products must add up to 100 baisa or more.
///
/// ```
/// use rs_thawani::CreateSession;
///
/// let request = CreateSession::new("order-1042")
///     .success_url("https://shop.example/thanks")
///     .cancel_url("https://shop.example/cart")
///     .product("Coffee beans", 2, 1_500)
///     .metadata("customer_name", "Ahmed");
/// ```
#[derive(Debug, Clone, Serialize)]
pub struct CreateSession {
    client_reference_id: String,
    mode: &'static str,
    products: Vec<Product>,
    success_url: String,
    cancel_url: String,
    metadata: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    customer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    save_card_on_success: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expire_in_minutes: Option<u32>,
}

impl CreateSession {
    /// Starts a session request. `client_reference_id` is your own id for
    /// the order, used to find the session again later.
    pub fn new(client_reference_id: impl Into<String>) -> Self {
        Self {
            client_reference_id: client_reference_id.into(),
            mode: "payment",
            products: Vec::new(),
            success_url: String::new(),
            cancel_url: String::new(),
            metadata: Map::new(),
            customer_id: None,
            save_card_on_success: None,
            expire_in_minutes: None,
        }
    }

    /// Where to send the customer after a successful payment. Required.
    pub fn success_url(mut self, url: impl Into<String>) -> Self {
        self.success_url = url.into();
        self
    }

    /// Where to send the customer if they cancel. Required.
    pub fn cancel_url(mut self, url: impl Into<String>) -> Self {
        self.cancel_url = url.into();
        self
    }

    /// Adds a product. `unit_amount` is the price of one unit in baisa.
    pub fn product(mut self, name: impl Into<String>, quantity: u32, unit_amount: u64) -> Self {
        self.products.push(Product {
            name: name.into(),
            quantity,
            unit_amount,
        });
        self
    }

    /// Attaches a key and value to the session. Thawani asks merchants to
    /// pass the customer's name, phone and email this way before going live.
    pub fn metadata(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Ties the session to a customer so they can pay with a saved card.
    pub fn customer(mut self, customer_id: impl Into<String>) -> Self {
        self.customer_id = Some(customer_id.into());
        self
    }

    /// Saves the card to the customer when the payment succeeds.
    pub fn save_card_on_success(mut self, save: bool) -> Self {
        self.save_card_on_success = Some(save);
        self
    }

    /// How long the session stays open, from 30 minutes to 7 days (10080).
    /// Thawani defaults to 24 hours.
    pub fn expire_in_minutes(mut self, minutes: u32) -> Self {
        self.expire_in_minutes = Some(minutes);
        self
    }
}

/// Access to checkout sessions. Get one with [`Client::checkout`].
#[derive(Debug, Clone, Copy)]
pub struct Checkout<'a> {
    client: &'a Client,
}

impl Client {
    /// Checkout sessions: create one, send the customer to pay, check the result.
    pub fn checkout(&self) -> Checkout<'_> {
        Checkout { client: self }
    }
}

impl Checkout<'_> {
    /// Creates a checkout session.
    pub async fn create(&self, session: &CreateSession) -> Result<Session> {
        let request = self
            .client
            .request(Method::POST, &["checkout", "session"])
            .json(session);
        self.client.execute(request).await
    }

    /// The hosted payment page for a session. Redirect the customer here
    /// after creating the session. The URL carries your publishable key,
    /// never the secret one.
    pub fn payment_url(&self, session_id: &str) -> String {
        self.client.payment_url(session_id)
    }

    /// Fetches a session by its Thawani id. Use this after the customer
    /// returns to your success URL to confirm the payment really went through.
    pub async fn retrieve(&self, session_id: &str) -> Result<Session> {
        let request = self
            .client
            .request(Method::GET, &["checkout", "session", session_id]);
        self.client.execute(request).await
    }

    /// Fetches a session by the `client_reference_id` you gave it.
    pub async fn retrieve_by_reference(&self, client_reference_id: &str) -> Result<Session> {
        let request = self
            .client
            .request(Method::GET, &["checkout", "reference", client_reference_id]);
        self.client.execute(request).await
    }

    /// Fetches a session by the invoice number Thawani generated for it.
    pub async fn retrieve_by_invoice(&self, invoice: &str) -> Result<Session> {
        let request = self
            .client
            .request(Method::GET, &["checkout", "invoice", invoice]);
        self.client.execute(request).await
    }

    /// Lists sessions, newest first. `limit` is the page size and `page`
    /// starts at 1.
    pub async fn list(&self, limit: u32, page: u32) -> Result<Vec<Session>> {
        // Thawani calls this parameter `skip`, but it behaves as a page
        // number that starts at 1, not as an offset.
        let request = self
            .client
            .request(Method::GET, &["checkout", "session"])
            .query(&[("limit", limit), ("skip", page.max(1))]);
        self.client.execute(request).await
    }

    /// Cancels a session that has not been paid, so its payment page stops
    /// working.
    pub async fn cancel(&self, session_id: &str) -> Result<()> {
        // Thawani answers HTTP 411 unless a POST states its length, and
        // reqwest leaves the header out when there is no body.
        let request = self
            .client
            .request(Method::POST, &["checkout", session_id, "cancel"])
            .header(CONTENT_LENGTH, 0);
        self.client.execute::<IgnoredAny>(request).await?;
        Ok(())
    }
}
