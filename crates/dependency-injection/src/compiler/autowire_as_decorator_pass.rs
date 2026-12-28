//! Port of Symfony\Component\DependencyInjection\Compiler\AutowireAsDecoratorPass.php:
//! reads `#[AsDecorator]` and `#[AsTagDecorator]` attributes on
//! definitions that are autowired and don't have the
//! `container.ignore_attributes` tag.
//!
//! The attributes come from the class metadata; their arguments are the
//! constructor's (`decorates`/`tag`, `priority`, `onInvalid`, `within`,
//! `around`), by position or by name.
//!
//! Upstream: symfony/dependency-injection Compiler/AutowireAsDecoratorPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::autowire_required_properties_pass::attributes_of;
use super::before_after_sorter::targets;
use super::compiler_pass_interface::CompilerPassInterface;
use crate::attribute::{AS_DECORATOR, AS_TAG_DECORATOR, as_decorator, as_tag_decorator};
use crate::class_metadata::AttributeMetadata;
use crate::container_builder::ContainerBuilder;
use crate::container_interface::InvalidBehavior;
use crate::definition::Definition;
use crate::exception::Result;

/// `AutowireAsDecoratorPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AutowireAsDecoratorPass;

/// The `new AsDecorator(...)` / `new AsTagDecorator(...)` properties:
/// the first argument, `priority`, `onInvalid`, `within` and `around`.
struct Decoration {
    target: String,
    priority: Option<i64>,
    on_invalid: i64,
    within: Vec<String>,
    around: Vec<String>,
}

/// `setOrderConstraints($definition, $attribute, $alias)`: the
/// `container.decoration_order` tag that `DecoratorServicePass` reads.
fn set_order_constraints(definition: &Definition, attribute: &Decoration, alias: Option<&str>) {
    let mut constraints = PhpArray::new();
    for (name, targets) in [("within", &attribute.within), ("around", &attribute.around)] {
        if !targets.is_empty() {
            constraints.insert(
                name,
                Value::Array(PhpArray::list(
                    targets.iter().map(|target| Value::from(target.as_str())),
                )),
            );
        }
    }
    if !constraints.is_empty() {
        definition.clear_tag("container.decoration_order");

        if attribute.priority.is_none() {
            constraints.insert("priority", Value::Null);
        }
    }

    // decorators generated from this definition can be targeted by its id
    if let Some(alias) = alias {
        constraints.insert("alias", Value::from(alias));
    }

    if !constraints.is_empty() {
        definition.add_tag("container.decoration_order", constraints);
    }
}

fn decoration(attribute: &AttributeMetadata) -> Result<Decoration> {
    let a = as_decorator::Arguments::from_attribute(attribute)?;
    Ok(Decoration {
        target: a.decorates,
        priority: a.priority,
        on_invalid: a.on_invalid,
        within: targets(Some(&a.within)),
        around: targets(Some(&a.around)),
    })
}

fn tag_decoration(attribute: &AttributeMetadata) -> Result<Decoration> {
    let a = as_tag_decorator::Arguments::from_attribute(attribute)?;
    Ok(Decoration {
        target: a.tag,
        priority: a.priority,
        on_invalid: a.on_invalid,
        within: targets(Some(&a.within)),
        around: targets(Some(&a.around)),
    })
}

impl CompilerPassInterface for AutowireAsDecoratorPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\AutowireAsDecoratorPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let definitions: Vec<_> = container
            .get_definitions()
            .iter()
            .map(|(id, d)| (id.to_string(), d.clone()))
            .collect();
        let registry = container.class_registry();
        for (id, definition) in definitions {
            if definition.has_tag("container.ignore_attributes") || !definition.is_autowired() {
                continue;
            }
            let class = definition.class();
            let Some(reflection_class) = container.get_reflection_class(class.as_deref(), false)?
            else {
                continue;
            };

            let decorator_attributes: Vec<_> =
                attributes_of(&registry, &reflection_class.attributes, AS_DECORATOR, true)
                    .collect();
            let tag_decorator_attributes: Vec<_> = attributes_of(
                &registry,
                &reflection_class.attributes,
                AS_TAG_DECORATOR,
                true,
            )
            .collect();

            if decorator_attributes.is_empty() && tag_decorator_attributes.is_empty() {
                continue;
            }

            if decorator_attributes.len() == 1 && tag_decorator_attributes.is_empty() {
                let attribute = decoration(decorator_attributes[0])?;
                definition.set_decorated_service(
                    Some(&attribute.target),
                    None,
                    attribute.priority.unwrap_or(0),
                    invalid_behavior(attribute.on_invalid),
                )?;
                set_order_constraints(&definition, &attribute, None);
                continue;
            }

            for attribute in decorator_attributes {
                let attribute = decoration(attribute)?;

                let cloned_definition = definition.clone_object();
                cloned_definition.set_decorated_service(
                    Some(&attribute.target),
                    None,
                    attribute.priority.unwrap_or(0),
                    invalid_behavior(attribute.on_invalid),
                )?;
                set_order_constraints(&cloned_definition, &attribute, Some(&id));
                container.set_definition(
                    &format!(".decorator.{}.{id}", attribute.target),
                    cloned_definition,
                )?;
            }

            for attribute in tag_decorator_attributes {
                let attribute = tag_decoration(attribute)?;

                let cloned_definition = definition.clone_object();
                let mut tag_attributes = PhpArray::new();
                tag_attributes.insert("decorates_tag", Value::from(attribute.target.as_str()));
                tag_attributes.insert("priority", Value::Int(attribute.priority.unwrap_or(0)));

                if InvalidBehavior::Exception.as_int() != attribute.on_invalid {
                    tag_attributes.insert("on_invalid", Value::Int(attribute.on_invalid));
                }

                cloned_definition.add_resource_tag("container.tag_decorator", tag_attributes);
                set_order_constraints(&cloned_definition, &attribute, Some(&id));
                container.set_definition(
                    &format!(".tag_decorator.{}.{id}", attribute.target),
                    cloned_definition,
                )?;
            }

            container.remove_definition(&id);
        }
        Ok(())
    }
}

/// The `ContainerInterface` constant; another integer is the default.
fn invalid_behavior(value: i64) -> InvalidBehavior {
    InvalidBehavior::from_int(value).unwrap_or_default()
}
