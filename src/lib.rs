//! An unofficial async client for the [Thawani Pay](https://thawani.om) checkout API.

mod client;
mod error;

pub use client::{Client, Environment};
pub use error::{ApiError, Error, FieldError, Result};
