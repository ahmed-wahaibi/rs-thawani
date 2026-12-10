//! Refunds: giving a payment back to the customer.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Client, Result, TransactionStatus, null_as_default};

/// A refund of a payment.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Refund {
    /// Thawani's id for the refund.
    pub refund_id: String,
    /// The payment that was refunded. Missing when the refund is listed
    /// inside its own [`Payment`](crate::Payment).
    pub payment_id: Option<String>,
    /// Amount refunded, in baisa.
    pub amount: u64,
    /// Whether the refund went through.
    pub status: TransactionStatus,
    /// The reason you gave for the refund.
    pub reason: Option<String>,
    /// The key and value pairs you attached to the refund.
    #[serde(default, deserialize_with = "null_as_default")]
    pub metadata: Map<String, Value>,
    /// When the refund was made, as sent by Thawani (UTC, ISO 8601).
    pub created_at: String,
}

/// A request to refund a payment.
///
/// Without an amount the whole payment is refunded.
///
/// ```
/// use rs_thawani::CreateRefund;
///
/// let request = CreateRefund::new("2026121085804", "Customer returned the order")
///     .metadata("order_id", "1042");
/// ```
#[derive(Debug, Clone, Serialize)]
pub struct CreateRefund {
    payment_id: String,
    reason: String,
    metadata: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount: Option<u64>,
}

impl CreateRefund {
    /// Starts a refund of `payment_id`. Thawani requires a reason.
    pub fn new(payment_id: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            payment_id: payment_id.into(),
            reason: reason.into(),
            metadata: Map::new(),
            amount: None,
        }
    }

    /// Refunds only part of the payment, in baisa. Thawani requires the
    /// amount when the refund is asked for a day or more after the payment.
    ///
    /// On the day of the payment Thawani ignores this and gives back the
    /// whole payment. Always read [`Refund::amount`] to see what was
    /// actually refunded.
    pub fn amount(mut self, amount: u64) -> Self {
        self.amount = Some(amount);
        self
    }

    /// Attaches a key and value to the refund.
    pub fn metadata(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

/// Access to refunds. Get one with [`Client::refunds`].
#[derive(Debug, Clone, Copy)]
pub struct Refunds<'a> {
    client: &'a Client,
}

impl Client {
    /// Refunds: give a payment back and look up past refunds.
    pub fn refunds(&self) -> Refunds<'_> {
        Refunds { client: self }
    }
}

impl Refunds<'_> {
    /// Fetches a refund by its id.
    pub async fn retrieve(&self, refund_id: &str) -> Result<Refund> {
        let request = self.client.request(Method::GET, &["refunds", refund_id]);
        self.client.execute(request).await
    }

    /// Lists refunds, newest first. `limit` is the page size and `page`
    /// starts at 1.
    pub async fn list(&self, limit: u32, page: u32) -> Result<Vec<Refund>> {
        // `skip` is a page number that starts at 1, as everywhere else.
        let request = self
            .client
            .request(Method::GET, &["refunds"])
            .query(&[("limit", limit), ("skip", page.max(1))]);
        self.client.execute(request).await
    }

    /// Refunds a payment. Thawani answers with code `4301` when the payment
    /// was already refunded and `4300` when a refund is not allowed.
    ///
    /// A refund made on the day of the payment is a void: the whole payment
    /// goes back, whatever amount was asked for.
    pub async fn create(&self, refund: &CreateRefund) -> Result<Refund> {
        let request = self.client.request(Method::POST, &["refunds"]).json(refund);
        self.client.execute(request).await
    }
}
