//! Customers: needed for saving cards and charging them later.

use reqwest::Method;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::json;

use crate::{ApiError, Client, Result};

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

    /// Fetches a customer by their Thawani id.
    pub async fn retrieve(&self, customer_id: &str) -> Result<Customer> {
        let request = self
            .client
            .request(Method::GET, &["customers", customer_id]);
        let customer: Option<Customer> = self.client.execute(request).await?;
        // For an unknown customer Thawani reports success and sends no data.
        // Report that the same way as every other missing object.
        customer.ok_or_else(|| {
            ApiError {
                status: 200,
                code: Some(4003),
                description: "customer not found".to_owned(),
                fields: Vec::new(),
            }
            .into()
        })
    }

    /// Lists customers. `limit` is the page size and `page` starts at 1.
    pub async fn list(&self, limit: u32, page: u32) -> Result<Vec<Customer>> {
        // Thawani calls this parameter `skip`, but it is a page number that
        // starts at 1. Sending 0 makes the API answer HTTP 500.
        let request = self
            .client
            .request(Method::GET, &["customers"])
            .query(&[("limit", limit), ("skip", page.max(1))]);
        self.client.execute(request).await
    }

    /// Removes a customer.
    pub async fn delete(&self, customer_id: &str) -> Result<()> {
        let request = self
            .client
            .request(Method::DELETE, &["customers", customer_id]);
        self.client.execute::<IgnoredAny>(request).await?;
        Ok(())
    }
}
