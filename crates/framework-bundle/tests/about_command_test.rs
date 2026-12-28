//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\AboutCommand\AboutCommandTest.php
//! and its `Fixture/TestAppKernel.php`.
//!
//! `TestAppKernel` builds and boots its container on the class registry
//! of a recorded `FrameworkBundle` install that booted a kernel
//! (`data/form_validation.json`, see `form_validation_recorded.rs`). Its
//! project directory (upstream's `__DIR__.'/test'`) is a temporary
//! directory of each test: the tests run at the same time.
//! The install's pretty version of symfony/http-kernel is the pinned tag.
//!
//! Upstream: symfony/framework-bundle Tests/Command/AboutCommand/AboutCommandTest.php

use std::os::unix::fs::PermissionsExt as _;
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::command::about_command::AboutCommand;
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_config::loader::LoaderInterface;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, KernelInterface as _, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelInterface, KernelSubclass};

use crate::form_validation_recorded::{classes, install};

/// `class TestAppKernel extends Kernel`.
struct TestAppKernel {
    project_dir: String,
    classes: Arc<ClassRegistry>,
    /// The bundle classes the kernel requires: `ServicesBundle`, then
    /// `FrameworkBundle` and the bundles it requires.
    bundle_classes: BundleClasses,
}

impl KernelSubclass for TestAppKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Command\\AboutCommand\\Fixture\\TestAppKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(FrameworkBundle::new(Platform::default()))])
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    /// `$loader->load(static fn (ContainerBuilder $container) =>
    /// $container->loadFromExtension('framework', []))`.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        container
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .load_from_extension("framework", Some(PhpArray::new()))?;
        Ok(())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new TestAppKernel('test', true)`.
fn test_app_kernel(test: &str) -> Arc<AppKernel<TestAppKernel>> {
    install();
    symfony_config::composer::set_pretty_versions([("symfony/http-kernel", "v8.1.11")]);
    let project_dir = std::env::temp_dir()
        .join(format!("about-command-test-{}-{test}", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    let classes = classes();
    Kernel::create(
        "test",
        true,
        TestAppKernel {
            project_dir,
            bundle_classes: FrameworkBundle::installed_component_bundles(
                BundleClasses::new()
                    .with(SERVICES_BUNDLE, Vec::new(), || {
                        Arc::new(ServicesBundle::bundle())
                    })
                    .with(
                        FrameworkBundle::CLASS,
                        FrameworkBundle::required_bundles(),
                        || Arc::new(FrameworkBundle::new(Platform::default())),
                    ),
                &classes,
            ),
            classes: Arc::new(classes),
        },
    )
    .unwrap()
}

/// `createCommandTester($kernel)`.
fn create_command_tester(kernel: &Arc<AppKernel<TestAppKernel>>) -> CommandTester {
    let mut application = Application::new(Arc::clone(kernel) as Arc<dyn KernelInterface>).unwrap();
    application
        .add_command(AboutCommand::command().unwrap())
        .unwrap();

    CommandTester::new(application.find("about").unwrap())
}

/// `$this->fs->dumpFile($path, 'The file content.')` and `chmod($path, $mode)`.
fn dump_file(path: &str, mode: u32) {
    std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
    std::fs::write(path, "The file content.").unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The same run for a readable and an unreadable file.
fn about_with_file(test: &str, name: &str, mode: u32) {
    let kernel = test_app_kernel(test);
    std::fs::create_dir_all(kernel.get_project_dir()).unwrap();

    let file = format!("{}/{name}", kernel.get_cache_dir());
    dump_file(&file, mode);

    let mut tester = create_command_tester(&kernel);
    let ret = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(0, ret);
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Cache directory"), "{display}");
    assert!(display.contains("Log directory"), "{display}");

    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o777)).unwrap();

    let _ = std::fs::remove_dir_all(kernel.get_project_dir());
}

#[test]
fn testAboutWithReadableFiles() {
    about_with_file("readable", "readable_file", 0o777);
}

#[test]
fn testAboutWithUnreadableFiles() {
    about_with_file("unreadable", "unreadable_file", 0o222);
}
