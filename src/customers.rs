//! Customers: needed for saving cards and charging them later.

use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use crate::{Client, Result};

/// A customer registered with Thawani.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Customer {
    /// Thawani's id for the customer, starting with `cus_`. Pass it when
    /// creating a session or a payment intent.
    pub id: String,
    /// The id you supplied, such as a user id or an email address.
    pub customer_client_id: String,
}

/// Access to customers. Get one with [`Client::customers`].
#[derive(Debug, Clone, Copy)]
pub struct Customers<'a> {
    client: &'a Client,
}

impl Client {
    /// Customers: register the people who pay you so they can save a card.
    pub fn customers(&self) -> Customers<'_> {
        Customers { client: self }
    }
}

impl Customers<'_> {
    /// Registers a customer. `client_customer_id` is your own id for them.
    /// Thawani does not check it for uniqueness: calling this twice with the
    /// same id gives you two customers.
    pub async fn create(&self, client_customer_id: &str) -> Result<Customer> {
        let request = self
            .client
            .request(Method::POST, &["customers"])
            .json(&json!({ "client_customer_id": client_customer_id }));
        self.client.execute(request).await
    }
}
