//! Port of Symfony\Component\DependencyInjection\Compiler\RegisterAsCallableAttributesPass.php:
//! records the `#[AsCallable]` attributes as the
//! `container.callable_service` tag, on the autoconfigured definitions
//! without the `container.ignore_attributes` tag.
//!
//! An abstract method is recorded as an autoconfiguration rule, so that
//! it reaches each service that implements it. A method that a class
//! declares is tagged directly, so that a subclass that overrides it
//! without the attribute gets nothing.
//!
//! Upstream: symfony/dependency-injection Compiler/RegisterAsCallableAttributesPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::autowire_required_methods_pass::class_methods;
use super::autowire_required_properties_pass::attributes_of;
use super::compiler_pass_interface::CompilerPassInterface;
use super::register_callable_services_pass::RegisterCallableServicesPass;
use crate::attribute::{AS_CALLABLE, new_instance_in, property};
use crate::container_builder::ContainerBuilder;
use crate::definition::Definition;
use crate::exception::{Error, Result};

/// `RegisterAsCallableAttributesPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterAsCallableAttributesPass;

impl CompilerPassInterface for RegisterAsCallableAttributesPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\RegisterAsCallableAttributesPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let registry = container.class_registry();
        let definitions: Vec<Definition> = container.get_definitions().values().cloned().collect();
        for definition in definitions {
            if !definition.is_autoconfigured() || definition.has_tag("container.ignore_attributes")
            {
                continue;
            }

            let class = definition.class();
            let Some(r) = container.get_reflection_class(class.as_deref(), false)? else {
                continue;
            };

            for (declared_by, method) in class_methods(&registry, &r) {
                if method.name.eq_ignore_ascii_case("__construct")
                    || method.name.eq_ignore_ascii_case("__destruct")
                {
                    continue;
                }

                let Some(attribute) =
                    attributes_of(&registry, &method.attributes, AS_CALLABLE, true).next()
                else {
                    continue;
                };

                if !method.is_public() {
                    return Err(Error::invalid_argument(format!(
                        "The \"#[AsCallable]\" attribute cannot be used on the non-public method \"{}::{}()\".",
                        r.name, method.name
                    )));
                }

                let is_abstract = method.is_abstract
                    || registry
                        .class(&declared_by)
                        .is_some_and(|c| c.is_interface());
                if is_abstract || declared_by != r.name {
                    let attribute = new_instance_in(&registry, attribute)?;

                    if !property(&attribute, "id").is_null()
                        || !property(&attribute, "target").is_null()
                    {
                        let (kind, how) = if is_abstract {
                            ("abstract", "implementing")
                        } else {
                            ("inherited", "inheriting")
                        };
                        return Err(Error::invalid_argument(format!(
                            "The \"id\" and \"target\" options of \"#[AsCallable]\" cannot be used on the {kind} method \"{declared_by}::{}()\": every service {how} it would claim them.",
                            method.name
                        )));
                    }
                }

                let mut tag = PhpArray::new();
                tag.insert("method", Value::from(method.name.as_str()));
                tag.insert("declared_by", Value::from(declared_by.as_str()));
                if is_abstract {
                    tag.insert("inherited", Value::Bool(true));
                    container
                        .register_for_autoconfiguration(&r.name)
                        .add_tag(RegisterCallableServicesPass::TAG, tag);
                } else if !definition.is_abstract() {
                    definition.add_tag(RegisterCallableServicesPass::TAG, tag);
                }
            }
        }
        Ok(())
    }
}
