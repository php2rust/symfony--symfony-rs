//! Port of Symfony\Component\Security\Http\Impersonate\ImpersonateUrlGenerator.php:
//! the URLs to impersonate a user and to exit the impersonation.
//!
//! Upstream's constructor takes `SecurityBundle`'s `FirewallMap`; this crate
//! cannot depend on the bundle, so the firewall configuration comes
//! through [`SwitchUserConfigs`], which the bundle's `FirewallMap`
//! implements.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Impersonate/ImpersonateUrlGenerator.php

use std::sync::Arc;

use php_value::url::http_build_query;
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::switch_user_token::SWITCH_USER_TOKEN;
use symfony_security_core::authentication::token::token_interface::is_instance_of;

/// `ImpersonateUrlGenerator::class`.
pub const IMPERSONATE_URL_GENERATOR: &str =
    "Symfony\\Component\\Security\\Http\\Impersonate\\ImpersonateUrlGenerator";

/// `SwitchUserListener::EXIT_VALUE`.
pub const EXIT_VALUE: &str = "_exit";

/// What the generator asks `SecurityBundle`'s `FirewallMap`.
pub trait SwitchUserConfigs: Send + Sync {
    /// `$firewallMap->getFirewallConfig($request)->getSwitchUser()`: the
    /// `switch_user` configuration of the request's firewall.
    ///
    /// # Errors
    ///
    /// What the map throws, and the `\Error` of a call on a `null`
    /// configuration.
    fn get_switch_user(&self, request: &RequestHandle) -> Result<Option<PhpArray>, Throwable>;
}

/// `class ImpersonateUrlGenerator`.
pub struct ImpersonateUrlGenerator {
    request_stack: RequestStack,
    firewall_map: Arc<dyn SwitchUserConfigs>,
    token_storage: Arc<dyn TokenStorageInterface>,
}

impl std::fmt::Debug for ImpersonateUrlGenerator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImpersonateUrlGenerator")
            .finish_non_exhaustive()
    }
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

/// The request URI with the second character of a leading `//` or `/\`
/// encoded: even with tabs or newlines in between, it would make the path
/// point to another host.
pub fn same_host_uri(uri: &[u8]) -> Vec<u8> {
    let mut uri = uri.to_vec();
    if uri.first() == Some(&b'/')
        && let Some(at) = uri[1..]
            .iter()
            .position(|b| !matches!(b, b'\t' | b'\n' | b'\r'))
            .map(|at| at + 1)
    {
        let encoded: &[u8] = match uri[at] {
            b'/' => b"%2F",
            b'\\' => b"%5C",
            _ => return uri,
        };
        uri.splice(at..=at, encoded.iter().copied());
    }
    uri
}

impl ImpersonateUrlGenerator {
    /// `new ImpersonateUrlGenerator($requestStack, $firewallMap,
    /// $tokenStorage)`.
    pub fn new(
        request_stack: RequestStack,
        firewall_map: Arc<dyn SwitchUserConfigs>,
        token_storage: Arc<dyn TokenStorageInterface>,
    ) -> Self {
        Self {
            request_stack,
            firewall_map,
            token_storage,
        }
    }

    /// `generateImpersonationPath($identifier)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` when the firewall has no `switch_user`.
    pub fn generate_impersonation_path(&self, identifier: &str) -> Result<PhpString, Throwable> {
        self.build_path(None, identifier)
    }

    /// `generateImpersonationUrl($identifier)`.
    ///
    /// # Errors
    ///
    /// As [`ImpersonateUrlGenerator::generate_impersonation_path`].
    pub fn generate_impersonation_url(&self, identifier: &str) -> Result<PhpString, Throwable> {
        let Some(request) = self.request_stack.get_current_request() else {
            return Ok(PhpString::from(""));
        };
        let path = self.build_path(None, identifier)?;
        request
            .with_mut(|request: &mut Request| request.get_uri_for_path(path.as_bytes()))
            .map_err(boxed)
    }

    /// `generateExitPath($targetUri)`.
    ///
    /// # Errors
    ///
    /// As [`ImpersonateUrlGenerator::generate_impersonation_path`].
    pub fn generate_exit_path(&self, target_uri: Option<&[u8]>) -> Result<PhpString, Throwable> {
        self.build_path(target_uri, EXIT_VALUE)
    }

    /// `generateExitUrl($targetUri)`.
    ///
    /// # Errors
    ///
    /// As [`ImpersonateUrlGenerator::generate_impersonation_path`].
    pub fn generate_exit_url(&self, target_uri: Option<&[u8]>) -> Result<PhpString, Throwable> {
        let Some(request) = self.request_stack.get_current_request() else {
            return Ok(PhpString::from(""));
        };
        let path = self.build_path(target_uri, EXIT_VALUE)?;
        request
            .with_mut(|request: &mut Request| request.get_uri_for_path(path.as_bytes()))
            .map_err(boxed)
    }

    /// `isImpersonatedUser()`.
    fn is_impersonated_user(&self) -> Result<bool, Throwable> {
        Ok(self
            .token_storage
            .get_token()
            .map_err(|e| Arc::new(e) as Throwable)?
            .is_some_and(|token| is_instance_of(&*token, SWITCH_USER_TOKEN)))
    }

    /// `buildPath($targetUri, $identifier)`.
    fn build_path(
        &self,
        target_uri: Option<&[u8]>,
        identifier: &str,
    ) -> Result<PhpString, Throwable> {
        let Some(request) = self.request_stack.get_current_request() else {
            return Ok(PhpString::from(""));
        };

        if !self.is_impersonated_user()? && identifier == EXIT_VALUE {
            return Ok(PhpString::from(""));
        }

        let Some(switch_user_config) = self.firewall_map.get_switch_user(&request)? else {
            return Err(PhpException::new(
                PhpClass::LogicException,
                "Unable to generate the impersonate URLs without a firewall configured for the user switch.",
            )
            .throwable());
        };

        let mut target_uri = if let Some(target_uri) = target_uri {
            target_uri.to_vec()
        } else {
            let request_uri = request.with_mut(Request::get_request_uri).map_err(boxed)?;
            same_host_uri(request_uri.as_bytes())
        };

        let parameter = switch_user_config
            .get(&Key::from("parameter"))
            .cloned()
            .unwrap_or(Value::Null);
        let mut query = PhpArray::new();
        query.insert(
            Key::from(parameter.to_php_string().unwrap_or_default()),
            Value::from(identifier),
        );
        target_uri.push(if target_uri.contains(&b'?') {
            b'&'
        } else {
            b'?'
        });
        target_uri.extend(http_build_query(&query, b"&").unwrap_or_default());

        Ok(PhpString::from(target_uri))
    }
}
