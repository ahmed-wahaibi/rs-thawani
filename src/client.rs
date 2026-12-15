use std::fmt;
use std::time::Duration;

use reqwest::header::HeaderValue;
use reqwest::{Method, RequestBuilder, Url, redirect};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{ApiError, Result};

// Published in Thawani's docs for anyone to test with. They only work on UAT.
const SANDBOX_SECRET_KEY: &str = "rRQ26GcsZzoEhbrP2HZvLYDbn9C9et";
const SANDBOX_PUBLISHABLE_KEY: &str = "HGvTMLDssJghr9tlN9gr4DVYt0qyBy";

const API_KEY_HEADER: &str = "thawani-api-key";

/// The HTTP client used unless you bring your own.
///
/// Redirects are switched off. The secret key travels in a custom header,
/// and reqwest only strips well known headers such as `Authorization` when a
/// redirect crosses to another host. Following a redirect would hand the key,
/// and with it every customer's session data, to whoever the redirect names.
/// Thawani's API never redirects, so a redirect is reported as an error.
fn default_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(redirect::Policy::none())
        .referer(false)
        .build()
        .expect("the default reqwest client can be built")
}

/// Which Thawani environment to talk to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// The test environment at `uatcheckout.thawani.om`. No real money moves.
    Uat,
    /// The live environment at `checkout.thawani.om`.
    Production,
}

impl Environment {
    fn base_url(self) -> Url {
        let url = match self {
            Environment::Uat => "https://uatcheckout.thawani.om",
            Environment::Production => "https://checkout.thawani.om",
        };
        Url::parse(url).expect("hard-coded URL is valid")
    }
}

/// A Thawani API client.
///
/// Cloning is cheap and clones share one connection pool, so create it once
/// and pass it around.
///
/// ```
/// use rs_thawani::{Client, Environment};
///
/// let client = Client::new("secret key", "publishable key", Environment::Production);
/// ```
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base_url: Url,
    secret_key: String,
    publishable_key: String,
    timeout: Duration,
}

impl Client {
    /// Creates a client from the keys in your Thawani merchant portal.
    pub fn new(
        secret_key: impl Into<String>,
        publishable_key: impl Into<String>,
        environment: Environment,
    ) -> Self {
        Self {
            http: default_http_client(),
            base_url: environment.base_url(),
            secret_key: secret_key.into(),
            publishable_key: publishable_key.into(),
            timeout: Duration::from_secs(30),
        }
    }

    /// Creates a client for the UAT environment using the test keys Thawani
    /// publishes in its docs. Handy for trying things out before you have an
    /// account. The keys are shared by everyone, so do not store real data.
    pub fn sandbox() -> Self {
        Self::new(
            SANDBOX_SECRET_KEY,
            SANDBOX_PUBLISHABLE_KEY,
            Environment::Uat,
        )
    }

    /// Sends requests to a different host, such as a mock server in tests.
    pub fn with_base_url(mut self, base_url: Url) -> Self {
        self.base_url = base_url;
        self
    }

    /// Uses your own `reqwest::Client`, for example to go through a proxy.
    ///
    /// Build it with `redirect(reqwest::redirect::Policy::none())`. reqwest
    /// follows redirects by default and keeps the `thawani-api-key` header
    /// when doing so, even to another host, which would leak your secret key.
    pub fn with_http_client(mut self, http: reqwest::Client) -> Self {
        self.http = http;
        self
    }

    /// Sets how long to wait for each request. The default is 30 seconds.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Starts a request to `/api/v1/{path}`. Each segment is percent-encoded,
    /// so ids chosen by the merchant cannot change the path.
    pub(crate) fn request(&self, method: Method, path: &[&str]) -> RequestBuilder {
        let mut url = self.base_url.clone();
        if let Ok(mut segments) = url.path_segments_mut() {
            segments.pop_if_empty().extend(["api", "v1"]).extend(path);
        }
        let request = self.http.request(method, url).timeout(self.timeout);
        match HeaderValue::from_str(&self.secret_key) {
            Ok(mut key) => {
                // Keeps the key out of `Debug` output and HTTP tracing.
                key.set_sensitive(true);
                request.header(API_KEY_HEADER, key)
            }
            // Let reqwest report the invalid key when the request is sent.
            Err(_) => request.header(API_KEY_HEADER, self.secret_key.as_str()),
        }
    }

    /// The hosted payment page for a session.
    pub(crate) fn payment_url(&self, session_id: &str) -> String {
        let mut url = self.base_url.clone();
        if let Ok(mut segments) = url.path_segments_mut() {
            segments.pop_if_empty().extend(["pay", session_id]);
        }
        url.query_pairs_mut()
            .append_pair("key", &self.publishable_key);
        url.into()
    }

    /// Sends the request and returns the `data` part of Thawani's reply.
    pub(crate) async fn execute<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T> {
        // reqwest puts the request URL in its errors. The URL can hold a
        // customer id or an order reference, which often is an email, so it
        // is dropped before the error can reach anyone's logs.
        let response = request.send().await.map_err(reqwest::Error::without_url)?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(reqwest::Error::without_url)?;
        parse(status.as_u16(), status.is_success(), &body)
    }
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The secret key is left out on purpose so it cannot end up in logs.
        f.debug_struct("Client")
            .field("base_url", &self.base_url.as_str())
            .field("publishable_key", &self.publishable_key)
            .finish_non_exhaustive()
    }
}

/// Thawani wraps every reply as `{success, code, description, data}`. A wrong
/// API key is the exception: that comes back as problem details with `title`
/// and `detail`.
#[derive(Deserialize, Default)]
struct Envelope {
    success: Option<bool>,
    code: Option<u32>,
    description: Option<String>,
    #[serde(default)]
    data: Value,
    detail: Option<String>,
    title: Option<String>,
}

fn parse<T: DeserializeOwned>(status: u16, ok: bool, body: &[u8]) -> Result<T> {
    let envelope = match serde_json::from_slice::<Envelope>(body) {
        Ok(envelope) => envelope,
        Err(error) if ok => return Err(error.into()),
        Err(_) => Envelope::default(),
    };
    if ok && envelope.success == Some(true) {
        return Ok(serde_json::from_value(envelope.data)?);
    }
    let fields = envelope
        .data
        .get("error")
        .and_then(|errors| serde_json::from_value(errors.clone()).ok())
        .unwrap_or_default();
    let description = envelope
        .description
        .or(envelope.detail)
        .or(envelope.title)
        .unwrap_or_else(|| format!("HTTP {status}"));
    Err(ApiError {
        status,
        code: envelope.code,
        description,
        fields,
    }
    .into())
}

#[cfg(test)]
mod tests;
