//! An unofficial async client for the [Thawani Pay](https://thawani.om) checkout API.

#![warn(missing_docs)]

use serde::{Deserialize, Deserializer};

mod checkout;
mod client;
mod customers;
mod error;
mod payments;
mod refunds;
pub mod webhook;

pub use checkout::{Checkout, CreateSession, PaymentStatus, Product, Session};
pub use client::{Client, Environment};
pub use customers::{Customer, Customers};
pub use error::{ApiError, Error, FieldError, Result};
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
