//! Port of Symfony\Component\KeyManagement\Bridge\AzureKeyVault\ClientCredentialsTokenProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/azure-keyvault-key-management ClientCredentialsTokenProvider.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{PhpString, clock};
use symfony_http_client::HttpClientInterface;
use symfony_key_management::exception::Result;
use symfony_key_management::http::{CachedToken, TokenProviderInterface, TokenRequest};

/// `final class ClientCredentialsTokenProvider`: gets a token of Azure AD
/// for a tenant, a client id and a client secret. The token is kept until
/// 60 seconds before it expires.
pub struct ClientCredentialsTokenProvider {
    client: Arc<dyn HttpClientInterface>,
    tenant_id: PhpString,
    client_id: PhpString,
    client_secret: PhpString,
    audience: PhpString,
    authority: PhpString,
    token: CachedToken,
}

impl fmt::Debug for ClientCredentialsTokenProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $clientSecret
        f.debug_struct("ClientCredentialsTokenProvider")
            .field("tenant_id", &self.tenant_id)
            .field("client_id", &self.client_id)
            .field("audience", &self.audience)
            .field("authority", &self.authority)
            .finish_non_exhaustive()
    }
}

impl ClientCredentialsTokenProvider {
    /// `ClientCredentialsTokenProvider::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\AzureKeyVault\\ClientCredentialsTokenProvider";

    /// `new ClientCredentialsTokenProvider($client, $tenantId, $clientId, $clientSecret)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        tenant_id: impl Into<PhpString>,
        client_id: impl Into<PhpString>,
        client_secret: impl Into<PhpString>,
    ) -> Self {
        Self {
            client,
            tenant_id: tenant_id.into(),
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            audience: PhpString::from("https://vault.azure.net/.default"),
            authority: PhpString::from("https://login.microsoftonline.com"),
            token: CachedToken::default(),
        }
    }

    /// `$audience`.
    #[must_use]
    pub fn with_audience(mut self, audience: impl Into<PhpString>) -> Self {
        self.audience = audience.into();
        self
    }

    /// `$authority`: the endpoint of Microsoft Entra, another one in a
    /// sovereign cloud.
    #[must_use]
    pub fn with_authority(mut self, authority: impl Into<PhpString>) -> Self {
        self.authority = authority.into();
        self
    }
}

impl TokenProviderInterface for ClientCredentialsTokenProvider {
    fn get_token(&self) -> Result<PhpString> {
        if let Some(token) = self.token.get() {
            return Ok(token);
        }

        let mut authority = self.authority.as_bytes();
        while let Some(rest) = authority.strip_suffix(b"/") {
            authority = rest;
        }
        let url = [
            authority,
            b"/",
            &rawurlencode(self.tenant_id.as_bytes()),
            b"/oauth2/v2.0/token",
        ]
        .concat();
        let request = TokenRequest {
            service: "Azure AD",
            url: &url,
        };
        request.send(
            &*self.client,
            &[
                ("grant_type", b"client_credentials"),
                ("client_id", self.client_id.as_bytes()),
                ("client_secret", self.client_secret.as_bytes()),
                ("scope", self.audience.as_bytes()),
            ],
            &self.token,
            clock::time,
        )
    }

    fn invalidate_token(&self, token: &[u8]) {
        self.token.invalidate(token);
    }
}
