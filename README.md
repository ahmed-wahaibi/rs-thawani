# Rust Thawani Client

[![CI](https://github.com/ahmed-wahaibi/rs-thawani/actions/workflows/ci.yml/badge.svg)](https://github.com/ahmed-wahaibi/rs-thawani/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Take card payments in Oman from Rust. This is an async client for
[Thawani Pay](https://thawani.om), covering checkout sessions, customers,
payments, refunds, saved cards, payment intents and webhooks.

It is unofficial and not affiliated with Thawani.

```rust,no_run
use rs_thawani::{Client, CreateSession};

#[tokio::main]
async fn main() -> rs_thawani::Result<()> {
    // Thawani's public test keys. No account needed to try this.
    let client = Client::sandbox();

    let session = client
        .checkout()
        .create(
            &CreateSession::new("order-1042")
                .success_url("https://shop.example/thanks")
                .cancel_url("https://shop.example/cart")
                .product("Coffee beans", 2, 1_500),
        )
        .await?;

    // Send your customer here to pay.
    println!("{}", client.checkout().payment_url(&session.session_id));
    Ok(())
}
```

## Contents

- [Install](#install)
- [Try it in one minute](#try-it-in-one-minute)
- [Taking a payment](#taking-a-payment)
- [Going live](#going-live)
- [What you can do](#what-you-can-do)
- [Money is in baisa](#money-is-in-baisa)
- [Handling errors](#handling-errors)
- [Webhooks](#webhooks)
- [Saved cards](#saved-cards)
- [Things the Thawani docs do not tell you](#things-the-thawani-docs-do-not-tell-you)
- [Testing](#testing)
- [Project status](#project-status)

## Install

The crate is not on crates.io yet, so add it from GitHub. You also need an
async runtime. The examples use Tokio.

```sh
cargo add rs-thawani --git https://github.com/ahmed-wahaibi/rs-thawani
cargo add tokio --features macros,rt-multi-thread
```

It needs Rust 1.85 or newer.

## Try it in one minute

Clone the repo and run the example. It creates a real session on Thawani's
test environment and prints a payment link you can open.

```sh
git clone https://github.com/ahmed-wahaibi/rs-thawani
cd rs-thawani
cargo run --example checkout
```

Pay with the test card `4242 4242 4242 4242`, any future expiry date, any CVV
and the OTP `1234`. No real money moves.

## Taking a payment

A payment takes three steps.

**1. Create a session** with what the customer is buying.

**2. Redirect the customer** to `client.checkout().payment_url(..)`. They pay
on Thawani's page and come back to your `success_url`.

**3. Check the session** before you hand anything over. Landing on your
success URL proves nothing on its own, so always ask Thawani.

```rust,ignore
let session = client.checkout().retrieve(session_id).await?;

if session.is_paid() {
    // Ship the order.
}
```

You can also find a session by your own reference or by its invoice number:

```rust,ignore
let session = client.checkout().retrieve_by_reference("order-1042").await?;
let session = client.checkout().retrieve_by_invoice("20261210244185").await?;
```

## Going live

Get your keys from the Thawani merchant portal and switch the environment.
Keep the secret key out of your source code.

```rust,no_run
use rs_thawani::{Client, Environment};

let client = Client::new(
    std::env::var("THAWANI_SECRET_KEY").expect("THAWANI_SECRET_KEY is set"),
    std::env::var("THAWANI_PUBLISHABLE_KEY").expect("THAWANI_PUBLISHABLE_KEY is set"),
    Environment::Production,
);
```

Create the client once and share it. Cloning is cheap and clones reuse the
same connections. The secret key never appears in `Debug` output.

Before going live Thawani asks merchants to send the customer's name, phone
and email as metadata:

```rust
use rs_thawani::CreateSession;

let request = CreateSession::new("order-1042")
    .metadata("customer_name", "Ahmed")
    .metadata("customer_phone", "+96890000000")
    .metadata("customer_email", "ahmed@example.com");
```

## What you can do

| You want to | Call |
| --- | --- |
| Create a checkout session | `client.checkout().create(&request)` |
| Get the payment page link | `client.checkout().payment_url(session_id)` |
| Look up a session | `client.checkout().retrieve(session_id)` |
| Look up a session by your reference | `client.checkout().retrieve_by_reference(reference)` |
| Look up a session by invoice | `client.checkout().retrieve_by_invoice(invoice)` |
| List sessions | `client.checkout().list(limit, page)` |
| Cancel an unpaid session | `client.checkout().cancel(session_id)` |
| Register a customer | `client.customers().create(your_id)` |
| Look up a customer | `client.customers().retrieve(customer_id)` |
| List customers | `client.customers().list(limit, page)` |
| Delete a customer | `client.customers().delete(customer_id)` |
| List payments of a session | `client.payments().list_for_invoice(invoice, limit, page)` |
| List payments of a payment intent | `client.payments().list_for_payment_intent(id, limit, page)` |
| Look up a payment | `client.payments().retrieve(payment_id)` |
| Refund a payment | `client.refunds().create(&request)` |
| Look up a refund | `client.refunds().retrieve(refund_id)` |
| List refunds | `client.refunds().list(limit, page)` |
| List a customer's saved cards | `client.payment_methods().list(customer_id)` |
| Delete a saved card | `client.payment_methods().delete(card_id)` |
| Create a payment intent | `client.payment_intents().create(&request)` |
| Confirm a payment intent | `client.payment_intents().confirm(id)` |
| Cancel a payment intent | `client.payment_intents().cancel(id)` |
| Look up a payment intent | `client.payment_intents().retrieve(id)` |
| Look up a payment intent by your reference | `client.payment_intents().retrieve_by_reference(reference)` |
| List payment intents | `client.payment_intents().list(limit, page)` |
| Check a webhook and read its event | `webhook::parse(secret, body, timestamp, signature)` |

Pages start at 1.

## Money is in baisa

Every amount is a whole number of baisa. One rial is 1000 baisa, so
`1_500` means 1.500 OMR. A session has to total at least 100 baisa.

## Handling errors

Every call returns `rs_thawani::Result`. When Thawani refuses a request you
get its own code and message, plus the fields that failed validation.

```rust,ignore
match client.checkout().retrieve("checkout_abc").await {
    Ok(session) => println!("{:?}", session.payment_status),
    Err(error) if error.is_not_found() => println!("no such session"),
    Err(Error::Api(error)) => {
        println!("Thawani said no: {} (code {:?})", error.description, error.code);
        for field in &error.fields {
            println!("  {}: {}", field.field, field.message);
        }
    }
    Err(error) => println!("could not reach Thawani: {error}"),
}
```

## Webhooks

Set a webhook URL and secret in the merchant portal and Thawani will tell
your server when a session or payment changes. Pass the raw request body and
the two headers to `webhook::parse`. It checks the signature first and only
then gives you the event.

```rust
use rs_thawani::webhook::{self, Event};

/// `body` must be the raw bytes of the request, exactly as they arrived.
fn handle(secret: &str, body: &[u8], timestamp: &str, signature: &str) -> rs_thawani::Result<()> {
    // timestamp is the thawani-timestamp header, signature is thawani-signature.
    match webhook::parse(secret, body, timestamp, signature)? {
        Event::CheckoutCompleted(session) => println!("invoice {} is paid", session.invoice),
        Event::PaymentFailed(payment) => println!("payment {} failed", payment.payment_id),
        _ => {}
    }
    Ok(())
}
```

A body with a bad signature gives `Error::InvalidSignature`. Answer it with
an error status and do nothing else.

The signature does not stop someone from replaying an old, genuine webhook.
If that matters to you, also reject timestamps that are too old.

## Saved cards

To let a returning customer pay without typing their card again:

1. Register them once with `client.customers().create("your-user-id")`.
2. Create their session with `.customer(&customer.id)` and
   `.save_card_on_success(true)`.
3. Next time, pick a card from `client.payment_methods().list(&customer.id)`
   and charge it with a payment intent.

```rust,ignore
let intent = client
    .payment_intents()
    .create(
        &CreatePaymentIntent::new("order-1043", 2_500)
            .return_url("https://shop.example/orders/1043")
            .payment_method(card_id),
    )
    .await?;

let intent = client.payment_intents().confirm(&intent.id).await?;

if intent.status == PaymentIntentStatus::RequiresAction {
    // The bank wants the customer to approve. Redirect them to
    // intent.next_action.unwrap().url
}
```

## Things the Thawani docs do not tell you

These came out of testing against the sandbox. The crate handles all of them
for you.

- `skip` is a page number that starts at 1, not an offset. Sending
  `skip=0` to the customer list returns HTTP 500.
- A missing session, customer or card is answered with HTTP 400, not 404.
  `error.is_not_found()` covers both.
- Asking for a customer that does not exist returns success with no data.
  The crate reports it as not found.
- A wrong API key is answered in a different error format from everything
  else. You still get a normal `Error::Api` with status 401.
- A `POST` without a body is rejected with HTTP 411 unless it carries
  `Content-Length: 0`.
- Listing payments needs an invoice or a payment intent. There is no way to
  list all payments.
- A customer with no saved cards is answered with an error. The crate gives
  you an empty list.
- Thawani does not check `client_customer_id` for uniqueness. Creating the
  same customer twice gives you two customers.
- Payment status is `successful` from the API and `Successful` in webhooks.
  Both parse to the same value.

## Testing

```sh
cargo test                           # fast, no network
cargo test --test live -- --ignored  # runs against Thawani's sandbox
```

The first command runs against a mock server using responses captured from
the sandbox. The second calls the real test environment with Thawani's public
test keys.

In your own tests, point the client at a mock server:

```rust,no_run
use rs_thawani::{Client, Environment};

let client = Client::new("secret", "publishable", Environment::Uat)
    .with_base_url("http://127.0.0.1:8080".parse().unwrap());
```

## Project status

Every endpoint in Thawani's public API reference is implemented and tested.
All of them were checked against the sandbox, with three exceptions that need
a card payment made in a browser first: a successful refund, a successful
payment intent charge, and the exact shape of a saved card. Those follow the
documentation and are tracked in the
[issues](https://github.com/ahmed-wahaibi/rs-thawani/issues).

Webhook parsing is built from the sample bodies in Thawani's docs.

The API may still change before 1.0.

TLS uses rustls by default. To use the system TLS library instead:

```toml
rs-thawani = { git = "https://github.com/ahmed-wahaibi/rs-thawani", default-features = false, features = ["native-tls"] }
```

## Contributing

Issues and pull requests are welcome. Please add a test with any change, and
run `cargo fmt` and `cargo clippy --all-targets -- -D warnings` first.

## License

[MIT](LICENSE)
