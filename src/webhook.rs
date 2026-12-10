//! Webhooks: the notifications Thawani posts to your server.
//!
//! Set the webhook URL and its secret in the Thawani merchant portal. Every
//! notification then carries two headers, `thawani-signature` and
//! `thawani-timestamp`. Check them before trusting the body.

use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use serde_json::{Map, Value};
use sha2::Sha256;

use crate::{Error, Payment, PaymentStatus, Product, Result, null_as_default};

/// A notification from Thawani.
///
/// ```
/// use rs_thawani::webhook::Event;
///
/// fn handle(event: Event) {
///     match event {
///         Event::CheckoutCompleted(session) => println!("{} is paid", session.invoice),
///         Event::PaymentFailed(payment) => println!("{} failed", payment.payment_id),
///         _ => {}
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "RawEvent")]
#[non_exhaustive]
pub enum Event {
    /// `checkout.created`: a session was created.
    CheckoutCreated(SessionEvent),
    /// `checkout.completed`: a session was paid.
    CheckoutCompleted(SessionEvent),
    /// `payment.pending`: a payment has started.
    PaymentPending(Payment),
    /// `payment.succeeded`: a payment went through.
    PaymentSucceeded(Payment),
    /// `payment.failed`: a payment was declined or abandoned.
    PaymentFailed(Payment),
    /// An event this version of the crate does not know about.
    Unknown {
        /// The `event_type` Thawani sent.
        event_type: String,
        /// The untouched `data` of the event.
        data: Value,
    },
}

#[derive(Deserialize)]
struct RawEvent {
    event_type: String,
    #[serde(default)]
    data: Value,
}

impl TryFrom<RawEvent> for Event {
    type Error = serde_json::Error;

    fn try_from(raw: RawEvent) -> Result<Self, Self::Error> {
        let RawEvent { event_type, data } = raw;
        Ok(match event_type.as_str() {
            "checkout.created" => Event::CheckoutCreated(serde_json::from_value(data)?),
            "checkout.completed" => Event::CheckoutCompleted(serde_json::from_value(data)?),
            "payment.pending" => Event::PaymentPending(serde_json::from_value(data)?),
            "payment.succeeded" => Event::PaymentSucceeded(serde_json::from_value(data)?),
            "payment.failed" => Event::PaymentFailed(serde_json::from_value(data)?),
            _ => Event::Unknown { event_type, data },
        })
    }
}

/// The checkout session inside a `checkout.*` event. It is close to
/// [`Session`](crate::Session) but not the same shape.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct SessionEvent {
    /// Thawani's id for the session.
    pub session_id: String,
    /// The reference you supplied when creating the session.
    pub client_reference_id: String,
    /// Invoice number Thawani generated for the session.
    pub invoice: String,
    /// What the customer is buying.
    #[serde(default, deserialize_with = "null_as_default")]
    pub products: Vec<Product>,
    /// Sum of all products in baisa.
    pub total_amount: u64,
    /// Currency code, normally `OMR`.
    pub currency: Option<String>,
    /// Whether the session has been paid.
    pub payment_status: PaymentStatus,
    /// Whether the card is saved once the payment succeeds.
    #[serde(default)]
    pub save_card_on_success: bool,
    /// The key and value pairs you attached to the session.
    #[serde(default, deserialize_with = "null_as_default")]
    pub metadata: Map<String, Value>,
    /// The customer, untouched. Thawani's docs only show `null` here.
    #[serde(default)]
    pub customer: Value,
    /// The card, untouched. Thawani's docs only show `null` here.
    #[serde(default)]
    pub card: Value,
    /// When the session was created (UTC, ISO 8601).
    pub created_at: Option<String>,
    /// When the session stops accepting payment (UTC, ISO 8601).
    pub expire_at: Option<String>,
}

/// Checks a webhook's signature and reads its event in one step. This is the
/// function to call from your webhook handler.
///
/// Returns [`Error::InvalidSignature`] when the signature does not match, in
/// which case the body must be ignored. The arguments are the same as for
/// [`verify_signature`].
pub fn parse(secret: &str, body: &[u8], timestamp: &str, signature: &str) -> Result<Event> {
    if !verify_signature(secret, body, timestamp, signature) {
        return Err(Error::InvalidSignature);
    }
    Ok(serde_json::from_slice(body)?)
}

/// Checks that a webhook really came from Thawani.
///
/// * `secret` is the webhook secret from the merchant portal.
/// * `body` is the raw request body, byte for byte as it arrived. Do not
///   parse and re-serialise it first.
/// * `timestamp` is the `thawani-timestamp` header.
/// * `signature` is the `thawani-signature` header.
///
/// The signature is the hex encoded HMAC-SHA256 of the body, a dash and the
/// timestamp. The comparison runs in constant time.
///
/// Thawani does not define how old a webhook may be. To guard against
/// replays, also reject timestamps that are too far in the past.
///
/// ```
/// use rs_thawani::webhook;
///
/// let genuine = webhook::verify_signature(
///     "webhook secret",
///     br#"{"event_type":"checkout.completed"}"#,
///     "1733807121",
///     "aa454c8f8170145b78f2747763f38aec44c91d1bb455558fdf78d76bde920747",
/// );
/// assert!(!genuine);
/// ```
pub fn verify_signature(secret: &str, body: &[u8], timestamp: &str, signature: &str) -> bool {
    let Some(signature) = decode_hex(signature) else {
        return false;
    };
    // HMAC takes a key of any length, so this cannot fail.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(body);
    mac.update(b"-");
    mac.update(timestamp.as_bytes());
    mac.verify_slice(&signature).is_ok()
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}
