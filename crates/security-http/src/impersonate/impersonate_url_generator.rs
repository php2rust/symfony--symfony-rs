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

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::switch_user_token::SWITCH_USER_TOKEN;
use symfony_security_core::authentication::token::token_interface::is_instance_of;
use symfony_security_csrf::CsrfTokenManagerRef;

use crate::http_utils::UrlGenerator;
use crate::logout::logout_url_generator::url_for_path;
use crate::util::UrlForm;
use crate::util::url_parts::UrlParts;

/// `ImpersonateUrlGenerator::class`.
pub const IMPERSONATE_URL_GENERATOR: &str =
    "Symfony\\Component\\Security\\Http\\Impersonate\\ImpersonateUrlGenerator";

/// `SwitchUserListener::EXIT_VALUE`.
pub const EXIT_VALUE: &str = "_exit";

/// What the generator asks `SecurityBundle`'s `FirewallMap`.
pub trait SwitchUserConfigs: Send + Sync {
    /// `$firewallMap->getFirewallConfig($request)?->getSwitchUser()`: the
    /// `switch_user` configuration of the request's firewall, when it has
    /// one.
    ///
    /// # Errors
    ///
    /// What the map throws.
    fn get_switch_user(&self, request: &RequestHandle) -> Result<Option<PhpArray>, Throwable>;
}

/// `class ImpersonateUrlGenerator`.
pub struct ImpersonateUrlGenerator {
    request_stack: RequestStack,
    firewall_map: Arc<dyn SwitchUserConfigs>,
    token_storage: Arc<dyn TokenStorageInterface>,
    url_generator: Option<Arc<dyn UrlGenerator>>,
    csrf_token_manager: Option<CsrfTokenManagerRef>,
}

impl std::fmt::Debug for ImpersonateUrlGenerator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImpersonateUrlGenerator")
            .finish_non_exhaustive()
    }
}

fn logic(message: &str) -> Throwable {
    PhpException::new(PhpClass::LogicException, message).throwable()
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
            url_generator: None,
            csrf_token_manager: None,
        }
    }

    /// `$urlGenerator`: generates the URL of a `path` that is a route name.
    #[must_use]
    pub fn with_url_generator(mut self, url_generator: Option<Arc<dyn UrlGenerator>>) -> Self {
        self.url_generator = url_generator;
        self
    }

    /// `$csrfTokenManager`.
    #[must_use]
    pub fn with_csrf_token_manager(
        mut self,
        csrf_token_manager: Option<CsrfTokenManagerRef>,
    ) -> Self {
        self.csrf_token_manager = csrf_token_manager;
        self
    }

    /// `generateImpersonationPath($identifier, $targetUri)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` when the firewall has no `switch_user`, or when
    /// a service that its configuration needs is missing.
    pub fn generate_impersonation_path(
        &self,
        identifier: &str,
        target_uri: Option<&[u8]>,
    ) -> Result<PhpString, Throwable> {
        self.build_url(ReferenceType::AbsolutePath, target_uri, identifier)
    }

    /// `generateImpersonationUrl($identifier, $targetUri)`.
    ///
    /// # Errors
    ///
    /// As [`ImpersonateUrlGenerator::generate_impersonation_path`].
    pub fn generate_impersonation_url(
        &self,
        identifier: &str,
        target_uri: Option<&[u8]>,
    ) -> Result<PhpString, Throwable> {
        self.build_url(ReferenceType::AbsoluteUrl, target_uri, identifier)
    }

    /// `generateExitPath($targetUri)`.
    ///
    /// # Errors
    ///
    /// As [`ImpersonateUrlGenerator::generate_impersonation_path`].
    pub fn generate_exit_path(&self, target_uri: Option<&[u8]>) -> Result<PhpString, Throwable> {
        self.build_url(ReferenceType::AbsolutePath, target_uri, EXIT_VALUE)
    }

    /// `generateExitUrl($targetUri)`.
    ///
    /// # Errors
    ///
    /// As [`ImpersonateUrlGenerator::generate_impersonation_path`].
    pub fn generate_exit_url(&self, target_uri: Option<&[u8]>) -> Result<PhpString, Throwable> {
        self.build_url(ReferenceType::AbsoluteUrl, target_uri, EXIT_VALUE)
    }

    /// `generateImpersonationForm($identifier, $targetUri)`: the action and
    /// the hidden fields of a form triggering the impersonation.
    ///
    /// Unlike the URLs, this keeps the parameters out of the address bar and
    /// works with a path restricted to POST requests. The fields hold the
    /// identifier of the user to switch to, the page to come back to and the
    /// CSRF token when enabled, except the ones the route of the path takes
    /// as placeholders.
    ///
    /// # Errors
    ///
    /// As [`ImpersonateUrlGenerator::generate_impersonation_path`].
    pub fn generate_impersonation_form(
        &self,
        identifier: &str,
        target_uri: Option<&[u8]>,
    ) -> Result<UrlForm, Throwable> {
        Ok(self
            .build_parts(ReferenceType::AbsolutePath, target_uri, identifier)?
            .into_form())
    }

    /// `generateExitForm($targetUri)`: the action and the hidden fields of a
    /// form exiting the impersonation. The action is empty when the current
    /// user is not impersonating anyone, so that a template can skip the
    /// form.
    ///
    /// # Errors
    ///
    /// As [`ImpersonateUrlGenerator::generate_impersonation_path`].
    pub fn generate_exit_form(&self, target_uri: Option<&[u8]>) -> Result<UrlForm, Throwable> {
        self.generate_impersonation_form(EXIT_VALUE, target_uri)
    }

    /// `isImpersonatedUser()`.
    fn is_impersonated_user(&self) -> Result<bool, Throwable> {
        Ok(self
            .token_storage
            .get_token()
            .map_err(|e| Arc::new(e) as Throwable)?
            .is_some_and(|token| is_instance_of(&*token, SWITCH_USER_TOKEN)))
    }

    /// `buildUrl($referenceType, $targetUri, $identifier)`.
    fn build_url(
        &self,
        reference_type: ReferenceType,
        target_uri: Option<&[u8]>,
        identifier: &str,
    ) -> Result<PhpString, Throwable> {
        Ok(self
            .build_parts(reference_type, target_uri, identifier)?
            .into_url())
    }

    /// `buildParts($referenceType, $targetUri, $identifier)`.
    fn build_parts(
        &self,
        reference_type: ReferenceType,
        target_uri: Option<&[u8]>,
        identifier: &str,
    ) -> Result<UrlParts, Throwable> {
        let Some(request) = self.request_stack.get_current_request() else {
            return Ok(UrlParts::default());
        };

        if !self.is_impersonated_user()? && identifier == EXIT_VALUE {
            return Ok(UrlParts::default());
        }

        let Some(config) = self.firewall_map.get_switch_user(&request)? else {
            return Err(logic(
                "Unable to generate the impersonate URLs without a firewall configured for the user switch.",
            ));
        };
        let option = |name: &str| {
            config
                .get(&Key::from(name))
                .filter(|value| !value.is_null())
                .map(|value| value.to_php_string().unwrap_or_default())
        };

        let mut parameters = PhpArray::new();
        parameters.insert(
            Key::from_bytes(option("parameter").unwrap_or_default().as_bytes()),
            Value::from(identifier),
        );
        let mut csrf_parameter = None;
        let request_uri = request.with_mut(Request::get_request_uri).map_err(boxed)?;
        let request_uri = same_host_uri(request_uri.as_bytes());

        if config
            .get(&Key::from("enable_csrf"))
            .is_some_and(Value::is_truthy)
        {
            let Some(manager) = &self.csrf_token_manager else {
                return Err(logic(
                    "Unable to generate the impersonate URLs without a CSRF token manager.",
                ));
            };

            // the token id is served by the manager the firewall configured
            // for it
            let name = option("csrf_parameter").unwrap_or_default();
            let token = manager
                .get_token(
                    &option("csrf_token_id")
                        .unwrap_or_default()
                        .to_string_lossy(),
                )
                .map_err(|e| Arc::new(e) as Throwable)?;
            parameters.insert(
                Key::from_bytes(name.as_bytes()),
                Value::from(token.get_value()),
            );
            csrf_parameter = Some(name);
        }

        let url = if let Some(path) = option("path") {
            // the switch happens on a dedicated endpoint, so the page to come
            // back to is carried explicitly, unless the listener is left to
            // redirect to the configured target route
            let target_uri = target_uri.or_else(|| {
                (identifier == EXIT_VALUE || option("target_route").is_none())
                    .then_some(request_uri.as_slice())
            });
            if let Some(target_uri) = target_uri {
                parameters.insert("_target_path", Value::string(target_uri.to_vec()));
            }

            if !path.as_bytes().starts_with(b"/") {
                let Some(url_generator) = &self.url_generator else {
                    return Err(logic(
                        "Unable to generate the impersonate URLs from a route name without a URL generator.",
                    ));
                };

                // the route may take some of the parameters as placeholders,
                // only the others are left over
                let url = url_generator
                    .generate(path.as_bytes(), parameters, reference_type)
                    .map_err(|e| Arc::new(e) as Throwable)?;
                return Ok(UrlParts::split(&url, csrf_parameter));
            }

            url_for_path(&request, path.as_bytes(), reference_type)?
        } else {
            let url = target_uri.unwrap_or(&request_uri);
            if reference_type == ReferenceType::AbsoluteUrl {
                url_for_path(&request, url, reference_type)?
            } else {
                PhpString::from(url)
            }
        };

        Ok(UrlParts {
            url,
            parameters,
            csrf_parameter,
        })
    }
}
