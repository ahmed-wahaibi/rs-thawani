//! Payment intents: charging a saved card without the checkout page.

use reqwest::Method;
use reqwest::header::CONTENT_LENGTH;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Client, Result, null_as_default};

/// Where a payment intent is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PaymentIntentStatus {
    /// No card has been attached yet.
    RequiresPaymentMethod,
    /// A card is attached and the intent is waiting to be confirmed.
    RequiresConfirmation,
    /// The customer has to approve the charge, for example with an OTP.
    /// Send them to [`NextAction::url`].
    RequiresAction,
    /// The card was charged.
    Succeeded,
    /// The intent was cancelled.
    Cancelled,
    /// A status this version of the crate does not know about.
    #[serde(other)]
    Unknown,
}

/// What the customer has to do before the charge can finish.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct NextAction {
    /// The Thawani page to send the customer to.
    pub url: Option<String>,
    /// Where the customer comes back to afterwards.
    pub return_url: Option<String>,
}

/// A payment intent, as returned by Thawani.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct PaymentIntent {
    /// Thawani's id for the intent, starting with `pi_`.
    pub id: String,
    /// The reference you supplied when creating the intent.
    pub client_reference_id: String,
    /// Amount to charge, in baisa.
    pub amount: u64,
    /// Currency code, normally `OMR`.
    pub currency: Option<String>,
    /// Id of the card that will be or was charged.
    pub payment_method: Option<String>,
    /// Set when the customer has to approve the charge.
    pub next_action: Option<NextAction>,
    /// Where the intent is in its life.
    pub status: PaymentIntentStatus,
    /// The key and value pairs you attached to the intent.
    #[serde(default, deserialize_with = "null_as_default")]
    pub metadata: Map<String, Value>,
    /// When the intent was created, as sent by Thawani (UTC, ISO 8601).
    pub created_at: String,
    /// When the intent stops being usable (UTC, ISO 8601).
    pub expire_at: Option<String>,
}

/// Everything needed to create a payment intent.
///
/// Thawani requires a return URL. The amount must be 100 baisa or more.
///
/// ```
/// use rs_thawani::CreatePaymentIntent;
///
/// let request = CreatePaymentIntent::new("order-1042", 2_500)
///     .return_url("https://shop.example/orders/1042")
///     .payment_method("card_zK5a7sd98wdwe78TbiSUyLUjann6xFx");
/// ```
#[derive(Debug, Clone, Serialize)]
pub struct CreatePaymentIntent {
    amount: u64,
    client_reference_id: String,
    return_url: String,
    metadata: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_method_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expire_in_minutes: Option<u32>,
}

impl CreatePaymentIntent {
    /// Starts a payment intent request. `client_reference_id` is your own id
    /// for the order and `amount` is in baisa.
    pub fn new(client_reference_id: impl Into<String>, amount: u64) -> Self {
        Self {
            amount,
            client_reference_id: client_reference_id.into(),
            return_url: String::new(),
            metadata: Map::new(),
            payment_method_id: None,
            expire_in_minutes: None,
        }
    }

    /// Where the customer returns to if the charge needs their approval.
    /// Required.
    pub fn return_url(mut self, url: impl Into<String>) -> Self {
        self.return_url = url.into();
        self
    }

    /// The saved card to charge. It can also be given when confirming.
    pub fn payment_method(mut self, card_id: impl Into<String>) -> Self {
        self.payment_method_id = Some(card_id.into());
        self
    }

    /// Attaches a key and value to the intent.
    pub fn metadata(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// How long the intent stays usable, from 30 minutes to 24 hours (1440).
    pub fn expire_in_minutes(mut self, minutes: u32) -> Self {
        self.expire_in_minutes = Some(minutes);
        self
    }
}

/// Optional changes to make while confirming a payment intent.
///
/// ```
/// use rs_thawani::ConfirmPaymentIntent;
///
/// let confirmation = ConfirmPaymentIntent::new().payment_method("card_abc");
/// ```
#[derive(Debug, Clone, Default, Serialize)]
pub struct ConfirmPaymentIntent {
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_method_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount: Option<u64>,
}

impl ConfirmPaymentIntent {
    /// A confirmation that changes nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// The saved card to charge. Needed if none was given at creation.
    pub fn payment_method(mut self, card_id: impl Into<String>) -> Self {
        self.payment_method_id = Some(card_id.into());
        self
    }

    /// Replaces the amount given at creation, in baisa.
    pub fn amount(mut self, amount: u64) -> Self {
        self.amount = Some(amount);
        self
    }
}

/// Access to payment intents. Get one with [`Client::payment_intents`].
#[derive(Debug, Clone, Copy)]
pub struct PaymentIntents<'a> {
    client: &'a Client,
}

impl Client {
    /// Payment intents: charge a card the customer saved earlier.
    pub fn payment_intents(&self) -> PaymentIntents<'_> {
        PaymentIntents { client: self }
    }
}

impl PaymentIntents<'_> {
    /// Creates a payment intent. Confirm it afterwards to make the charge.
    pub async fn create(&self, intent: &CreatePaymentIntent) -> Result<PaymentIntent> {
        let request = self
            .client
            .request(Method::POST, &["payment_intents"])
            .json(intent);
        self.client.execute(request).await
    }

    /// Fetches a payment intent by its Thawani id.
    pub async fn retrieve(&self, payment_intent_id: &str) -> Result<PaymentIntent> {
        let request = self
            .client
            .request(Method::GET, &["payment_intents", payment_intent_id]);
        self.client.execute(request).await
    }

    /// Fetches a payment intent by the `client_reference_id` you gave it.
    pub async fn retrieve_by_reference(&self, client_reference_id: &str) -> Result<PaymentIntent> {
        let request = self.client.request(
            Method::GET,
            &["payment_intents", client_reference_id, "reference"],
        );
        self.client.execute(request).await
    }

    /// Lists payment intents, newest first. `limit` is the page size and
    /// `page` starts at 1.
    pub async fn list(&self, limit: u32, page: u32) -> Result<Vec<PaymentIntent>> {
        // `skip` is a page number that starts at 1, as everywhere else.
        let request = self
            .client
            .request(Method::GET, &["payment_intents"])
            .query(&[("limit", limit), ("skip", page.max(1))]);
        self.client.execute(request).await
    }

    /// Cancels a payment intent and returns it in its cancelled state.
    pub async fn cancel(&self, payment_intent_id: &str) -> Result<PaymentIntent> {
        // Thawani answers HTTP 411 unless a POST states its length, and
        // reqwest leaves the header out when there is no body.
        let request = self
            .client
            .request(
                Method::POST,
                &["payment_intents", payment_intent_id, "cancel"],
            )
            .header(CONTENT_LENGTH, 0);
        self.client.execute(request).await
    }

    /// Confirms a payment intent that already has a card, which starts the
    /// charge. Check the returned status: `RequiresAction` means the
    /// customer has to approve it at `next_action.url`.
    pub async fn confirm(&self, payment_intent_id: &str) -> Result<PaymentIntent> {
        self.confirm_with(payment_intent_id, &ConfirmPaymentIntent::new())
            .await
    }

    /// Confirms a payment intent, setting the card or changing the amount
    /// at the same time.
    pub async fn confirm_with(
        &self,
        payment_intent_id: &str,
        confirmation: &ConfirmPaymentIntent,
    ) -> Result<PaymentIntent> {
        let request = self
            .client
            .request(
                Method::POST,
                &["payment_intents", payment_intent_id, "confirm"],
            )
            .json(confirmation);
        self.client.execute(request).await
    }
}
