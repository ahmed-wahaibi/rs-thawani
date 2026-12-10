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

mod events {
    use rs_thawani::webhook::{self, Event};
    use rs_thawani::{Error, PaymentStatus, TransactionStatus};

    use super::{FIXTURE_SIGNATURE, SECRET, TIMESTAMP, fixture};

    fn event(name: &str) -> Event {
        serde_json::from_slice(&fixture(name)).unwrap()
    }

    #[test]
    fn parse_should_return_the_event_when_the_signature_is_genuine() {
        let event = webhook::parse(
            SECRET,
            &fixture("checkout_completed"),
            TIMESTAMP,
            FIXTURE_SIGNATURE,
        )
        .unwrap();

        assert!(matches!(event, Event::CheckoutCompleted(_)));
    }

    #[test]
    fn parse_should_refuse_a_body_with_a_bad_signature() {
        let result = webhook::parse(
            SECRET,
            &fixture("checkout_created"),
            TIMESTAMP,
            FIXTURE_SIGNATURE,
        );

        assert!(matches!(result, Err(Error::InvalidSignature)));
    }

    #[test]
    fn checkout_created_should_carry_the_unpaid_session() {
        let Event::CheckoutCreated(session) = event("checkout_created") else {
            panic!("expected checkout.created");
        };

        assert_eq!(session.session_id, "checkout_randomsessionidgoeshere");
        assert_eq!(session.payment_status, PaymentStatus::Unpaid);
        assert_eq!(session.total_amount, 100);
        assert_eq!(session.metadata["order id"], "0");
    }

    #[test]
    fn checkout_completed_should_carry_the_paid_session() {
        let Event::CheckoutCompleted(session) = event("checkout_completed") else {
            panic!("expected checkout.completed");
        };

        assert_eq!(session.payment_status, PaymentStatus::Paid);
        assert_eq!(session.invoice, "123456");
    }

    #[test]
    fn payment_pending_should_carry_a_payment_in_process() {
        let Event::PaymentPending(payment) = event("payment_pending") else {
            panic!("expected payment.pending");
        };

        assert_eq!(payment.status, TransactionStatus::InProcess);
        assert!(payment.refunds.is_empty());
    }

    #[test]
    fn payment_succeeded_should_carry_a_successful_payment() {
        let Event::PaymentSucceeded(payment) = event("payment_succeeded") else {
            panic!("expected payment.succeeded");
        };

        assert_eq!(payment.status, TransactionStatus::Successful);
        assert_eq!(payment.payment_id, "123456");
        assert_eq!(payment.checkout_invoice.as_deref(), Some("123456"));
    }

    #[test]
    fn payment_failed_should_carry_a_failed_payment() {
        let Event::PaymentFailed(payment) = event("payment_failed") else {
            panic!("expected payment.failed");
        };

        assert_eq!(payment.status, TransactionStatus::Failed);
    }

    #[test]
    fn unknown_event_type_should_still_parse() {
        let body = br#"{"data":{"anything":1},"event_type":"refund.created"}"#;

        let Event::Unknown { event_type, data } = serde_json::from_slice(body).unwrap() else {
            panic!("expected an unknown event");
        };

        assert_eq!(event_type, "refund.created");
        assert_eq!(data["anything"], 1);
    }

    #[test]
    fn transaction_status_should_ignore_case() {
        // The API sends "successful", webhooks send "Successful".
        for text in ["successful", "Successful", "SUCCESSFUL"] {
            let status: TransactionStatus =
                serde_json::from_value(serde_json::json!(text)).unwrap();
            assert_eq!(status, TransactionStatus::Successful);
        }
    }
}
