//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\AddSessionDomainConstraintPass.php:
//! gives `security.http_utils` the domain patterns that redirections
//! must match, from the session cookie options.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/AddSessionDomainConstraintPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::pass;
use crate::dependency_injection::security_extension::{get, string};

pass!(
    /// `class AddSessionDomainConstraintPass implements CompilerPassInterface`.
    AddSessionDomainConstraintPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\AddSessionDomainConstraintPass"
);

/// PHP's `empty()` of a value.
fn empty(v: &Value) -> bool {
    !v.is_truthy()
}

impl CompilerPassInterface for AddSessionDomainConstraintPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("security.http_utils") {
            return Ok(());
        }

        // Without sessions, fall back to restricting redirections to the current host
        let session_options = if container.has_parameter("session.storage.options") {
            container
                .get_parameter("session.storage.options")?
                .as_array()
                .cloned()
                .unwrap_or_default()
        } else {
            PhpArray::new()
        };
        let cookie_domain = get(&session_options, "cookie_domain");
        let mut domain_regexp = if empty(cookie_domain) {
            "%%s".to_owned()
        } else {
            let domain = string(cookie_domain);
            // `sprintf('(?:%%%%s|(?:.+\.)?%s)', ...)`: `%%%%` is `%%`.
            format!(
                "(?:%%s|(?:.+\\.)?{})",
                String::from_utf8_lossy(&php2rs_compatibility_tools::regex::preg_quote(
                    domain.trim_matches('.').as_bytes(),
                    None
                ))
            )
        };

        let cookie_secure = get(&session_options, "cookie_secure");
        let secure_domain_regexp = if matches!(cookie_secure, Value::String(s) if s.as_bytes() == b"auto")
        {
            let secure = format!("{{^https://{domain_regexp}$}}i");
            domain_regexp = format!("https?://{domain_regexp}");
            Value::from(secure)
        } else {
            let scheme = if empty(cookie_secure) {
                "https?://"
            } else {
                "https://"
            };
            domain_regexp = format!("{scheme}{domain_regexp}");
            Value::Null
        };

        container
            .get_definition("security.http_utils")?
            .add_argument(Value::from(format!("{{^{domain_regexp}$}}i")))
            .add_argument(secure_domain_regexp);
        Ok(())
    }
}
