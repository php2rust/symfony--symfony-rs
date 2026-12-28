//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\KubernetesAuthTokenProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/hashicorp-vault-key-management KubernetesAuthTokenProvider.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::path::to_path;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, clock, string};
use symfony_http_client::HttpClientInterface;
use symfony_key_management::exception::{Result, runtime, text};
use symfony_key_management::http::{
    CachedToken, TokenProviderInterface, at, read, request_failed, send, string_at,
};

use crate::transit_kms::{encode_path, join_strings};

const EXPIRY_SAFETY_MARGIN_SECONDS: i64 = 60;

/// `final class KubernetesAuthTokenProvider`: logs in to Vault's
/// Kubernetes authentication method with the token of the pod's service
/// account.
///
/// That token is read from the disk at each login, as the kubelet rotates
/// it. The Vault token is cached until 60 seconds before its lease ends,
/// or until half of a shorter lease; without a lease, until it is
/// invalidated.
pub struct KubernetesAuthTokenProvider {
    client: Arc<dyn HttpClientInterface>,
    role: PhpString,
    mount_point: PhpString,
    jwt_path: PhpString,
    namespace: Option<PhpString>,
    token: CachedToken,
}

impl fmt::Debug for KubernetesAuthTokenProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KubernetesAuthTokenProvider")
            .field("role", &self.role)
            .field("mount_point", &self.mount_point)
            .field("jwt_path", &self.jwt_path)
            .field("namespace", &self.namespace)
            .finish_non_exhaustive()
    }
}

impl KubernetesAuthTokenProvider {
    /// `KubernetesAuthTokenProvider::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\HashiCorpVault\\KubernetesAuthTokenProvider";
    /// `KubernetesAuthTokenProvider::DEFAULT_JWT_PATH`.
    pub const DEFAULT_JWT_PATH: &'static str =
        "/var/run/secrets/kubernetes.io/serviceaccount/token";

    /// `new KubernetesAuthTokenProvider($client, $role)`: `client` is
    /// scoped to the URL of Vault, as the one of
    /// [`TransitKms`](crate::TransitKms).
    pub fn new(client: Arc<dyn HttpClientInterface>, role: impl Into<PhpString>) -> Self {
        Self {
            client,
            role: role.into(),
            mount_point: PhpString::from("kubernetes"),
            jwt_path: PhpString::from(Self::DEFAULT_JWT_PATH),
            namespace: None,
            token: CachedToken::default(),
        }
    }

    /// `$mountPoint`: where the authentication method is enabled, without
    /// the prefix `auth/`.
    #[must_use]
    pub fn with_mount_point(mut self, mount_point: impl Into<PhpString>) -> Self {
        self.mount_point = mount_point.into();
        self
    }

    /// `$jwtPath`: the file with the token of the service account.
    #[must_use]
    pub fn with_jwt_path(mut self, jwt_path: impl Into<PhpString>) -> Self {
        self.jwt_path = jwt_path.into();
        self
    }

    /// `$namespace`.
    #[must_use]
    pub fn with_namespace(mut self, namespace: impl Into<PhpString>) -> Self {
        self.namespace = Some(namespace.into());
        self
    }

    /// `readServiceAccountToken()`.
    fn read_service_account_token(&self) -> Result<Vec<u8>> {
        let path = self.jwt_path.as_bytes();
        let content = to_path(path)
            .filter(|file| file.is_file())
            .and_then(|file| std::fs::read(file).ok())
            .ok_or_else(|| {
                runtime(text(&[
                    b"Cannot read the Kubernetes service-account token from \"",
                    path,
                    b"\".",
                ]))
            })?;
        let jwt = string::trim(&content);
        if jwt.is_empty() {
            return Err(runtime(text(&[
                b"The Kubernetes service-account token file \"",
                path,
                b"\" is empty.",
            ])));
        }
        Ok(jwt.to_vec())
    }
}

impl TokenProviderInterface for KubernetesAuthTokenProvider {
    fn get_token(&self) -> Result<PhpString> {
        if let Some(token) = self.token.get() {
            return Ok(token);
        }

        let jwt = self.read_service_account_token()?;
        let mut headers = PhpArray::new();
        if let Some(namespace) = &self.namespace {
            headers.insert("X-Vault-Namespace", Value::String(namespace.clone()));
        }
        let mut body = PhpArray::new();
        body.insert("role", Value::String(self.role.clone()));
        body.insert("jwt", Value::string(jwt));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("json", Value::Array(body));

        let url = [
            b"auth/",
            &*encode_path(self.mount_point.as_bytes()),
            b"/login",
        ]
        .concat();
        let (response, status) = send(
            &*self.client,
            "POST",
            &url,
            options,
            "Failed to reach Vault.",
        )?;
        let payload = read(
            (&response, status),
            false,
            "Vault returned a non-JSON login response",
            "Failed to read the Vault login response",
        )?;
        if status >= 300 {
            let reason = join_strings(&payload);
            return Err(request_failed(
                "Vault Kubernetes login failed",
                status,
                reason.as_deref(),
            ));
        }

        let auth = at(&payload, &["auth"]).and_then(Value::as_array);
        let token = auth.and_then(|auth| string_at(auth, "client_token"));
        let lease = auth.and_then(|auth| at(auth, &["lease_duration"]));
        let (Some(token), Some(&Value::Int(lease @ 0..))) =
            (token.filter(|token| !token.as_bytes().is_empty()), lease)
        else {
            return Err(runtime("Vault returned a malformed login response."));
        };
        let expires_at = if lease == 0 {
            i64::MAX
        } else {
            clock::time().saturating_add(lease - EXPIRY_SAFETY_MARGIN_SECONDS.min(lease / 2))
        };
        Ok(self.token.keep(token.clone(), expires_at))
    }

    fn invalidate_token(&self, token: &[u8]) {
        self.token.invalidate(token);
    }
}
