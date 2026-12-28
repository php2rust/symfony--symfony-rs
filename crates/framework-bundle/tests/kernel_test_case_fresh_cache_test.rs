//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\KernelTestCaseFreshCacheTest.php.
//!
//! `FileExistenceTrackingKernel` is upstream's functional `AppKernel`
//! (`functional_app`) whose `build()` also sets `tracked_file_existed`
//! from `$container->fileExists(self::$trackedFile)`. Upstream checks
//! that the second boot does not reuse the container dumped by the first
//! one, whose resources say the tracked file did not exist. A kernel here
//! dumps no container: each boot builds and compiles it again, so the
//! second boot sees the file too.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/KernelTestCaseFreshCacheTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_dependency_injection::container_builder::TrackContents;

use super::functional_app::{KernelBuild, with_kernel_test_case};

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\KernelTestCaseFreshCacheTest";

const FILE_EXISTENCE_TRACKING_KERNEL: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\FileExistenceTrackingKernel";

/// `self::$trackedFile`: `tracked_file.yaml` in the test's var directory.
fn tracked_file(var_dir: &str) -> String {
    format!("{var_dir}/tracked_file.yaml")
}

/// `FileExistenceTrackingKernel::build()`'s own step.
fn build(tracked_file: String) -> KernelBuild {
    Arc::new(move |container| {
        let existed = container.file_exists(&tracked_file, &TrackContents::Yes)?;
        container.set_parameter("tracked_file_existed", Value::Bool(existed))?;
        Ok(())
    })
}

fn tracked_file_existed(case: &super::functional_app::Case) -> Value {
    case.kernel()
        .expect("static::$kernel")
        .get_container()
        .expect("getContainer")
        .get_parameter("tracked_file_existed")
        .expect("tracked_file_existed")
}

#[test]
fn testContainerIsRebuiltWhenTrackedFileAppears() {
    let file = std::sync::OnceLock::new();
    with_kernel_test_case(
        CLASS,
        "rebuilt",
        FILE_EXISTENCE_TRACKING_KERNEL,
        |var_dir| {
            let file = file.get_or_init(|| tracked_file(var_dir));
            Some(build(file.clone()))
        },
        |case| {
            let file = file.get().expect("self::$trackedFile");
            let _ = std::fs::remove_file(file);

            // First boot: container is built tracking the file as non-existing
            case.boot_kernel(&php_array!["test_case" => "TestServiceContainer", "debug" => true])
                .expect("bootKernel");

            assert_eq!(Value::Bool(false), tracked_file_existed(case));

            case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

            // Create the tracked file between boots
            let path = std::path::Path::new(file);
            std::fs::create_dir_all(path.parent().expect("a directory")).expect("mkdir");
            std::fs::write(path, "placeholder").expect("file_put_contents");

            // Reboot: should detect the resource change and rebuild the container
            case.boot_kernel(&php_array!["test_case" => "TestServiceContainer", "debug" => true])
                .expect("bootKernel");

            assert_eq!(Value::Bool(true), tracked_file_existed(case));
        },
    );
}
