//! An unofficial async client for [Thawani Pay](https://thawani.om), the
//! Omani payment gateway.
//!
//! Start with a [`Client`], then reach each part of the API through it:
//! [`Client::checkout`], [`Client::customers`], [`Client::payments`],
//! [`Client::refunds`], [`Client::payment_methods`] and
//! [`Client::payment_intents`]. Incoming notifications are handled by the
//! [`webhook`] module.
//!
//! ```no_run
//! use rs_thawani::{Client, CreateSession};
//!
//! # async fn run() -> rs_thawani::Result<()> {
//! // Thawani's public test keys. Use `Client::new` with your own to go live.
//! let client = Client::sandbox();
//!
//! let session = client
//!     .checkout()
//!     .create(
//!         &CreateSession::new("order-1042")
//!             .success_url("https://shop.example/thanks")
//!             .cancel_url("https://shop.example/cart")
//!             .product("Coffee beans", 2, 1_500),
//!     )
//!     .await?;
//!
//! // Send the customer here to pay, then check the session afterwards.
//! let pay_here = client.checkout().payment_url(&session.session_id);
//!
//! let session = client.checkout().retrieve(&session.session_id).await?;
//! if session.is_paid() {
//!     // Ship the order.
//! }
//! # Ok(())
//! # }
//! ```
//!
//! All amounts are whole numbers of baisa. 1 OMR is 1000 baisa.

#![warn(missing_docs)]

use serde::{Deserialize, Deserializer};

mod checkout;
mod client;
mod customers;
mod error;
mod payment_intents;
mod payment_methods;
mod payments;
mod refunds;
pub mod webhook;

pub use checkout::{Checkout, CreateSession, PaymentStatus, Product, Session};
pub use client::{Client, Environment};
pub use customers::{Customer, Customers};
pub use error::{ApiError, Error, FieldError, Result};
pub use payment_intents::{
    ConfirmPaymentIntent, CreatePaymentIntent, NextAction, PaymentIntent, PaymentIntentStatus,
    PaymentIntents,
};
pub use payment_methods::{PaymentMethod, PaymentMethods};
pub use payments::{Payment, Payments, TransactionStatus};
pub use refunds::{CreateRefund, Refund, Refunds};

/// Reads a JSON `null` as the type's default value. Thawani sends `null`
/// where an empty list or object would be expected.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Reads a number whether Thawani sends it as `12` or as `"12"`. Anything
/// else, `null` included, becomes `None`.
fn number_or_string<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Number(number) => number.as_u64(),
        serde_json::Value::String(text) => text.trim().parse().ok(),
        _ => None,
    })
}

// Compiles the examples in the README as part of `cargo test`.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
