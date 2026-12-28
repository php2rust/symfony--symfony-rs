//! Port of Symfony\Component\Mailer\Bridge\MicrosoftGraph\TokenManager.php.
//!
//! The transport holds a [`SharedTokenManager`]: upstream's tests replace
//! the `TokenManager` with a subclass that overrides `getToken()`, which
//! is a [`TokenManagerInterface`] here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-graph-mailer TokenManager.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_clock::DatePoint;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::{at, text};

/// `TokenManager::getToken()`, which a subclass may override.
pub trait TokenManagerInterface: Any + fmt::Debug + Send + Sync {
    /// `getToken()`: an access token for the Graph API.
    ///
    /// # Errors
    ///
    /// The `HttpTransportException` when no token can be had.
    fn get_token(&self) -> Result<String>;
}

/// A token manager shared by a transport.
pub type SharedTokenManager = Arc<dyn TokenManagerInterface>;

/// `class TokenManager`: fetches and caches an `OAuth2` client credentials
/// token.
pub struct TokenManager {
    graph_endpoint: String,
    auth_endpoint: String,
    tenant_id: String,
    app_id: String,
    app_secret: String,
    client: SharedHttpClient,
    /// `$token` and `$tokenExpires`.
    token: Mutex<Option<(String, DatePoint)>>,
}

impl fmt::Debug for TokenManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $appSecret
        f.debug_struct("TokenManager")
            .field("graph_endpoint", &self.graph_endpoint)
            .field("auth_endpoint", &self.auth_endpoint)
            .field("tenant_id", &self.tenant_id)
            .field("app_id", &self.app_id)
            .finish_non_exhaustive()
    }
}

impl TokenManager {
    /// `new TokenManager($graphEndpoint, $authEndpoint, $tenantId, $appId,
    /// $appSecret, $client)`: `$graphEndpoint` is the Graph API URL to
    /// which to POST emails, `$authEndpoint` the authentication URL,
    /// `$tenantId` the Microsoft Azure tenant identifier, `$appId` and
    /// `$appSecret` the Microsoft Azure app registration ID and secret.
    #[must_use]
    pub fn new(
        graph_endpoint: &str,
        auth_endpoint: &str,
        tenant_id: &str,
        app_id: &str,
        app_secret: &str,
        client: SharedHttpClient,
    ) -> Self {
        Self {
            graph_endpoint: graph_endpoint.to_owned(),
            auth_endpoint: auth_endpoint.to_owned(),
            tenant_id: tenant_id.to_owned(),
            app_id: app_id.to_owned(),
            app_secret: app_secret.to_owned(),
            client,
            token: Mutex::new(None),
        }
    }

    /// `new DatePoint($modifier)`: a bad modifier is PHP's
    /// `DateMalformedStringException`.
    fn date_point(modifier: &str) -> Result<DatePoint> {
        DatePoint::new(modifier, None, None).map_err(|e| {
            Error::new(
                Class::Other(vec!["DateMalformedStringException".to_owned()]),
                e.to_string(),
            )
        })
    }
}

/// `assertEquals()` of two token managers: their settings.
impl PartialEq for TokenManager {
    fn eq(&self, other: &Self) -> bool {
        self.graph_endpoint == other.graph_endpoint
            && self.auth_endpoint == other.auth_endpoint
            && self.tenant_id == other.tenant_id
            && self.app_id == other.app_id
            && self.app_secret == other.app_secret
    }
}

impl TokenManagerInterface for TokenManager {
    fn get_token(&self) -> Result<String> {
        let mut cached = self.token.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((token, expires)) = cached.as_ref()
            && *expires > Self::date_point("now")?
        {
            return Ok(token.clone());
        }

        let endpoint = format!(
            "https://{}/{}/oauth2/v2.0/token",
            self.auth_endpoint, self.tenant_id
        );
        let mut body = PhpArray::new();
        body.insert("client_id", Value::from(self.app_id.as_str()));
        body.insert("client_secret", Value::from(self.app_secret.as_str()));
        body.insert(
            "scope",
            Value::from(format!("https://{}/.default", self.graph_endpoint)),
        );
        body.insert("grant_type", Value::from("client_credentials"));
        let mut options = PhpArray::new();
        options.insert("body", Value::Array(body));
        let response = self
            .client
            .request("POST", endpoint.as_bytes(), options)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(e) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Microsoft authentication server.",
                    response,
                )
                .with_previous(Arc::new(e)));
            }
        };

        if 200 != status_code {
            let content = response
                .get_content(false)
                .map_or_else(|_| String::new(), |c| c.to_string_lossy().into_owned());
            return Err(Error::http_transport(
                format!("Unable to authenticate: {content} (code {status_code})."),
                response,
            ));
        }

        let token_data = response
            .to_array(true)
            .map_err(|e| Error::from_throwable(Box::new(e)))?;
        let token = text(at(&token_data, "access_token"));
        let expires =
            Self::date_point(&format!("+{} seconds", text(at(&token_data, "expires_in"))))?;
        *cached = Some((token.clone(), expires));

        Ok(token)
    }
}
