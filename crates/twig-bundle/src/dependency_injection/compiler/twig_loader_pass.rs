//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Compiler\TwigLoaderPass.php:
//! points `twig.loader` at the only `twig.loader` service, or at the
//! chain loader with all of them by priority.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Compiler/TwigLoaderPass.php

use std::collections::BTreeMap;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Reference, Result};

/// `class TwigLoaderPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Default)]
pub struct TwigLoaderPass;

impl TwigLoaderPass {
    /// `TwigLoaderPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Compiler\\TwigLoaderPass";

    /// `new TwigLoaderPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for TwigLoaderPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("twig") {
            return Ok(());
        }

        // `$prioritizedLoaders[$priority][] = $id`, by the priority's key.
        let mut prioritized_loaders: Vec<(Key, Vec<String>)> = Vec::new();
        let mut found = 0;
        let mut last = String::new();

        let tagged = container.find_tagged_service_ids("twig.loader", true)?;
        for (id, attributes) in tagged.iter() {
            let priority = attributes
                .get(&Key::Int(0))
                .and_then(Value::as_array)
                .and_then(|a| a.get(&Key::from("priority")))
                .cloned()
                .filter(|p| !p.is_null())
                .unwrap_or(Value::Int(0));
            let key = Key::from_value(&priority).ok_or_else(|| {
                Error::new(
                    symfony_dependency_injection::ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "Cannot access offset of type {} on array",
                        symfony_config::php::error_type_name(&priority)
                    ),
                )
            })?;
            match prioritized_loaders.iter_mut().find(|(k, _)| *k == key) {
                Some((_, ids)) => ids.push(id.to_string()),
                None => prioritized_loaders.push((key, vec![id.to_string()])),
            }
            found += 1;
            last = id.to_string();
        }

        if found == 0 {
            return Err(Error::logic(
                "No twig loaders found. You need to tag at least one loader with \"twig.loader\".",
            ));
        }

        if found == 1 {
            container.set_alias("twig.loader", last.as_str())?;
        } else {
            let chain_loader = container.get_definition("twig.loader.chain")?;
            // krsort($prioritizedLoaders)
            let sorted: BTreeMap<SortKey, Vec<String>> = prioritized_loaders
                .into_iter()
                .map(|(k, ids)| (SortKey(k), ids))
                .collect();

            for loaders in sorted.into_values().rev() {
                for loader in loaders {
                    chain_loader.add_method_call(
                        "addLoader",
                        PhpArray::list([Value::from(Reference::new(loader))]),
                        false,
                    )?;
                }
            }

            container.set_alias("twig.loader", "twig.loader.chain")?;
        }
        Ok(())
    }
}

/// An array key ordered as `ksort()` orders keys.
#[derive(Debug, PartialEq, Eq)]
struct SortKey(Key);

impl PartialOrd for SortKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SortKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        php2rs_compatibility_tools::value::array::compare_keys(&self.0, &other.0)
    }
}
