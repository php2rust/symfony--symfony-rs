//! Replays `data/kernel_bundle.json` (`oracle/recorders/di_kernel_bundle.php`,
//! `scripts/record.sh di-kernel-bundle`): `AbstractBundle`'s name, path and
//! container extension for bundle classes of several names; the
//! `BundleExtension` of a bundle prepended, loaded and built in containers
//! with and without a "kernel.environment"; and `Kernel\FileLocator`.
//!
//! The recorder declares each bundle in `{root}/src/<Dir>/<Class>.php`
//! next to `{root}/config/definition.php` and `{root}/config/prepend.yaml`;
//! here `{root}` is a temporary directory with the same two files (the PHP
//! one a Rust port registered under its path), and each bundle an
//! [`AbstractBundle`] over a [`Subject`].
//!
//! Upstream: none

use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_dependency_injection::container_builder::ContainerBuilder;
use php2rs_rustfony_dependency_injection::container_interface::ContainerInterface;
use php2rs_rustfony_dependency_injection::exception::{Error, Result};
use php2rs_rustfony_dependency_injection::extension::{
    AbstractExtension, ConfigurableExtensionInterface,
};
use php2rs_rustfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, BundleInterface, FileLocator, KernelInterface,
};
use php2rs_rustfony_dependency_injection::loader::SharedContainer;
use php2rs_rustfony_dependency_injection::loader::configurator::ContainerConfigurator;
use serde_json::{Value as Json, json};
use symfony_config::definition::configurator::definition_configurator::CLASS as CONFIGURATOR;
use symfony_config::definition::loader::{DefinitionCallable, DefinitionFile};
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::{Error as ConfigError, Error as LocatorError, Located};

use crate::abstract_extension_test::{TestSubject, import, scalar};
use crate::recorded_abstract_extension::{configs, container, list, recorded};

fn data() -> Json {
    serde_json::from_str(include_str!("data/kernel_bundle.json")).unwrap()
}

/// `{root}` with the recorder's `config/definition.php` and
/// `config/prepend.yaml`, removed when dropped.
struct Root(PathBuf);

impl Root {
    fn new(test: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sf_kernel_bundle_{test}_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        // The PHP file only has to exist: its Rust port is what runs.
        std::fs::write(dir.join("config/definition.php"), "<?php\n").unwrap();
        std::fs::write(
            dir.join("config/prepend.yaml"),
            "acme:\n    color: red\n\nwhen@test:\n    acme:\n        color: green\n",
        )
        .unwrap();
        Self(dir)
    }

    /// The directory, with `/` separators as the recorder's.
    fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A recorded bundle class: its class file and, for `AcmeBundle`, the
/// methods it overrides.
struct Subject {
    root: String,
    file: String,
    acme: bool,
}

impl ConfigurableInterface for Subject {
    /// `$definition->import('../../config/definition.php');` and a scalar
    /// node `size` (default 'm').
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        if self.acme {
            definition.import("../../config/definition.php", None, false)?;
            scalar(&definition.root_node(), "size", Some("m"))?;
        }
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        self.file.clone().into_bytes()
    }

    /// `config/definition.php`: a scalar node `color` (default 'blue').
    fn definition_files(&self) -> Vec<(Vec<u8>, DefinitionFile)> {
        [
            format!("{}/src/AcmeBundle/../../config/definition.php", self.root),
            format!("{}/config/definition.php", self.root),
        ]
        .into_iter()
        .map(|path| {
            let file = DefinitionFile::callable(DefinitionCallable::new(
                &[(Some(CONFIGURATOR), "definition")],
                |arguments| {
                    let definition = arguments[0].as_configurator().unwrap();
                    scalar(&definition.root_node(), "color", Some("blue"))
                },
            ));
            (path.into_bytes(), file)
        })
        .collect()
    }
}

impl ConfigurableExtensionInterface for Subject {
    fn prepend_extension(
        &self,
        container: &ContainerConfigurator,
        _builder: &SharedContainer,
    ) -> Result<()> {
        if self.acme {
            import(container, "../../config/prepend.yaml")?;
            let mut config = PhpArray::new();
            config.insert(Key::from("from"), Value::from("acme"));
            container.extension("other", config, false)?;
        }
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        container: &ContainerConfigurator,
        builder: &SharedContainer,
    ) -> Result<()> {
        if self.acme {
            container
                .parameters()
                .set("acme.config", Value::Array(config.clone()))?;
            container
                .services()?
                .set(Some("acme.service"), Some("stdClass"))?
                .public()?;
            let env = container.env().map_or(Value::Null, Value::from);
            builder
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .set_parameter("acme.env", env)?;
        }
        Ok(())
    }
}

impl AbstractBundleSubclass for Subject {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        if self.acme {
            container.set_parameter("acme.built", true)?;
        }
        Ok(())
    }
}

/// The recorder's bundle `fqcn`, declared in `{root}/src/<dir>/<Class>.php`.
///
/// Like the recorder, it writes the class file, so that a path through
/// `{root}/src/<dir>/..` resolves on systems that resolve `..` on disk.
fn bundle(root: &str, fqcn: &str, file: &str) -> AbstractBundle<Subject> {
    let file = file.replace("{root}", root);
    let path = PathBuf::from(&file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // The PHP file only has to exist: its Rust port is what runs.
    std::fs::write(&path, "<?php\n").unwrap();
    let subject = Subject {
        root: root.to_owned(),
        file,
        acme: fqcn == "Acme\\AcmeBundle\\AcmeBundle",
    };
    let bundle = AbstractBundle::new(fqcn, subject);
    // The constructors' bodies.
    match fqcn {
        "Acme\\Named\\NamedBundle" => bundle.with_name("CustomName"),
        "Acme\\NamedSuffix\\OtherBundle" => bundle.with_name("CustomNameBundle"),
        "Acme\\Aliased\\AliasedBundle" => bundle.with_extension_alias("my_alias"),
        "Acme\\Pathed\\PathedBundle" => bundle.with_path("/custom/path"),
        _ => bundle,
    }
}

fn acme(root: &str) -> AbstractBundle<Subject> {
    bundle(
        root,
        "Acme\\AcmeBundle\\AcmeBundle",
        "{root}/src/AcmeBundle/AcmeBundle.php",
    )
}

#[test]
fn bundles_as_in_php() {
    let root = Root::new("bundles");
    let root = root.path();
    for record in data()["bundles"].as_array().unwrap() {
        let class = record["class"].as_str().unwrap();
        let bundle = bundle(&root, class, record["file"].as_str().unwrap());
        assert_eq!(record["name"], json!(bundle.get_name()), "{class}");
        assert_eq!(
            record["path"],
            json!(bundle.get_path().replace(&root, "{root}")),
            "{class}"
        );
        if record.get("error").is_some() {
            // `$this->extension = false;`: getContainerExtension()'s
            // TypeError. `AbstractBundle` takes no such value, only an
            // extension (`with_extension()`).
            assert_eq!(class, "Acme\\NoExtension\\NoExtensionBundle");
            continue;
        }
        let extension = bundle.get_container_extension().unwrap().unwrap();
        assert_eq!(
            record["extension"],
            json!([extension.class(), extension.get_alias()]),
            "{class}"
        );
        assert_eq!(
            record["same"],
            json!(Arc::ptr_eq(
                &extension,
                &bundle.get_container_extension().unwrap().unwrap()
            )),
            "{class}"
        );
    }
}

/// What the recorder writes of the container.
fn state(root: &str, container: &mut ContainerBuilder, record: &mut serde_json::Map<String, Json>) {
    record.insert(
        "acme".into(),
        list(root, container.get_extension_config("acme")),
    );
    record.insert(
        "other".into(),
        list(root, container.get_extension_config("other")),
    );
    let mut parameters: Vec<(Key, Value)> = container
        .get_parameter_bag()
        .all()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    parameters.sort_by_key(|(k, _)| match k {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    });
    let mut array = PhpArray::new();
    for (k, v) in parameters {
        array.insert(k, v);
    }
    record.insert("parameters".into(), recorded(root, &Value::Array(array)));
    let mut services: Vec<Json> = container
        .get_definitions()
        .iter()
        .map(|(id, definition)| json!([id, definition.class(), definition.is_public()]))
        .collect();
    services.sort_by_key(ToString::to_string);
    record.insert("services".into(), json!(services));
    let resources: Vec<Json> = container
        .get_resources()
        .iter()
        .map(|r| {
            json!(
                String::from_utf8_lossy(&r.to_string())
                    .replace('\\', "/")
                    .replace(root, "{root}")
            )
        })
        .collect();
    record.insert("resources".into(), json!(resources));
}

#[test]
fn bundle_extensions_as_in_php() {
    let root = Root::new("extensions");
    let root = root.path();
    for scenario in data()["extensions"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let mut container = container(&scenario["env"]);
        let bundle = acme(&root);
        let extension = bundle.get_container_extension().unwrap().unwrap();
        if name != "prepend_unregistered" {
            container.register_extension(extension.clone());
            let other = AbstractExtension::new(
                "OtherExtension",
                TestSubject::new(&root, "OtherExtension.php"),
            )
            .with_alias("other");
            container.register_extension(Arc::new(other));
        }
        let mut record = serde_json::Map::new();
        let result = (|| -> Result<()> {
            if scenario["prepend"] == json!(true) {
                extension.prepend(&mut container).unwrap()?;
            }
            if !scenario["configs"].is_null() {
                extension.load(&configs(scenario), &mut container)?;
            }
            if name == "build" {
                bundle.build(&mut container)?;
            }
            state(&root, &mut container, &mut record);
            Ok(())
        })();
        if let Err(e) = result {
            assert_eq!(
                scenario["error"],
                json!(format!("{}: {}", e.class(), e.message()).replace(&root, "{root}")),
                "{name}"
            );
            continue;
        }
        assert!(
            scenario.get("error").is_none(),
            "{name}: PHP threw {}",
            scenario["error"]
        );
        for (key, value) in record {
            assert_eq!(scenario[&key], value, "{name}: {key}");
        }
    }
}

/// The recorder's kernel: `locateResource($name)` is "located:$name".
struct Kernel;

impl KernelInterface for Kernel {
    fn boot(&self) -> Result<()> {
        Ok(())
    }

    fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        Vec::new()
    }

    fn get_bundle(&self, _name: &str) -> Result<Arc<dyn BundleInterface>> {
        Err(Error::logic(""))
    }

    fn locate_resource(&self, name: &str) -> Result<String> {
        Ok(format!("located:{name}"))
    }

    fn get_environment(&self) -> String {
        "test".to_owned()
    }

    fn is_debug(&self) -> bool {
        false
    }

    fn get_container(&self) -> Result<Arc<dyn ContainerInterface>> {
        Err(Error::logic(""))
    }

    fn get_start_time(&self) -> f64 {
        0.0
    }

    fn get_project_dir(&self) -> String {
        "/".to_owned()
    }

    fn get_cache_dir(&self) -> String {
        "/".to_owned()
    }

    fn get_build_dir(&self) -> String {
        "/".to_owned()
    }

    fn get_share_dir(&self) -> Option<String> {
        None
    }

    fn get_log_dir(&self) -> Option<String> {
        None
    }
}

#[test]
fn kernel_file_locator_as_in_php() {
    let dir = Root::new("locate");
    let root = dir.path();
    let locator = FileLocator::new(Arc::new(Kernel));
    let current = format!("{root}/config");
    let rel = |path: &[u8]| {
        String::from_utf8_lossy(path)
            .replace('\\', "/")
            .replace(&root, "{root}")
    };
    for record in data()["locate"].as_array().unwrap() {
        let name = record["name"].as_str().unwrap().replace("{root}", &root);
        let first = record["first"].as_bool().unwrap();
        let result = match locator.locate(name.as_bytes(), Some(current.as_bytes()), first) {
            Ok(Located::Path(path)) => json!(rel(&path)),
            Ok(Located::Paths(paths)) => json!({
                "array": paths
                    .iter()
                    .enumerate()
                    .map(|(i, path)| json!([i, rel(path)]))
                    .collect::<Vec<_>>()
            }),
            Err(e) => json!({ "error": error(&e).replace('\\', "/").replace(&root, "{root}") }),
        };
        let mut expected = record["result"].clone();
        if let Some(error) = expected.get_mut("error") {
            // The class names' separators are compared as the paths'.
            *error = json!(error.as_str().unwrap().replace('\\', "/"));
        }
        assert_eq!(expected, result, "{name} {first}");
    }
}

fn error(e: &LocatorError) -> String {
    format!(
        "{}: {}",
        e.class().name(),
        String::from_utf8_lossy(e.get_message())
    )
}
