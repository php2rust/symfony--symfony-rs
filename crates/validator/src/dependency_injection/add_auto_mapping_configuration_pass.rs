//! Port of Symfony\Component\Validator\DependencyInjection\AddAutoMappingConfigurationPass.php:
//! injects the auto-mapping configuration as the last argument of the
//! loaders tagged `validator.auto_mapper`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator DependencyInjection/AddAutoMappingConfigurationPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class AddAutoMappingConfigurationPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddAutoMappingConfigurationPass;

impl AddAutoMappingConfigurationPass {
    /// `AddAutoMappingConfigurationPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\DependencyInjection\\AddAutoMappingConfigurationPass";

    /// `new AddAutoMappingConfigurationPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for AddAutoMappingConfigurationPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter("validator.auto_mapping")
            || !container.has_definition("validator.builder")
        {
            return Ok(());
        }

        let config = container.get_parameter("validator.auto_mapping")?;

        let mut global_namespaces = Vec::new();
        let mut services_to_namespaces: Vec<(String, Vec<String>)> = Vec::new();
        for (namespace, value) in config.as_array().into_iter().flat_map(PhpArray::iter) {
            let namespace = String::from_utf8_lossy(&namespace.bytes()).into_owned();
            let services = value
                .as_array()
                .and_then(|value| value.get(&Key::from("services")))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if services.is_empty() {
                global_namespaces.push(namespace);

                continue;
            }

            for service in services.values() {
                let service = super::string_of(service);
                match services_to_namespaces
                    .iter_mut()
                    .find(|(s, _)| *s == service)
                {
                    Some((_, namespaces)) => namespaces.push(namespace.clone()),
                    None => services_to_namespaces.push((service, vec![namespace.clone()])),
                }
            }
        }

        let validator_builder = container.get_definition("validator.builder")?;
        for (id, _) in container
            .find_tagged_service_ids("validator.auto_mapper", false)?
            .iter()
        {
            let mut patterns = global_namespaces.clone();
            if let Some((_, namespaces)) = services_to_namespaces.iter().find(|(s, _)| s == id) {
                patterns.extend(namespaces.iter().cloned());
            }
            let regexp = get_regexp(&patterns);
            validator_builder.add_method_call(
                "addLoader",
                php_array![Value::from(Reference::new(id))],
                false,
            )?;
            container.get_definition(id)?.set_argument(
                "$classValidatorRegexp",
                regexp.map_or(Value::Null, Value::from),
            );
        }

        container
            .get_parameter_bag_mut()
            .remove("validator.auto_mapping")?;
        Ok(())
    }
}

/// `getRegexp($patterns)`: a regexp to check if a class is auto-mapped.
fn get_regexp(patterns: &[String]) -> Option<String> {
    if patterns.is_empty() {
        return None;
    }

    let mut regexps = Vec::new();
    for pattern in patterns {
        // Escape namespace
        let quoted = php2rs_compatibility_tools::regex::preg_quote(
            pattern.trim_start_matches('\\').as_bytes(),
            None,
        );
        let quoted = String::from_utf8_lossy(&quoted).into_owned();

        // Wildcards * and **
        let mut regex = wildcards(&quoted);

        // If this class does not end by a slash, anchor the end
        if !regex.ends_with('\\') {
            regex.push('$');
        }

        regexps.push(format!("^{regex}"));
    }

    Some(format!("{{{}}}", regexps.join("|")))
}

/// `strtr($regex, ['\\*\\*' => '.*?', '\\*' => '[^\\\\]*?'])`: the
/// longest match first, the replaced text never searched again.
fn wildcards(quoted: &str) -> String {
    let mut out = String::new();
    let mut rest = quoted;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("\\*\\*") {
            out.push_str(".*?");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("\\*") {
            out.push_str("[^\\\\]*?");
            rest = after;
        } else {
            let mut chars = rest.chars();
            if let Some(c) = chars.next() {
                out.push(c);
            }
            rest = chars.as_str();
        }
    }
    out
}
