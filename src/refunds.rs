//! Refunds: giving a payment back to the customer.

use reqwest::Method;
use serde::Deserialize;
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
}
