//! Payment methods: the cards a customer has saved.

use reqwest::Method;
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::{Client, Customer, Error, Result, number_or_string};

/// A saved card.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct PaymentMethod {
    /// Thawani's id for the card, starting with `card_`. Pass it to a
    /// payment intent to charge the card.
    pub id: String,
    /// First six digits of the card.
    #[serde(default, deserialize_with = "number_or_string")]
    pub bin: Option<u64>,
    /// The card number with all but the last four digits hidden.
    pub masked_card: Option<String>,
    /// Month the card expires, 1 to 12.
    #[serde(default, deserialize_with = "number_or_string")]
    pub expiry_month: Option<u64>,
    /// Year the card expires.
    #[serde(default, deserialize_with = "number_or_string")]
    pub expiry_year: Option<u64>,
    /// The name the customer gave the card.
    pub nickname: Option<String>,
    /// `Visa` or `MasterCard`.
    pub brand: Option<String>,
    /// `Debit` or `Credit`.
    pub card_type: Option<String>,
    /// The customer the card belongs to.
    pub customer: Option<Customer>,
}

/// Access to saved cards. Get one with [`Client::payment_methods`].
#[derive(Debug, Clone, Copy)]
pub struct PaymentMethods<'a> {
    client: &'a Client,
}

impl Client {
    /// Payment methods: the cards your customers saved at checkout.
    pub fn payment_methods(&self) -> PaymentMethods<'_> {
        PaymentMethods { client: self }
    }
}

impl PaymentMethods<'_> {
    /// Lists the cards a customer has saved. A customer with no cards gives
    /// an empty list.
    pub async fn list(&self, customer_id: &str) -> Result<Vec<PaymentMethod>> {
        let request = self
            .client
            .request(Method::GET, &["payment_methods"])
            .query(&[("customer_id", customer_id)]);
        match self.client.execute(request).await {
            // Thawani reports "no saved cards" as an error. A missing
            // customer has the same code, so the text is all there is to
            // tell the two apart.
            Err(Error::Api(error))
                if error
                    .description
                    .eq_ignore_ascii_case("payment method not found") =>
            {
                Ok(Vec::new())
            }
            other => other,
        }
    }

    /// Removes a saved card.
    pub async fn delete(&self, card_id: &str) -> Result<()> {
        let request = self
            .client
            .request(Method::DELETE, &["payment_methods", card_id]);
        self.client.execute::<IgnoredAny>(request).await?;
        Ok(())
    }
}
