//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Compiler\SafeClassPass.php:
//! marks the classes tagged `twig.safe_class` safe for their escaping
//! strategies on the escaper runtime.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Compiler/SafeClassPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};

const BUILTIN_STRATEGIES: &[&str] = &[
    "html",
    "js",
    "css",
    "url",
    "html_attr",
    "html_attr_relaxed",
    "all",
];

/// `final class SafeClassPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Default)]
pub struct SafeClassPass;

impl SafeClassPass {
    /// `SafeClassPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Compiler\\SafeClassPass";

    /// `new SafeClassPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for SafeClassPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("twig.runtime.escaper") {
            return Ok(());
        }

        let definition = container.get_definition("twig.runtime.escaper")?;

        let tagged = container.find_tagged_resource_ids("twig.safe_class", true)?;
        for (id, tags) in tagged.iter() {
            let class = container
                .get_definition(id)?
                .class()
                .map_or(Value::Null, Value::from);
            for tag in tags.values() {
                let tag = tag.as_array().cloned().unwrap_or_default();
                definition.add_method_call(
                    "addSafeClass",
                    PhpArray::list([class.clone(), Value::Array(normalize_strategies(&tag, id)?)]),
                    false,
                )?;
            }
        }
        Ok(())
    }
}

/// `normalizeStrategies($tag, $id)`: the tag's `strategy` as a list of
/// built-in or custom strategy names.
fn normalize_strategies(tag: &PhpArray, id: &str) -> Result<PhpArray> {
    let strategies = match tag.get(&Key::from("strategy")) {
        Some(strategy @ Value::String(_)) => PhpArray::list([strategy.clone()]),
        Some(Value::Array(strategies))
            if strategies.values().all(|s| matches!(s, Value::String(_))) =>
        {
            if strategies.is_empty() {
                return Err(Error::invalid_argument(format!(
                    "The \"strategy\" attribute of the \"twig.safe_class\" tag on \"{id}\" must not be empty; use \"all\" to mark the class safe for every strategy."
                )));
            }
            strategies.clone()
        }
        _ => {
            return Err(Error::invalid_argument(format!(
                "The \"strategy\" attribute of the \"twig.safe_class\" tag on \"{id}\" must be a string or a list of strings."
            )));
        }
    };

    for strategy in strategies.values() {
        let Value::String(strategy) = strategy else {
            continue;
        };
        let bytes = strategy.as_bytes();
        if BUILTIN_STRATEGIES.iter().any(|s| s.as_bytes() == bytes) {
            continue;
        }
        if !is_strategy_name(bytes) {
            return Err(Error::invalid_argument(format!(
                "The \"strategy\" attribute of the \"twig.safe_class\" tag on \"{id}\" contains the invalid strategy \"{}\"; expected one of \"{}\" or a custom name matching \"[a-z][a-z0-9_]*\".",
                strategy.to_string_lossy(),
                BUILTIN_STRATEGIES.join("\", \"")
            )));
        }
    }

    Ok(strategies)
}

/// `preg_match('/^[a-z][a-z0-9_]*$/D', $strategy)`.
fn is_strategy_name(name: &[u8]) -> bool {
    match name.split_first() {
        Some((first, rest)) => {
            first.is_ascii_lowercase()
                && rest
                    .iter()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
        }
        None => false,
    }
}
