//! Port of Symfony\Component\DependencyInjection\Compiler\RegisterCallableServicesPass.php:
//! makes a service of each method that the `container.callable_service`
//! tag names (see [`super::RegisterAsCallableAttributesPass`]), then
//! removes the tag.
//!
//! Upstream: symfony/dependency-injection Compiler/RegisterCallableServicesPass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::autowire_required_methods_pass::class_methods;
use super::autowire_required_properties_pass::attributes_of;
use super::compiler_pass_interface::CompilerPassInterface;
use super::lazy_tag_attributes_trait::{is_lazy_tag_attributes, resolve_tag_attributes};
use super::resolve_bindings_pass::parsed_name;
use crate::attribute::{AS_CALLABLE, new_instance_in, property, string_of};
use crate::class_metadata::ClassMetadata;
use crate::closure::Closure;
use crate::container_builder::ContainerBuilder;
use crate::exception::{Error, Result};
use crate::id_map::IdMap;
use crate::reference::Reference;

/// `RegisterCallableServicesPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterCallableServicesPass;

impl RegisterCallableServicesPass {
    /// `RegisterCallableServicesPass::TAG`.
    pub const TAG: &'static str = "container.callable_service";
}

/// `declaringClasses($tags)`: for each attributed method of a service, the
/// type whose attribute applies. What the class declares on the method
/// wins over the rules, and the first rule wins over the others.
fn declaring_classes(tags: &PhpArray) -> IdMap<String> {
    let text = |tag: &PhpArray, name: &str| {
        tag.get(&Key::from(name))
            .and_then(string_of)
            .unwrap_or_default()
    };
    let tags: Vec<PhpArray> = tags
        .values()
        .map(|t| t.as_array().cloned().unwrap_or_default())
        .collect();
    let mut declared = IdMap::new();
    for tag in &tags {
        if !tag
            .get(&Key::from("inherited"))
            .is_some_and(Value::is_truthy)
        {
            declared.insert(text(tag, "method"), text(tag, "declared_by"));
        }
    }
    // Only the methods the class doesn't declare itself are left to the types it inherits from
    for tag in &tags {
        declared.get_or_insert_with(&text(tag, "method"), || text(tag, "declared_by"));
    }
    declared
}

impl CompilerPassInterface for RegisterCallableServicesPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\RegisterCallableServicesPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let registry = container.class_registry();
        let tagged = container.find_tagged_service_ids(Self::TAG, false)?;
        for (id, tags) in tagged.iter() {
            let definition = container.get_definition(id)?;
            definition.clear_tag(Self::TAG);

            if definition.is_abstract() {
                continue;
            }
            let class = definition.class();
            let Some(class) = container.get_reflection_class(class.as_deref(), false)? else {
                continue;
            };

            for (method, declared_by) in declaring_classes(tags).iter() {
                let Some((_, own)) = registry.find_method(&class, method) else {
                    continue;
                };
                let declared = container
                    .get_reflection_class(Some(declared_by), false)?
                    .and_then(|r| registry.find_method(&r, method));
                let Some((_, declared)) = declared else {
                    continue;
                };

                if let Some(attribute) =
                    attributes_of(&registry, &declared.attributes, AS_CALLABLE, true).next()
                {
                    let attribute = new_instance_in(&registry, attribute)?;
                    register(container, id, &class, method, own.is_static, &attribute)?;
                }
            }
        }
        Ok(())
    }
}

/// `register($container, $serviceId, $class, $method, $static, $attribute)`.
fn register(
    container: &mut ContainerBuilder,
    service_id: &str,
    class: &ClassMetadata,
    method: &str,
    is_static: bool,
    attribute: &Value,
) -> Result<()> {
    let name = &class.name;
    let id =
        string_of(&property(attribute, "id")).unwrap_or_else(|| format!("{service_id}::{method}"));

    if container.has(&id) {
        return Err(Error::invalid_argument(format!(
            "Cannot register the service \"{id}\" declared by \"#[AsCallable]\" on \"{name}::{method}()\" because a service with that id already exists."
        )));
    }

    let tags = property(attribute, "tags")
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !tags.is_list() {
        return Err(Error::invalid_argument(format!(
            "The \"tags\" of \"#[AsCallable]\" on \"{name}::{method}()\" must be a list of tags, as everywhere else tags are declared, not a map keyed by tag name."
        )));
    }

    let lazy = property(attribute, "lazy");
    let interface = string_of(&lazy);
    if let Some(interface) = &interface {
        let registry = container.class_registry();
        let is_callable = container
            .get_reflection_class(Some(interface), false)?
            .is_some_and(|r| r.is_interface() && class_methods(&registry, &r).len() == 1);
        if !is_callable {
            return Err(Error::invalid_argument(format!(
                "The \"lazy\" option of \"#[AsCallable]\" on \"{name}::{method}()\" must be a boolean or an interface that has exactly one method, \"{interface}\" given."
            )));
        }
    }

    let target = if is_static {
        Value::from(name.as_str())
    } else {
        Value::from(Reference::new(service_id))
    };
    let service_class = interface.as_deref().unwrap_or("Closure");
    let service = container.register(&id, Some(service_class))?;
    service
        .set_factory(Value::Array(PhpArray::list([
            Value::from("Closure"),
            Value::from("fromCallable"),
        ])))
        .set_arguments(PhpArray::list([Value::Array(PhpArray::list([
            target,
            Value::from(method),
        ]))]))
        .set_lazy(interface.is_some() || lazy.is_truthy() && !is_static);

    if let Some(target) = string_of(&property(attribute, "target")) {
        let alias = format!("{service_class} ${}", parsed_name(&target));

        if container.has_alias(&alias) {
            return Err(Error::invalid_argument(format!(
                "Cannot bind the target \"{target}\" declared by \"#[AsCallable]\" on \"{name}::{method}()\" because the \"{alias}\" alias already exists."
            )));
        }

        container.register_alias_for_argument(&id, service_class, Some(&target), None)?;
    }

    for tag in tags.values() {
        let (tag, attributes) = resolve_tag(container, tag, name, method)?;
        service.add_tag(&tag, attributes);
    }
    Ok(())
}

/// `resolveTag($tag, $class, $method)`: the name and the attributes of a
/// tag, in the shapes that the YAML format takes; the attributes may be
/// computed from the class.
fn resolve_tag(
    container: &ContainerBuilder,
    tag: &Value,
    class: &str,
    method: &str,
) -> Result<(String, PhpArray)> {
    let mut tag = match tag {
        Value::Array(tag) => tag.clone(),
        name => {
            let mut tag = PhpArray::new();
            tag.insert("name", name.clone());
            tag
        }
    };

    // Mirrors ContentLoaderTrait::parseDefinition(), except that a closure is also a valid attribute-set here, where it cannot be expressed in YAML
    let single = match tag.iter().next() {
        Some((name, Value::Array(attributes))) if tag.len() == 1 => {
            Some((name.to_value(), attributes.clone()))
        }
        Some((name, closure)) if tag.len() == 1 && Closure::from_value(closure).is_some() => {
            Some((name.to_value(), PhpArray::list([closure.clone()])))
        }
        _ => None,
    };
    let (name, mut attributes) = if let Some(single) = single {
        single
    } else {
        let Some(name) = tag
            .get(&Key::from("name"))
            .filter(|v| !v.is_null())
            .cloned()
        else {
            return Err(Error::invalid_argument(format!(
                "A tag declared by \"#[AsCallable]\" on \"{class}::{method}()\" is missing a \"name\" key."
            )));
        };
        tag.remove(&Key::from("name"));
        (name, tag)
    };

    let Some(name) = string_of(&name).filter(|n| !n.is_empty()) else {
        return Err(Error::invalid_argument(format!(
            "The tag name declared by \"#[AsCallable]\" on \"{class}::{method}()\" must be a non-empty string."
        )));
    };

    let creator = container.creator();
    if is_lazy_tag_attributes(creator.class_registry(), &attributes) {
        attributes = resolve_tag_attributes(
            &creator,
            &attributes,
            class,
            &name,
            &format!("{class}::{method}()"),
        )?;
    }

    assert_scalar_attributes(&attributes, &name, class, method, &[])?;

    Ok((name, attributes))
}

/// `assertScalarAttributes($attributes, $tag, $class, $method, $path)`.
fn assert_scalar_attributes(
    attributes: &PhpArray,
    tag: &str,
    class: &str,
    method: &str,
    path: &[String],
) -> Result<()> {
    for (key, value) in attributes.iter() {
        let mut full = path.to_vec();
        full.push(String::from_utf8_lossy(&key.bytes()).into_owned());
        match value {
            Value::Array(value) => assert_scalar_attributes(value, tag, class, method, &full)?,
            Value::Object(_) | Value::Resource(_) => {
                let hint = if Closure::from_value(value).is_some() {
                    ". A closure computing the attributes replaces the whole attribute-set, it cannot be nested inside it"
                } else {
                    ""
                };
                return Err(Error::invalid_argument(format!(
                    "The \"{}\" attribute of the \"{tag}\" tag declared by \"#[AsCallable]\" on \"{class}::{method}()\" must be of a scalar type, \"{}\" given{hint}.",
                    full.join("."),
                    value.debug_type()
                )));
            }
            _ => {}
        }
    }
    Ok(())
}
