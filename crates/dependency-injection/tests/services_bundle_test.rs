//! Tests/Kernel/ServicesBundleTest.php at symfony/dependency-injection
//! v8.2.2. Names and assertions are PHPUnit's. The kernel's
//! `config/bundles.php` is the Rust port of the file that `setUp()`
//! writes; symfony/yaml is a class of the registry, as `class_exists()`
//! finds it in PHP.
//!
//! Upstream: symfony/dependency-injection Tests/Kernel/ServicesBundleTest.php

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelSubclass, SERVICES_BUNDLE, ServicesBundle,
};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Result};
use symfony_dotenv::Globals;

/// `$this->projectDir`, with `config/bundles.php`; removed when dropped.
struct ProjectDir(PathBuf);

impl ProjectDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sf_services_bundle_test_{}_{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(
            dir.join("config/bundles.php"),
            format!("<?php return [{SERVICES_BUNDLE}::class => ['all' => true]];"),
        )
        .unwrap();
        Self(dir)
    }

    fn config(&self, file: &str) -> PathBuf {
        self.0.join("config").join(file)
    }
}

impl Drop for ProjectDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct ServicesBundleTestKernel(String);

impl KernelSubclass for ServicesBundleTestKernel {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Symfony\\Component\\DependencyInjection\\Tests\\Kernel\\ServicesBundleTestKernel"
    }

    fn get_project_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(self.0.clone())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        static CLASSES: OnceLock<BundleClasses> = OnceLock::new();
        CLASSES.get_or_init(|| {
            BundleClasses::new().with(SERVICES_BUNDLE, Vec::new(), || {
                Arc::new(ServicesBundle::bundle())
            })
        })
    }

    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        Some(php_array![SERVICES_BUNDLE => php_array!["all" => true]])
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        let mut registry = ClassRegistry::new();
        registry.add_class(ClassMetadata::class("Symfony\\Component\\Yaml\\Yaml"));
        Some(Arc::new(registry))
    }
}

/// `new ServicesBundleTestKernel('test', $debug, $dir)`, booted.
fn boot(debug: bool, dir: &Path) {
    let dir = dir.to_string_lossy().replace('\\', "/");
    let kernel = AbstractKernel::with_globals(
        "test",
        debug,
        ServicesBundleTestKernel(dir),
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap();
    kernel.parent_boot().unwrap();
}

#[test]
fn testBuildWithoutKernelParameters() {
    let mut container = ContainerBuilder::new();

    ServicesBundle::bundle().build(&mut container).unwrap();

    let passes = container.get_compiler_pass_config().get_passes();
    assert!(!passes.is_empty());
    for pass in passes {
        for class in ["PhpConfigReferenceDumpPass", "JsonSchemaConfigDumpPass"] {
            assert!(!pass.class().ends_with(class), "{}", pass.class());
        }
    }
}

#[test]
fn testConfigReferenceAndSchemaAreDumpedInDebug() {
    let project_dir = ProjectDir::new("debug");
    boot(true, &project_dir.0);

    let reference = std::fs::read_to_string(project_dir.config("reference.php")).unwrap();
    assert!(reference.contains("final class App"));
    assert!(project_dir.config("schema.json").is_file());
}

#[test]
fn testConfigReferenceAndSchemaAreDumpedWhenTheProjectDirContainsPercentSigns() {
    let project_dir = ProjectDir::new("%2Fpercent%2F");
    boot(true, &project_dir.0);

    assert!(project_dir.config("reference.php").is_file());
    assert!(project_dir.config("schema.json").is_file());
}

#[test]
fn testConfigReferenceAndSchemaAreNotDumpedWithoutDebug() {
    let project_dir = ProjectDir::new("no_debug");
    boot(false, &project_dir.0);

    assert!(!project_dir.config("reference.php").exists());
    assert!(!project_dir.config("schema.json").exists());
}
