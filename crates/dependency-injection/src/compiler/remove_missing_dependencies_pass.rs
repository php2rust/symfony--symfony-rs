//! Port of Symfony\Component\DependencyInjection\Compiler\RemoveMissingDependenciesPass.php:
//! removes the services tagged `container.remove_if_missing` whose
//! conditions are not met.
//!
//! A condition names a service, a class, or a package with one of its
//! classes. All the attributes of a tag must hold, and all the tags of a
//! service; a `service` attribute with a list holds when one of them is
//! there. A removal can make another condition false, so the container is
//! read again until nothing changes. `class_exists()` reads the class
//! registry.
//!
//! Upstream: symfony/dependency-injection Compiler/RemoveMissingDependenciesPass.php

use std::collections::HashSet;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::compiler_pass_interface::CompilerPassInterface;
use crate::container_builder::ContainerBuilder;
use crate::exception::{Error, Result};

const TAG_NAME: &str = "container.remove_if_missing";

const ATTRIBUTES: [&str; 4] = ["service", "class", "package", "parent_packages"];

/// `RemoveMissingDependenciesPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

fn isset<'a>(tag: &'a PhpArray, name: &str) -> Option<&'a Value> {
    tag.get(&Key::from(name)).filter(|v| !v.is_null())
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `(array) $value` of strings.
fn list(value: &Value) -> Vec<String> {
    match value {
        Value::Array(values) => values.values().map(text).collect(),
        other => vec![text(other)],
    }
}

/// `validate($id, $tag)`.
fn validate(id: &str, tag: &PhpArray) -> Result<()> {
    for (key, _) in tag.iter() {
        let key = String::from_utf8_lossy(&key.bytes()).into_owned();
        if !ATTRIBUTES.contains(&key.as_str()) {
            return Err(Error::invalid_argument(format!(
                "Invalid \"{TAG_NAME}\" tag for service \"{id}\": unknown attribute \"{key}\", expected one of \"{}\".",
                ATTRIBUTES.join("\", \"")
            )));
        }
    }

    if isset(tag, "service").is_none() && isset(tag, "class").is_none() {
        return Err(Error::invalid_argument(format!(
            "Invalid \"{TAG_NAME}\" tag for service \"{id}\": at least one of the \"service\" or \"class\" attributes is required."
        )));
    }

    if isset(tag, "class").is_none()
        && (isset(tag, "package").is_some() || isset(tag, "parent_packages").is_some())
    {
        return Err(Error::invalid_argument(format!(
            "Invalid \"{TAG_NAME}\" tag for service \"{id}\": the \"package\" and \"parent_packages\" attributes require the \"class\" one."
        )));
    }
    Ok(())
}

/// `holds($container, $tag)`.
fn holds(container: &ContainerBuilder, tag: &PhpArray) -> Result<bool> {
    if let Some(services) = isset(tag, "service") {
        let mut found = false;
        for service in list(services) {
            found = has(container, service)?;
            if found {
                break;
            }
        }
        if !found {
            return Ok(false);
        }
    }

    let Some(class) = isset(tag, "class").map(text) else {
        return Ok(true);
    };

    let Some(package) = isset(tag, "package").map(text) else {
        return Ok(container.class_registry().class(&class).is_some());
    };

    let parent_packages = isset(tag, "parent_packages").map_or_default(list);
    let parent_packages: Vec<&str> = parent_packages.iter().map(String::as_str).collect();

    Ok(container.will_be_available(&package, &class, &parent_packages))
}

/// `has($container, $id)`: the aliases are followed here, because the
/// container has an alias whose target is gone.
fn has(container: &ContainerBuilder, mut id: String) -> Result<bool> {
    let mut seen = HashSet::new();

    while container.has_alias(&id) {
        let target = container.get_alias(&id)?.id();
        if !seen.insert(id) {
            return Ok(false);
        }
        id = target;
    }

    Ok(container.has_definition(&id))
}

/// `reason($tag)`.
fn reason(tag: &PhpArray) -> String {
    if let Some(services) = isset(tag, "service") {
        let services = list(services);
        let names = services.join("\", \"");
        return if services.len() > 1 {
            format!("none of the services \"{names}\" is there")
        } else {
            format!("service \"{names}\" is missing")
        };
    }

    if let Some(package) = isset(tag, "package") {
        return format!("package \"{}\" is missing", text(package));
    }

    format!(
        "class \"{}\" is missing",
        isset(tag, "class").map_or_default(text)
    )
}

impl RemoveMissingDependenciesPass {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Compiler\\RemoveMissingDependenciesPass";

    /// `remove($container, $id, $reason)`: the definition, and what
    /// aliases it.
    fn remove(container: &mut ContainerBuilder, id: &str, reason: &str) -> Result<()> {
        container.remove_definition(id);
        container.log(
            Self::CLASS,
            &format!("Removed service \"{id}\"; reason: {reason}."),
        )?;

        let aliases: Vec<String> = container
            .get_aliases()
            .iter()
            .filter(|(_, target)| target.id() == id)
            .map(|(alias, _)| alias.to_string())
            .collect();
        for alias in aliases {
            Self::remove(container, &alias, &format!("it aliases \"{id}\""))?;
        }

        container.remove_alias(id);
        Ok(())
    }
}

impl CompilerPassInterface for RemoveMissingDependenciesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let tagged: Vec<(String, Vec<PhpArray>)> = container
            .find_tagged_service_ids(TAG_NAME, false)?
            .iter()
            .map(|(id, tags)| {
                (
                    id.to_string(),
                    tags.values()
                        .map(|t| t.as_array().cloned().unwrap_or_default())
                        .collect(),
                )
            })
            .collect();

        for (id, tags) in &tagged {
            for tag in tags {
                validate(id, tag)?;
            }
        }

        loop {
            let mut removed = false;

            for (id, tags) in &tagged {
                if !container.has_definition(id) {
                    continue;
                }

                for tag in tags {
                    if holds(container, tag)? {
                        continue;
                    }

                    Self::remove(container, id, &reason(tag))?;
                    removed = true;

                    break;
                }
            }

            if !removed {
                return Ok(());
            }
        }
    }
}
