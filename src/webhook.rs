//! Webhooks: the notifications Thawani posts to your server.
//!
//! Set the webhook URL and its secret in the Thawani merchant portal. Every
//! notification then carries two headers, `thawani-signature` and
//! `thawani-timestamp`. Check them before trusting the body.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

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
