//! Port of Symfony\Component\DependencyInjection\Compiler\ResolveLazyProxyPass.php:
//! gives each [`LazyProxyArgument`] the lazy service that implements it.
//!
//! Upstream: symfony/dependency-injection Compiler/ResolveLazyProxyPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_recursive_pass::{
    AbstractRecursivePass, RecursivePassState, recursive_process,
};
use super::compiler_pass_interface::CompilerPassInterface;
use crate::argument::LazyProxyArgument;
use crate::container_builder::ContainerBuilder;
use crate::container_interface::InvalidBehavior;
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::reference::Reference;

/// `ResolveLazyProxyPass`.
#[derive(Debug, Clone)]
pub struct ResolveLazyProxyPass {
    state: RecursivePassState,
}

impl Default for ResolveLazyProxyPass {
    fn default() -> Self {
        Self::new()
    }
}

impl ResolveLazyProxyPass {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Compiler\\ResolveLazyProxyPass";

    pub fn new() -> Self {
        let mut state = RecursivePassState::default();
        state.skip_scalars = true;
        Self { state }
    }

    /// `createProxyDefinition($container, $reference, $interfaces,
    /// $currentId)`: the lazy service that replaces `reference`, or `None`
    /// when the reference is used as is.
    pub fn create_proxy_definition(
        container: &mut ContainerBuilder,
        reference: &Reference,
        interfaces: &PhpArray,
        current_id: Option<&str>,
    ) -> Result<Option<Definition>> {
        let id = reference.id();
        let has_service = container.has(id);

        if !has_service && reference.invalid_behavior() != InvalidBehavior::Exception {
            return Ok(None);
        }

        let type_ = if let Some(type_) = reference.type_() {
            type_.to_string()
        } else if !has_service {
            return Err(Error::service_not_found(
                id.to_string(),
                current_id.map(str::to_string),
                Vec::new(),
                None,
            ));
        } else if let Some(class) = container
            .find_definition(id)?
            .class()
            .filter(|c| !c.is_empty() && c != "0")
        {
            class
        } else {
            return Err(Error::invalid_argument(format!(
                "Cannot create a lazy proxy for service \"{id}\" because it has no class; configure the interface(s) that should be proxied instead."
            )));
        };

        let interfaces: Vec<Value> = if interfaces.is_empty() {
            if type_.contains('|') {
                return Err(Error::runtime(format!(
                    "Cannot lazily proxy union type \"{type_}\" for service \"{}\"; configure the interface(s) that should be proxied instead.",
                    current_id.unwrap_or_default()
                )));
            }
            if type_.contains('&') {
                type_
                    .trim_matches(['(', ')'])
                    .split('&')
                    .map(Value::from)
                    .collect()
            } else {
                Vec::new()
            }
        } else {
            interfaces.values().cloned().collect()
        };

        if interfaces.is_empty() && has_service && container.find_definition(id)?.is_lazy() {
            return Ok(None);
        }

        let proxy_type = if interfaces.is_empty() {
            resolve_proxy_type(container, &type_, id)?
        } else {
            type_
        };
        let definition = Definition::new(
            Some(&proxy_type),
            PhpArray::list([Value::Array(PhpArray::list([Value::from(
                reference.clone(),
            )]))]),
        );
        definition
            .set_factory(Value::from("current"))
            .set_lazy(true);

        if !interfaces.is_empty() {
            if container
                .get_reflection_class(Some(&proxy_type), false)?
                .is_none()
            {
                definition.set_class(Some("object"));
            }
            for interface in interfaces {
                let mut tag = PhpArray::new();
                tag.insert("interface", interface);
                definition.add_tag("proxy", tag);
            }
        }

        Ok(Some(definition))
    }
}

/// `resolveProxyType($container, $originalType, $serviceId)`: the class
/// that is proxied.
fn resolve_proxy_type(
    container: &mut ContainerBuilder,
    original_type: &str,
    service_id: &str,
) -> Result<String> {
    if !container.has(service_id) {
        return Ok(original_type.to_string());
    }
    let class = container.find_definition(service_id)?.class();
    let resolved = container
        .get_parameter_bag()
        .resolve_value(&class.map_or(Value::Null, Value::from), &[])?;
    let resolved = match &resolved {
        Value::String(s) if resolved.is_truthy() => s.to_string_lossy().into_owned(),
        _ => return Ok(original_type.to_string()),
    };
    if container
        .get_reflection_class(Some(&resolved), false)?
        .is_none()
    {
        return Ok(original_type.to_string());
    }
    Ok(resolved)
}

impl CompilerPassInterface for ResolveLazyProxyPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        recursive_process(self, container)
    }
}

impl AbstractRecursivePass for ResolveLazyProxyPass {
    fn state(&mut self) -> &mut RecursivePassState {
        &mut self.state
    }

    fn process_value(
        &mut self,
        container: &mut ContainerBuilder,
        value: Value,
        is_root: bool,
    ) -> Result<Value> {
        let Some(argument) = LazyProxyArgument::from_value(&value) else {
            return self.parent_process_value(container, value, is_root);
        };

        let reference = argument.service();
        let interfaces = argument.interfaces();
        let current_id = self.state.current_id.clone();
        let Some(definition) = Self::create_proxy_definition(
            container,
            &reference,
            &interfaces,
            current_id.as_deref(),
        )?
        else {
            return Ok(Value::from(reference));
        };

        let mut id = reference.id().to_string();
        let proxy_tag = definition.tag("proxy");
        if definition.class().as_deref() != Some(id.as_str()) || !proxy_tag.is_empty() {
            let hashed = ContainerBuilder::hash(&Value::Array(PhpArray::list([
                definition.class().map_or(Value::Null, Value::from),
                Value::Array(proxy_tag),
            ])));
            id = format!("{id}.{hashed}");
        }
        let id = format!(".lazy.{id}");
        container.set_definition(&id, definition)?;

        argument.set_values(&PhpArray::list([
            Value::from(reference),
            Value::Array(interfaces),
            Value::from(Reference::new(id)),
        ]))?;

        Ok(value)
    }
}
