//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\ContainerBuilderDebugDumpPassTest.php.
//!
//! The four `testSerializedDump...` tests about env placeholders read the
//! `.ser` file, the container serialized by PHP, which a Rust builder does
//! not write: they are `n/a`. The autoconfiguration rules, which upstream
//! puts in that file, come from `get_autoconfiguration()`.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/ContainerBuilderDebugDumpPassTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::ContainerBuilderDebugDumpPass;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::definition::{ConfigurationInterface, Processor};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::{EnvFormat, GlobalsEnvVarResolver};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::loader::from_config_error;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::{reference, register};

const DUMPED: &str = ".debug.container.autoconfiguration";

#[test]
fn testSerializedDumpListsAutoconfigurationRules() {
    let mut container = ContainerBuilder::new();
    container
        .register_for_autoconfiguration("Countable")
        .add_tag("app.countable", php_array!["a closure"])
        .add_tag("app.%sized%", PhpArray::new())
        .add_method_call("setFoo", php_array![reference("foo")], false)
        .unwrap()
        .set_bindings(&php_array!["$bar" => "bar"]);
    container
        .register_attribute_for_autoconfiguration("SensitiveParameter", Arc::new(|_, _, _| Ok(())));

    let expected = php_array![
        "instanceof" => php_array![
            "Countable" => php_array![
                "tags" => php_array!["app.countable", "app.%sized%"],
                "calls" => php_array!["setFoo"],
                "bindings" => php_array!["$bar"],
            ],
        ],
        "attributes" => php_array!["SensitiveParameter"],
    ];
    assert_eq!(
        expected,
        ContainerBuilderDebugDumpPass::get_autoconfiguration(&container)
    );
    assert!(!container.has_parameter(DUMPED));
}

/// `DebugDumpConfiguration`.
struct DebugDumpConfiguration;

impl ConfigurationInterface for DebugDumpConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("debug_dump")?;
        tree_builder
            .get_root_node()
            .children()
            .scalar_node("node_inlined")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("ext_inlined")?
            .end()
            .scalar_node("dynamic")?
            .end()
            .scalar_node("dropped")?
            .end()
            .end();
        Ok(tree_builder)
    }
}

/// `DebugDumpExtension`.
struct DebugDumpExtension;

impl ExtensionInterface for DebugDumpExtension {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\Compiler\\DebugDumpExtension"
    }

    fn get_alias(&self) -> String {
        "debug_dump".to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(DebugDumpConfiguration))
    }

    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        let config = Processor::new()
            .process_configuration(
                &DebugDumpConfiguration,
                &PhpArray::list(configs.iter().cloned()),
            )
            .map_err(|error| from_config_error(&error))?;
        let at = |key: &str| config.get(&key.into()).cloned().unwrap_or_default();

        container.set_parameter("debug_dump.node", at("node_inlined"))?;
        let ext =
            container.resolve_env_placeholders(at("ext_inlined"), &EnvFormat::Resolve, None)?;
        let ext = ext.to_php_string().unwrap_or_default().to_string();
        container.set_parameter("debug_dump.ext", ext.to_uppercase())?;
        container
            .register("debug_dump.service", Some("stdClass"))?
            .set_arguments(php_array![at("dynamic")])
            .set_public(true);
        Ok(())
    }
}

/// `sort($array)` of a parameter with names.
fn sorted(container: &ContainerBuilder, parameter: &str) -> Vec<String> {
    let names = container.get_parameter(parameter).unwrap();
    let mut names: Vec<String> = names
        .as_array()
        .unwrap()
        .values()
        .map(|name| name.to_php_string().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn testEnvVarsResolvedWhileCompilingAreReportedAsInlined() {
    let temp_dir = std::env::temp_dir().join(format!(
        "sf_framework-bundle_debug_dump_{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&temp_dir).unwrap();

    let mut globals = symfony_dotenv::Globals::default();
    for (name, value) in [
        ("DUMP_NODE", "a"),
        ("DUMP_EXT", "b"),
        ("DUMP_DYNAMIC", "c"),
        ("DUMP_DROPPED", "d"),
    ] {
        globals.env.insert(name, Value::from(value));
    }

    let mut container = ContainerBuilder::new();
    container.set_env_var_resolver(Arc::new(GlobalsEnvVarResolver(Arc::new(Mutex::new(
        globals,
    )))));
    container
        .set_parameter(
            "debug.container.dump",
            format!("{}/container.xml", temp_dir.display()),
        )
        .unwrap();
    container.register_extension(Arc::new(DebugDumpExtension));
    container
        .load_from_extension(
            "debug_dump",
            Some(php_array![
                "node_inlined" => "%env(DUMP_NODE)%",
                "ext_inlined" => "%env(DUMP_EXT)%",
                "dynamic" => "%env(DUMP_DYNAMIC)%",
                "dropped" => "%env(DUMP_DROPPED)%",
            ]),
        )
        .unwrap();
    register(&mut container, "runtime", Some("stdClass"))
        .set_arguments(php_array!["%env(DUMP_NODE)%"])
        .set_public(true);
    container
        .add_compiler_pass(
            Pass::new(ContainerBuilderDebugDumpPass::new()),
            PassType::BeforeRemoving,
            -255,
        )
        .unwrap();

    let compiled = container.compile(false);
    let _ = std::fs::remove_dir_all(&temp_dir);
    compiled.unwrap();

    assert_eq!(
        ["DUMP_DROPPED", "DUMP_DYNAMIC", "DUMP_EXT", "DUMP_NODE"],
        sorted(&container, ".debug.container.env_vars").as_slice()
    );
    assert_eq!(
        ["DUMP_EXT", "DUMP_NODE"],
        sorted(&container, ".debug.container.inlined_env_vars").as_slice()
    );
}
