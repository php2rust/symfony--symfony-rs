//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\MimeTypeGuesserBootTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `MimeType`
//! test case (`functional_app`), whose `CustomMimeTypeGuesser` is a
//! `mime.mime_type_guesser`. `MimeTypes`' default is process-wide, as in
//! PHP; the test puts a fresh default back when it ends, so that the
//! custom guesser does not reach other tests.
//!
//! The booted container is also compared with PHP's
//! (`data/functional/MimeType.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/MimeTypeGuesserBootTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_framework_bundle::test::KernelTestCaseHooks as _;
use symfony_mime::MimeTypeGuesser as _;
use symfony_mime::mime_types::MimeTypes;

use super::functional_app::{APP_KERNEL, booted, data, with_test_case};
use super::functional_test_bundle::FAKE_MIME_TYPE;

/// `MimeTypes`' default is process-wide: the tests of this file take it in
/// turn, as PHP runs them one after the other.
static DEFAULT_GUESSER: Mutex<()> = Mutex::new(());

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\MimeTypeGuesserBootTest";

/// `__FILE__`: this file.
const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/mime_type_guesser_boot_test.rs"
);

#[test]
fn testCustomGuesserIsAppliedAfterKernelBootEvenWithoutExplicitContainerLookup() {
    let _turn = DEFAULT_GUESSER
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    with_test_case(CLASS, "custom_guesser", |case| {
        // Reset the MimeTypes static default so any prior test cannot leak
        // its instance into this one.
        MimeTypes::set_default(Arc::new(MimeTypes::default()));

        let kernel = case
            .hooks()
            .create_kernel(
                case,
                &php_array!["test_case" => "MimeType", "root_config" => "config.yml"],
            )
            .expect("createKernel");
        kernel.boot().expect("boot");

        let guessed = MimeTypes::get_default().guess_mime_type(FILE.as_bytes());
        MimeTypes::set_default(Arc::new(MimeTypes::default()));
        kernel.shutdown().expect("shutdown");
        assert_eq!(
            Some(FAKE_MIME_TYPE),
            guessed.expect("guessMimeType").as_deref()
        );
    });
}

/// The booted container holds the services PHP's holds, and its class is
/// named as PHP names it; `MimeTypes::getDefault()` guesses what PHP's
/// guessed.
#[test]
fn the_booted_container_holds_the_services_php_holds() {
    let recorded = &data("MimeType").expect("recorded")["kernels"]["config.yml"];
    let _turn = DEFAULT_GUESSER
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    with_test_case(CLASS, "recorded", |case| {
        MimeTypes::set_default(Arc::new(MimeTypes::default()));
        let kernel = case
            .boot_kernel(&php_array!["test_case" => "MimeType"])
            .expect("bootKernel");
        let guessed = MimeTypes::get_default().guess_mime_type(FILE.as_bytes());
        MimeTypes::set_default(Arc::new(MimeTypes::default()));
        assert_eq!(
            recorded["guessed_mime_type"].as_str().map(str::to_owned),
            guessed.expect("guessMimeType")
        );

        let container = kernel.get_container().expect("getContainer");
        let ids_of = |name: &str| -> Vec<String> {
            let mut list: Vec<String> = recorded["booted"][name]
                .as_array()
                .expect("booted")
                .iter()
                .map(|id| id.as_str().expect("an id").to_owned())
                .collect();
            list.sort();
            list
        };
        let protected = container.as_container().expect("a Container");
        let mut ids = protected.get_service_ids();
        ids.extend(protected.get_removed_ids());
        ids.extend(ids_of("services"));
        ids.extend(ids_of("privates"));
        ids.sort();
        ids.dedup();
        let (services, privates) = booted(container.as_ref(), &ids);
        // FrameworkBundle::boot() gets PHP's
        // `debug.error_handler_configurator`, the port's does not (it has
        // no ErrorHandler to configure).
        let expected: Vec<String> = ids_of("services")
            .into_iter()
            .filter(|id| id != "debug.error_handler_configurator")
            .collect();
        assert_eq!(expected, services);
        assert_eq!(ids_of("privates"), privates);
        assert_eq!(
            recorded["has_test_service_container"].as_bool(),
            Some(container.has("test.service_container"))
        );

        let class = container
            .get_parameter("kernel.container_class")
            .expect("kernel.container_class")
            .to_php_string()
            .expect("a string")
            .to_string_lossy()
            .into_owned();
        let expected = recorded["container_class"]
            .as_str()
            .expect("container_class");
        let prefix = &expected[..expected.len() - 16];
        assert!(class.starts_with(prefix), "{class}");
        assert_eq!(expected.len(), class.len(), "{class}");
        assert!(prefix.starts_with(&APP_KERNEL.replace('\\', "_")));
    });
}
