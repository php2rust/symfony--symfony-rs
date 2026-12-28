//! Port of Symfony\Component\Security\Csrf\CsrfTokenManager.php.
//!
//! The namespace is a [`Namespace`]: PHP's `string|RequestStack|callable|null`
//! (a value of another type, which PHP refuses with an
//! `InvalidArgumentException`, cannot be built in Rust). `$_SERVER` is
//! symfony-http-foundation's superglobal of this thread.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf CsrfTokenManager.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;
use symfony_http_foundation::php::with_globals;
use symfony_http_foundation::request_stack::RequestStack;

use crate::csrf_token::CsrfToken;
use crate::csrf_token_manager_interface::CsrfTokenManagerInterface;
use crate::exception::Error;
use crate::php::{base64_uri_safe, base64_uri_safe_decode, hash_equals, random_bytes, xxh128};
use crate::token_generator::{TokenGeneratorInterface, UriSafeTokenGenerator};
use crate::token_storage::{NativeSessionTokenStorage, TokenStorageInterface};

/// The `$namespace` argument.
#[derive(Clone, Default)]
pub enum Namespace {
    /// `null`: `https-` when `$_SERVER['HTTPS']` is set and not `off`.
    #[default]
    SuperGlobal,
    /// A `RequestStack`: `https-` when its main request is secure; the
    /// superglobal without a main request.
    RequestStack(RequestStack),
    /// A callable returning the namespace.
    Callable(Arc<dyn Fn() -> String + Send + Sync>),
    /// A string.
    String(String),
}

impl fmt::Debug for Namespace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SuperGlobal => f.write_str("SuperGlobal"),
            Self::RequestStack(_) => f.write_str("RequestStack"),
            Self::Callable(_) => f.write_str("Callable"),
            Self::String(s) => f.debug_tuple("String").field(s).finish(),
        }
    }
}

impl From<&str> for Namespace {
    fn from(namespace: &str) -> Self {
        Self::String(namespace.to_owned())
    }
}

/// `$superGlobalNamespaceGenerator()`.
fn super_global_namespace() -> String {
    let https = with_globals(|g| g.server.get(&Key::from("HTTPS")).cloned());
    let secure = https.is_some_and(|value| {
        value.is_truthy()
            && value
                .to_php_string()
                .is_none_or(|s| !s.as_bytes().eq_ignore_ascii_case(b"off"))
    });
    if secure { "https-" } else { "" }.to_owned()
}

/// `CsrfTokenManager`: tokens from a generator, kept in a storage under a
/// namespace, and given out randomized.
#[derive(Debug, Clone)]
pub struct CsrfTokenManager {
    generator: Arc<dyn TokenGeneratorInterface>,
    storage: Arc<dyn TokenStorageInterface>,
    namespace: Namespace,
}

impl Default for CsrfTokenManager {
    /// `new CsrfTokenManager()`.
    fn default() -> Self {
        Self::new(None, None, Namespace::SuperGlobal)
    }
}

impl CsrfTokenManager {
    /// `new CsrfTokenManager($generator, $storage, $namespace)`: an
    /// `UriSafeTokenGenerator` and a `NativeSessionTokenStorage` by
    /// default.
    pub fn new(
        generator: Option<Arc<dyn TokenGeneratorInterface>>,
        storage: Option<Arc<dyn TokenStorageInterface>>,
        namespace: Namespace,
    ) -> Self {
        Self {
            generator: generator.unwrap_or_else(|| Arc::new(UriSafeTokenGenerator::default())),
            storage: storage.unwrap_or_else(|| Arc::new(NativeSessionTokenStorage::default())),
            namespace,
        }
    }

    /// `getNamespace()`.
    fn get_namespace(&self) -> Result<String, Error> {
        Ok(match &self.namespace {
            Namespace::SuperGlobal => super_global_namespace(),
            Namespace::RequestStack(stack) => match stack.get_main_request() {
                Some(request) => {
                    if request.with_mut(symfony_http_foundation::request::Request::is_secure)? {
                        "https-".to_owned()
                    } else {
                        String::new()
                    }
                }
                None => super_global_namespace(),
            },
            Namespace::Callable(callable) => callable(),
            Namespace::String(namespace) => namespace.clone(),
        })
    }

    /// `randomize($value)`.
    fn randomize(value: &str) -> Result<String, Error> {
        let key = random_bytes(32)?;
        let value = xor(value.as_bytes(), &key);
        let hash = xxh128(&key);
        let length = 1 + usize::from(key[0]) % 32;
        Ok(format!(
            "{}.{}.{}",
            &hash[..length],
            base64_uri_safe(&key),
            base64_uri_safe(&value)
        ))
    }

    /// `derandomize($value)`.
    fn derandomize(value: &[u8]) -> Vec<u8> {
        let parts: Vec<&[u8]> = value.split(|&b| b == b'.').collect();
        if parts.len() != 3 {
            return value.to_vec();
        }
        let key = base64_uri_safe_decode(parts[1]);
        if key.is_empty() {
            return value.to_vec();
        }
        let value = base64_uri_safe_decode(parts[2]);
        xor(&value, &key)
    }
}

/// `xor($value, $key)`: `$value ^ $key` with the key repeated to the
/// value's length (PHP's `^` on strings stops at the shorter one).
fn xor(value: &[u8], key: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return Vec::new();
    }
    value
        .iter()
        .zip(key.iter().cycle())
        .map(|(v, k)| v ^ k)
        .collect()
}

impl CsrfTokenManagerInterface for CsrfTokenManager {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Csrf\\CsrfTokenManager"
    }

    fn get_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        let namespaced_id = self.get_namespace()? + token_id;
        let value = if self.storage.has_token(&namespaced_id)? {
            self.storage.get_token(&namespaced_id)?
        } else {
            let value = self.generator.generate_token()?;
            self.storage.set_token(&namespaced_id, &value)?;
            value
        };

        Ok(CsrfToken::new(token_id, Some(&Self::randomize(&value)?)))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        let namespaced_id = self.get_namespace()? + token_id;
        let value = self.generator.generate_token()?;

        self.storage.set_token(&namespaced_id, &value)?;

        Ok(CsrfToken::new(token_id, Some(&Self::randomize(&value)?)))
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error> {
        self.storage
            .remove_token(&(self.get_namespace()? + token_id))
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, Error> {
        let namespaced_id = self.get_namespace()? + token.get_id();
        if !self.storage.has_token(&namespaced_id)? {
            return Ok(false);
        }

        Ok(hash_equals(
            self.storage.get_token(&namespaced_id)?.as_bytes(),
            &Self::derandomize(token.get_value().as_bytes()),
        ))
    }
}
