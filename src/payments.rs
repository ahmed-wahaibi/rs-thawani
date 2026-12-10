//! Payments: the charges made against a session or a payment intent.

use reqwest::Method;
use serde::{Deserialize, Deserializer};

use crate::{Client, Refund, Result, null_as_default};

/// How a payment or a refund ended up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransactionStatus {
    /// Still being processed.
    InProcess,
    /// The money moved.
    Successful,
    /// The attempt failed.
    Failed,
    /// A status this version of the crate does not know about.
    Unknown,
}

impl<'de> Deserialize<'de> for TransactionStatus {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // The API sends "successful" while webhooks send "Successful", so
        // case is ignored.
        let text = String::deserialize(deserializer)?;
        Ok(match text.to_ascii_lowercase().as_str() {
            "successful" => Self::Successful,
            "failed" => Self::Failed,
            // "InProccess" is Thawani's own spelling.
            "inproccess" | "inprocess" => Self::InProcess,
            _ => Self::Unknown,
        })
    }
}

/// A charge against a card.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Payment {
    /// Thawani's id for the payment. Needed to refund it.
    pub payment_id: String,
    /// Your business activity name, as registered with Thawani.
    pub activity: Option<String>,
    /// The card number with the middle digits hidden.
    pub masked_card: Option<String>,
    /// `Debit` or `Credit`.
    pub card_type: Option<String>,
    /// Whether the payment went through.
    pub status: TransactionStatus,
    /// Extra detail about the outcome, when Thawani gives one.
    pub reason: Option<String>,
    /// Amount charged, in baisa.
    pub amount: u64,
    /// Thawani's fee for the payment, in baisa.
    #[serde(default)]
    pub fee: u64,
    /// True once the payment has been refunded.
    #[serde(default)]
    pub refunded: bool,
    /// Refunds made against this payment.
    #[serde(default, deserialize_with = "null_as_default")]
    pub refunds: Vec<Refund>,
    /// Invoice of the checkout session that led to this payment, if any.
    pub checkout_invoice: Option<String>,
    /// Id of the payment intent that led to this payment, if any.
    pub payment_intent: Option<String>,
    /// When the payment was made, as sent by Thawani (UTC, ISO 8601).
    pub created_at: String,
}

/// Access to payments. Get one with [`Client::payments`].
#[derive(Debug, Clone, Copy)]
pub struct Payments<'a> {
    client: &'a Client,
}

impl Client {
    /// Payments: look up the charges behind a session or a payment intent.
    pub fn payments(&self) -> Payments<'_> {
        Payments { client: self }
    }
}

impl Payments<'_> {
    /// Lists the payments made against a checkout session, found by the
    /// session's invoice number. `limit` is the page size and `page` starts
    /// at 1.
    pub async fn list_for_invoice(
        &self,
        checkout_invoice: &str,
        limit: u32,
        page: u32,
    ) -> Result<Vec<Payment>> {
        self.list("checkout_invoice", checkout_invoice, limit, page)
            .await
    }

    /// Lists the payments made against a payment intent. `limit` is the page
    /// size and `page` starts at 1.
    pub async fn list_for_payment_intent(
        &self,
        payment_intent_id: &str,
        limit: u32,
        page: u32,
    ) -> Result<Vec<Payment>> {
        self.list("payment_intent", payment_intent_id, limit, page)
            .await
    }

    /// Thawani refuses to list payments without one of the two filters.
    async fn list(&self, filter: &str, value: &str, limit: u32, page: u32) -> Result<Vec<Payment>> {
        let request = self
            .client
            .request(Method::GET, &["payments"])
            // `skip` is a page number that starts at 1, as everywhere else.
            .query(&[("limit", limit), ("skip", page.max(1))])
            .query(&[(filter, value)]);
        self.client.execute(request).await
    }

    /// Fetches a payment by its id.
    pub async fn retrieve(&self, payment_id: &str) -> Result<Payment> {
        let request = self.client.request(Method::GET, &["payments", payment_id]);
        self.client.execute(request).await
    }
}
