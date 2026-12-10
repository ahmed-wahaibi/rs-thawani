use serde::Deserialize;

/// Shorthand for results returned by this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Anything that can go wrong when talking to Thawani.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Thawani received the request and refused it.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// The request never completed: DNS, TLS, timeout and similar.
    #[error("could not reach thawani: {0}")]
    Http(#[from] reqwest::Error),
    /// Thawani answered with something this crate does not understand.
    #[error("could not read thawani's response: {0}")]
    Decode(#[from] serde_json::Error),
    /// A webhook's signature did not match its body. Do not trust it.
    #[error("the webhook signature does not match")]
    InvalidSignature,
}

impl Error {
    /// The API error, if Thawani refused the request.
    pub fn as_api(&self) -> Option<&ApiError> {
        match self {
            Error::Api(error) => Some(error),
            _ => None,
        }
    }

    /// True when the object you asked for does not exist.
    pub fn is_not_found(&self) -> bool {
        // Thawani reports a missing object as HTTP 400 with code 4003.
        self.as_api()
            .is_some_and(|error| error.code == Some(4003) || error.status == 404)
    }
}

/// An error reported by the Thawani API.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("thawani returned an error (HTTP {status}): {description}")]
pub struct ApiError {
    /// HTTP status code of the response.
    pub status: u16,
    /// Thawani's own code, for example `4003` for "object not found".
    /// Missing when the error did not come in Thawani's usual format,
    /// which is the case for a wrong API key.
    pub code: Option<u32>,
    /// Human readable explanation from Thawani.
    pub description: String,
    /// Per field problems, filled in when the request failed validation.
    pub fields: Vec<FieldError>,
}

/// One invalid field in a rejected request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FieldError {
    /// Name of the offending field.
    pub field: String,
    /// What is wrong with it.
    pub message: String,
}
