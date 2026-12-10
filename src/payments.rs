//! Payments: the charges made against a session or a payment intent.

use serde::{Deserialize, Deserializer};

use crate::{Refund, null_as_default};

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
