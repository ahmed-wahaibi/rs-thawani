//! An unofficial async client for the [Thawani Pay](https://thawani.om) checkout API.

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
