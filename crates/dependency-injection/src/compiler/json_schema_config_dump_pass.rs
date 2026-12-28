//! Port of Symfony\Component\DependencyInjection\Compiler\JsonSchemaConfigDumpPass.php:
//! writes `config/schema.json`, the JSON Schema of the YAML configuration
//! files of the application.
//!
//! `class_exists(Yaml::class)` asks the class registry.
//!
//! Upstream: symfony/dependency-injection Compiler/JsonSchemaConfigDumpPass.php

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use php2rs_compatibility_tools::value::path::dirname_str;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json, php_array};
use symfony_config::definition::dumper::JsonSchemaDumper;
use symfony_config::resource::FileResource;

use super::CompilerPassInterface;
use super::extension_config_trees::{ExtensionConfigTrees, is_writable_dir};
use crate::container_builder::ContainerBuilder;
use crate::exception::{Error, Result};
use crate::loader::from_config_error;

const YAML: &str = "Symfony\\Component\\Yaml\\Yaml";

/// `@internal class JsonSchemaConfigDumpPass`.
#[derive(Debug, Clone)]
pub struct JsonSchemaConfigDumpPass {
    schema_file: String,
    config_trees: ExtensionConfigTrees,
}

impl JsonSchemaConfigDumpPass {
    /// `new JsonSchemaConfigDumpPass($schemaFile, $configTrees)`.
    pub fn new(schema_file: impl Into<String>, config_trees: ExtensionConfigTrees) -> Self {
        Self {
            schema_file: schema_file.into(),
            config_trees,
        }
    }
}

/// `['$ref' => '#/$defs/nodes/'.$alias]`.
fn node_reference(alias: &str) -> Value {
    Value::Array(php_array!["$ref" => format!("#/$defs/nodes/{alias}")])
}

/// `ksort($array)`.
fn ksort(array: &mut PhpArray) {
    let mut entries: Vec<(Key, Value)> =
        array.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    entries.sort_by(|(a, _), (b, _)| {
        php2rs_compatibility_tools::value::ops::compare(
            &Value::from(a.clone()),
            &Value::from(b.clone()),
        )
    });
    *array = entries.into_iter().collect();
}

impl CompilerPassInterface for JsonSchemaConfigDumpPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\JsonSchemaConfigDumpPass"
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.class_registry().class(YAML).is_none() {
            return Ok(());
        }

        let trees = self.config_trees.get(container)?;
        let mut all_aliases: Vec<&str> = Vec::new();
        let mut env_aliases: BTreeMap<String, Vec<&str>> = BTreeMap::new();

        for tree in &trees {
            let is_active = |envs: &PhpArray, env: &str| {
                envs.get(&Key::from(env)).is_some_and(Value::is_truthy)
            };
            if tree.envs.as_ref().is_none_or(|envs| is_active(envs, "all")) {
                all_aliases.push(&tree.alias);
            }
            for (env, active) in tree.envs.iter().flat_map(PhpArray::iter) {
                let env = String::from_utf8_lossy(&env.bytes()).into_owned();
                if active.is_truthy() && env != "all" {
                    env_aliases.entry(env).or_default().push(&tree.alias);
                }
            }
        }

        let aliases: HashSet<Vec<u8>> =
            trees.iter().map(|t| t.alias.clone().into_bytes()).collect();
        let generator = JsonSchemaDumper::new(
            vec![php_array!["$ref" => "#/$defs/types/param"]],
            Some(Box::new(move |alias: &[u8]| {
                aliases
                    .contains(alias)
                    .then(|| [b"#/$defs/nodes/".as_slice(), alias].concat())
            })),
        );

        let mut defs = PhpArray::new();
        for tree in &trees {
            let schema = generator
                .dump_node(&tree.tree)
                .map_err(|e| from_config_error(&e))?;
            defs.insert(tree.alias.as_str(), Value::Array(schema));
        }

        let mut all_defs = generator.get_all_defs();
        let mut types = match all_defs.get(&Key::from("types")) {
            Some(Value::Array(types)) => types.clone(),
            _ => PhpArray::new(),
        };
        types.insert(
            "param",
            Value::Array(php_array!["type" => "string", "pattern" => "^%[^%]+%$"]),
        );
        ksort(&mut types);
        ksort(&mut defs);
        all_defs.insert("types", Value::Array(types));
        all_defs.insert("nodes", Value::Array(defs));

        let mut all_properties = PhpArray::new();
        for alias in all_aliases {
            all_properties.insert(alias, node_reference(alias));
        }
        ksort(&mut all_properties);

        let mut root_properties = all_properties.clone();
        for (env, aliases) in &env_aliases {
            // Like the root of a file, the block of an environment accepts
            // the sections of a service file
            let mut when_properties = all_properties.clone();
            for section in ["imports", "parameters", "services"] {
                if when_properties.get(&Key::from(section)).is_none() {
                    when_properties.insert(section, Value::Bool(true));
                }
            }
            for alias in aliases {
                when_properties.insert(*alias, node_reference(alias));
            }
            ksort(&mut when_properties);
            root_properties.insert(
                format!("when@{env}"),
                Value::Array(php_array![
                    "$ref" => "#/$defs/types/object_null",
                    "properties" => when_properties,
                    "additionalProperties" => false,
                ]),
            );
        }

        let schema = php_array![
            "$schema" => "https://json-schema.org/draft/2020-12/schema",
            "$comment" => "This file is auto-generated and is for apps only. Bundles SHOULD NOT rely on its content.",
            "$defs" => all_defs,
            "type" => "object",
            "properties" => root_properties,
            "patternProperties" => php_array![
                "^when@[a-zA-Z0-9]+$" => php_array![
                    "$ref" => "#/$defs/types/object_null",
                    "properties" => all_properties,
                ],
            ],
        ];

        let content = json::encode(
            &Value::Array(schema),
            json::JSON_PRETTY_PRINT | json::JSON_UNESCAPED_SLASHES | json::JSON_UNESCAPED_UNICODE,
            512,
        )
        .ok()
        .and_then(|encoded| encoded.json)
        .ok_or_else(|| Error::runtime("The JSON Schema of the configuration cannot be encoded."))?;
        let content = format!("{content}\n");

        if is_writable_dir(&dirname_str(&self.schema_file)) {
            if std::fs::read(&self.schema_file).ok().as_deref() != Some(content.as_bytes()) {
                // file_put_contents() warns and returns false on failure
                let _ = std::fs::write(&self.schema_file, &content);
            }

            let resource = FileResource::new(self.schema_file.as_bytes())
                .map_err(|e| Error::runtime(e.to_string()))?;
            container.add_resource(Arc::new(resource));
        }
        Ok(())
    }
}
