//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ConsoleLocaleTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ConsoleLocale` test case (`functional_app`). PHP's default locale is
//! per thread here.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ConsoleLocaleTest.php
#![allow(non_snake_case)]

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_framework_bundle::console::Application;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};

use super::functional_app::with_test_case;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConsoleLocaleTest";

#[test]
fn testCommandSetsTheDefaultLocale() {
    Locale::set_default("de");
    with_test_case(CLASS, "testCommandSetsTheDefaultLocale", |case| {
        let kernel = case
            .boot_kernel(&php_array!["test_case" => "ConsoleLocale"])
            .expect("bootKernel");

        assert_eq!("de", Locale::get_default());

        // `runListCommand()`
        let mut application = Application::new(kernel).expect("new Application");
        application.set_auto_exit(false);
        ApplicationTester::new(application.into_base())
            .run(php_array!["command" => "list"], RunOptions::default())
            .expect("run");

        assert_eq!("fr", Locale::get_default());
    });
}
