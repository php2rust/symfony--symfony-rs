//! `Subscriber`: where a webhook is sent, and the secret it is signed with.
//!
//! Upstream: symfony/webhook Subscriber.php

use std::fmt;

use crate::exception::{Exception, ExceptionClass, Result};

/// `Subscriber`.
#[derive(Clone, PartialEq, Eq)]
pub struct Subscriber {
    url: String,
    secret: String,
}

impl Subscriber {
    /// `new Subscriber($url, $secret)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the secret is empty.
    pub fn new(url: impl Into<String>, secret: impl Into<String>) -> Result<Self> {
        let secret = secret.into();
        if secret.is_empty() {
            return Err(Exception::new(
                ExceptionClass::InvalidArgument,
                "A non-empty secret is required.",
            )
            .into());
        }
        Ok(Self {
            url: url.into(),
            secret,
        })
    }

    /// `getUrl()`.
    pub fn get_url(&self) -> &str {
        &self.url
    }

    /// `getSecret()`.
    pub fn get_secret(&self) -> &str {
        &self.secret
    }
}

impl fmt::Debug for Subscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter]
        f.debug_struct("Subscriber")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}
