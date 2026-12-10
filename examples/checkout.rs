//! Creates a checkout session on Thawani's test environment and prints the
//! link to pay it.
//!
//! ```text
//! cargo run --example checkout
//! ```

use std::time::{SystemTime, UNIX_EPOCH};

use rs_thawani::{Client, CreateSession};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Thawani's public test keys. Swap in `Client::new` with your own keys
    // and `Environment::Production` to take real payments.
    let client = Client::sandbox();

    let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let session = client
        .checkout()
        .create(
            &CreateSession::new(format!("example-order-{seconds}"))
                .success_url("https://example.com/success")
                .cancel_url("https://example.com/cancel")
                .product("Coffee beans", 2, 1_500)
                .product("Delivery", 1, 500)
                .metadata("customer_name", "Example Customer"),
        )
        .await?;

    println!("Session  {}", session.session_id);
    println!("Invoice  {}", session.invoice);
    println!(
        "Total    {}.{:03} OMR",
        session.total_amount / 1000,
        session.total_amount % 1000
    );
    println!("Status   {:?}", session.payment_status);
    println!();
    println!("Pay here with the test card 4242 4242 4242 4242, OTP 1234:");
    println!("{}", client.checkout().payment_url(&session.session_id));
    Ok(())
}
