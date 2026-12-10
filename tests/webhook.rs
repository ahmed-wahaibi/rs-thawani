use rs_thawani::webhook;

// The expected signature was produced independently with openssl:
//   printf '%s-%s' "$BODY" 1733807121 | openssl dgst -sha256 -hmac whsec_test_key
const SECRET: &str = "whsec_test_key";
const BODY: &str = r#"{"data":{"session_id":"checkout_abc","payment_status":"paid"},"event_type":"checkout.completed"}"#;
const TIMESTAMP: &str = "1733807121";
const SIGNATURE: &str = "b599a294787d52c62981a5d5e7d84ebbc4b9b5c5416a2ed8be9181f6705f3db5";

// Signature of tests/fixtures/webhook_checkout_completed.json, made the same way.
const FIXTURE_SIGNATURE: &str = "2db8028f002e69063f833b9bf4b576553a5481cd4f481e15c96cd3bd37a1542d";

/// The raw bytes of a webhook body from Thawani's docs.
fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/webhook_{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
}

#[test]
fn verify_signature_should_accept_a_genuine_webhook() {
    assert!(webhook::verify_signature(
        SECRET,
        BODY.as_bytes(),
        TIMESTAMP,
        SIGNATURE
    ));
}

#[test]
fn verify_signature_should_accept_uppercase_hex() {
    let signature = SIGNATURE.to_uppercase();

    assert!(webhook::verify_signature(
        SECRET,
        BODY.as_bytes(),
        TIMESTAMP,
        &signature
    ));
}

#[test]
fn verify_signature_should_reject_a_changed_body() {
    let body = BODY.replace("paid", "unpaid");

    assert!(!webhook::verify_signature(
        SECRET,
        body.as_bytes(),
        TIMESTAMP,
        SIGNATURE
    ));
}

#[test]
fn verify_signature_should_reject_a_changed_timestamp() {
    assert!(!webhook::verify_signature(
        SECRET,
        BODY.as_bytes(),
        "1733807122",
        SIGNATURE
    ));
}

#[test]
fn verify_signature_should_reject_the_wrong_secret() {
    assert!(!webhook::verify_signature(
        "another key",
        BODY.as_bytes(),
        TIMESTAMP,
        SIGNATURE
    ));
}

#[test]
fn verify_signature_should_reject_a_signature_that_is_not_hex() {
    for signature in ["", "not hex at all", "abc", "é9"] {
        assert!(!webhook::verify_signature(
            SECRET,
            BODY.as_bytes(),
            TIMESTAMP,
            signature
        ));
    }
}

#[test]
fn verify_signature_should_reject_hex_with_a_sign_prefix() {
    // The genuine signature has the byte "02". "+2" parses to the same
    // number, but it is not hex and must not be accepted.
    let signature = FIXTURE_SIGNATURE.replacen("02", "+2", 1);
    assert_ne!(signature, FIXTURE_SIGNATURE);

    assert!(!webhook::verify_signature(
        SECRET,
        &fixture("checkout_completed"),
        TIMESTAMP,
        &signature
    ));
}

#[test]
fn verify_signature_should_accept_the_fixture_signature() {
    assert!(webhook::verify_signature(
        SECRET,
        &fixture("checkout_completed"),
        TIMESTAMP,
        FIXTURE_SIGNATURE
    ));
}
