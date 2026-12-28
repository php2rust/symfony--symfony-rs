//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\ProfilerPass.php:
//! adds the data collectors to the profiler by priority, and records
//! their templates in the `data_collector.templates` parameter.
//!
//! `is_subclass_of()` is answered by the container's class registry, and
//! `$collectorClass::getTemplate()` is the value the registry's metadata
//! gives for that static method.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/ProfilerPass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ClassRegistry, ContainerBuilder, Error, Reference, Result};

/// `TemplateAwareDataCollectorInterface::class`.
pub const TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\DataCollector\\TemplateAwareDataCollectorInterface";

/// `ProfilerPass`.
#[derive(Debug, Clone, Default)]
pub struct ProfilerPass;

impl ProfilerPass {
    /// `ProfilerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\ProfilerPass";

    /// `new ProfilerPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `is_subclass_of($class, $parent)`.
fn is_subclass_of(registry: &ClassRegistry, class: &str, parent: &str) -> bool {
    !class.eq_ignore_ascii_case(parent) && registry.is_a(class, parent)
}

/// `$class::getTemplate()`.
fn template_of(registry: &ClassRegistry, class: &str) -> Result<Value> {
    registry
        .class(class)
        .and_then(|metadata| registry.find_method(&metadata, "getTemplate"))
        .and_then(|(_, method)| method.returns)
        .ok_or_else(|| {
            Error::logic(format!(
                "Calling \"{class}::getTemplate()\" needs PHP code to run, which this build-time port does not do; the class metadata must give its return value."
            ))
        })
}

/// `$attributes[0][$name] ?? null`.
fn first_attribute(attributes: &PhpArray, name: &str) -> Option<Value> {
    attributes
        .get(&Key::Int(0))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::from(name)))
        .filter(|v| !v.is_null())
        .cloned()
}

impl CompilerPassInterface for ProfilerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("profiler") {
            return Ok(());
        }

        let definition = container.get_definition("profiler")?;
        let registry = container.class_registry();

        // `SplPriorityQueue` with `[$priority, --$order]`: by priority, then
        // in the order the collectors were found.
        let mut collectors: Vec<(Value, String, Value)> = Vec::new();
        for (id, attributes) in container
            .find_tagged_service_ids("data_collector", true)?
            .iter()
        {
            let priority = first_attribute(attributes, "priority").unwrap_or(Value::Int(0));
            let mut template = Value::Null;

            let collector_class = container.find_definition(id)?.class();
            let template_attribute = first_attribute(attributes, "template");
            let template_aware = collector_class.as_deref().is_some_and(|class| {
                is_subclass_of(&registry, class, TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE)
            });
            if template_attribute.is_some() || template_aware {
                let id_for_template = first_attribute(attributes, "id")
                    .or_else(|| collector_class.as_deref().map(Value::from))
                    .unwrap_or(Value::Null);
                if !id_for_template.is_truthy() {
                    return Err(Error::invalid_argument(format!(
                        "Data collector service \"{id}\" must have an id attribute in order to specify a template."
                    )));
                }
                let template_name = match template_attribute {
                    Some(t) => t,
                    None => template_of(&registry, collector_class.as_deref().unwrap_or(""))?,
                };
                template = Value::Array(PhpArray::list([id_for_template, template_name]));
            }

            collectors.push((priority, id.to_string(), template));
        }
        // A stable sort keeps equal priorities in insertion order.
        collectors.sort_by(|a, b| php2rs_compatibility_tools::value::ops::compare(&b.0, &a.0));

        let mut templates = PhpArray::new();
        for (_, id, template) in collectors {
            definition.add_method_call(
                "add",
                PhpArray::list([Value::from(Reference::new(id.as_str()))]),
                false,
            )?;
            templates.insert(Key::from(id.as_str()), template);
        }

        container.set_parameter("data_collector.templates", Value::Array(templates))
    }
}
