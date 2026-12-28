//! Port of Symfony\Bundle\WebProfilerBundle\Tests\DependencyInjection\ConfigurationTest.php.
//!
//! Upstream: symfony/web-profiler-bundle Tests/DependencyInjection/ConfigurationTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::Processor;
use symfony_web_profiler_bundle::dependency_injection::Configuration;

const DEFAULT_EXCLUDED_AJAX_PATHS: &str = r"^/((index|app(_[\w]+)?)\.php/)?_wdt";

/// `$processor->processConfiguration(new Configuration(), [$options])`.
fn processed(options: PhpArray) -> Value {
    symfony_config::composer::set_installed_versions([(
        "symfony/web-profiler-bundle",
        Some("8.1.9.0"),
    )]);
    Value::Array(
        Processor::new()
            .process_configuration(
                &Configuration::new(),
                &PhpArray::list([Value::Array(options)]),
            )
            .unwrap(),
    )
}

/// The processed configuration upstream expects.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the three booleans of upstream's expected arrays"
)]
fn expected(intercept_redirects: bool, enabled: bool, ajax_replace: bool, paths: &str) -> Value {
    Value::Array(php_array![
        "intercept_redirects" => intercept_redirects,
        "toolbar" => php_array!["enabled" => enabled, "ajax_replace" => ajax_replace],
        "excluded_ajax_paths" => paths,
    ])
}

#[rstest]
#[case::data_set_0(php_array![], expected(false, false, false, DEFAULT_EXCLUDED_AJAX_PATHS))]
#[case::data_set_1(php_array!["toolbar" => true], expected(false, true, false, DEFAULT_EXCLUDED_AJAX_PATHS))]
#[case::data_set_2(php_array!["excluded_ajax_paths" => "test"], expected(false, false, false, "test"))]
#[case::data_set_3(
    php_array!["toolbar" => php_array!["ajax_replace" => true]],
    expected(false, true, true, DEFAULT_EXCLUDED_AJAX_PATHS)
)]
fn testConfigTree(#[case] options: PhpArray, #[case] expected_result: Value) {
    assert!(phpunit_equals(&expected_result, &processed(options)));
}

#[rstest]
#[case::data_set_0(true, expected(true, false, false, DEFAULT_EXCLUDED_AJAX_PATHS))]
#[case::data_set_1(false, expected(false, false, false, DEFAULT_EXCLUDED_AJAX_PATHS))]
fn testConfigTreeUsingInterceptRedirects(
    #[case] intercept_redirects: bool,
    #[case] expected_result: Value,
) {
    assert!(phpunit_equals(
        &expected_result,
        &processed(php_array!["intercept_redirects" => intercept_redirects])
    ));
}
