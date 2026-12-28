//! Port of Symfony\Component\HttpKernel\DependencyInjection\FragmentRendererPass.php:
//! gives the fragment handler a service locator of the
//! `kernel.fragment_renderer` services, by alias.
//!
//! The class checks ask the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/FragmentRendererPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::{ContainerBuilder, Error, Reference, Result};

const FRAGMENT_RENDERER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\FragmentRendererInterface";

/// `class FragmentRendererPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FragmentRendererPass;

impl FragmentRendererPass {
    /// `FragmentRendererPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\FragmentRendererPass";

    /// `new FragmentRendererPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for FragmentRendererPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("fragment.handler") {
            return Ok(());
        }

        let definition = container.get_definition("fragment.handler")?;
        let mut renderers = PhpArray::new();
        let tagged = container.find_tagged_service_ids("kernel.fragment_renderer", true)?;
        for (id, tags) in tagged.iter() {
            let def = container.get_definition(id)?;
            let class = container
                .get_parameter_bag()
                .resolve_value(&def.class().map_or(Value::Null, Value::from), &[])?;
            let class_name = class
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned());

            let Some(r) = container.get_reflection_class(class_name.as_deref(), true)? else {
                return Err(Error::invalid_argument(format!(
                    "Class \"{}\" used for service \"{id}\" cannot be found.",
                    class_name.unwrap_or_default()
                )));
            };
            // `$r->isSubclassOf(FragmentRendererInterface::class)`.
            if r.name.eq_ignore_ascii_case(FRAGMENT_RENDERER_INTERFACE)
                || !container
                    .class_registry()
                    .is_a(&r.name, FRAGMENT_RENDERER_INTERFACE)
            {
                return Err(Error::invalid_argument(format!(
                    "Service \"{id}\" must implement interface \"{FRAGMENT_RENDERER_INTERFACE}\"."
                )));
            }

            for tag in tags.values() {
                let alias = tag
                    .as_array()
                    .and_then(|t| t.get(&Key::from("alias")))
                    .cloned()
                    .unwrap_or(Value::Null);
                let key = Key::from_value(&alias).unwrap_or_else(|| Key::from(""));
                renderers.insert(key, Value::from(Reference::new(id)));
            }
        }

        let locator = ServiceLocatorTagPass::register(container, &renderers, None)?;
        definition.replace_argument(0, Value::from(locator))?;
        Ok(())
    }
}
