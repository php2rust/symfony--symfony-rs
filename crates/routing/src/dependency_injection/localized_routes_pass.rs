//! Port of
//! Symfony\Component\Routing\DependencyInjection\LocalizedRoutesPass.php:
//! the `_locale` requirement that the enabled locales give to all routes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing DependencyInjection/LocalizedRoutesPass.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

/// `LocalizedRoutesPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalizedRoutesPass;

impl LocalizedRoutesPass {
    /// `LocalizedRoutesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Routing\\DependencyInjection\\LocalizedRoutesPass";

    /// `new LocalizedRoutesPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `implode('|', array_map('preg_quote', $locales))`.
fn alternatives(locales: &Value) -> PhpString {
    let mut joined = Vec::new();
    for locale in locales.as_array().into_iter().flat_map(PhpArray::values) {
        if !joined.is_empty() {
            joined.push(b'|');
        }
        let locale = locale.to_php_string().unwrap_or_default();
        joined.extend_from_slice(&php2rs_compatibility_tools::regex::preg_quote(
            locale.as_bytes(),
            None,
        ));
    }
    PhpString::from(joined)
}

impl CompilerPassInterface for LocalizedRoutesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("routing.loader")
            || !container.has_parameter("kernel.enabled_locales")
        {
            return Ok(());
        }

        let enabled_locales = container.get_parameter("kernel.enabled_locales")?;
        if !enabled_locales.is_truthy() {
            return Ok(());
        }

        let mut used_envs = Vec::new();
        container.resolve_env_placeholders(
            enabled_locales.clone(),
            &EnvFormat::Placeholder,
            Some(&mut used_envs),
        )?;

        let locales = if used_envs.is_empty() {
            Value::String(alternatives(&enabled_locales))
        } else {
            let quoted = Definition::new(Some("array"), PhpArray::new());
            quoted
                .set_factory("array_map")
                .set_arguments(php_array!["preg_quote", enabled_locales]);
            let joined = Definition::new(Some("string"), PhpArray::new());
            joined
                .set_factory("implode")
                .set_arguments(php_array!["|", quoted]);
            joined.into()
        };

        container
            .get_definition("routing.loader")?
            .replace_argument(2, php_array!["_locale" => locales])?;
        Ok(())
    }
}
