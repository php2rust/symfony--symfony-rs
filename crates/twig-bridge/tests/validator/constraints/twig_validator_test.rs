//! Port of Tests/Validator/Constraints/TwigValidatorTest.php. The
//! environment is a `twig` service ([`EnvironmentObject`]) over an empty
//! loader, with the two filters in an extension (upstream adds them with
//! `addFilter()`).
//!
//! Upstream: symfony/twig-bridge Tests/Validator/Constraints/TwigValidatorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's extensions are shared as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use rstest::rstest;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject, FilesystemLoaderObject};
use symfony_twig_bridge::validator::constraints::{Twig, TwigValidator};
use symfony_validator::constraint_validator_factory::ConstraintValidatorRef;
use symfony_validator::constraints::Common;
use symfony_validator::test::ConstraintValidatorTestCase;
use twig::TwigCallable;
use twig::callable::DeprecatedCallableInfo;
use twig::extension::Extension;
use twig::util::callable_arguments::Parameter;

/// The filters `createValidator()` adds: `humanize_filter` and
/// `deprecated_filter` (`['deprecation_info' => new
/// DeprecatedCallableInfo('foo/bar', '1.1')]`).
struct FiltersExtension;

impl Extension for FiltersExtension {
    fn name(&self) -> &'static str {
        "FiltersExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::filter("humanize_filter", Some("static fn ($v) => $v"))
                .rust("::identity", vec![Parameter::required("v")]),
            TwigCallable::filter("deprecated_filter", Some("static fn ($v) => $v"))
                .rust("::identity", vec![Parameter::required("v")])
                .deprecated(DeprecatedCallableInfo::new("foo/bar", "1.1")),
        ]
    }
}

/// `createValidator()`.
fn create_validator() -> ConstraintValidatorRef {
    let loader = FilesystemLoaderObject::new(Vec::new(), None).unwrap();
    let environment = EnvironmentObject::new(Value::Object(Arc::new(loader)), PhpArray::new());
    environment
        .add_extension(Arc::new(ExtensionObject::new("FiltersExtension", || {
            Ok(Rc::new(FiltersExtension))
        })))
        .unwrap();
    Arc::new(TwigValidator::new(environment))
}

/// `getValidValues()`.
#[rstest]
#[case::variable("Hello {{ name }}")]
#[case::if_else("{% if condition %}Yes{% else %}No{% endif %}")]
#[case::comment("{# Comment #}")]
#[case::filter("Hello {{ \"world\"|upper }}")]
#[case::for_loop("{% for i in 1..3 %}Item {{ i }}{% endfor %}")]
#[case::added_filter("{{ name|humanize_filter }}")]
fn testTwigIsValid(#[case] value: &str) {
    let mut test = ConstraintValidatorTestCase::new(create_validator);

    test.validate_with(value, &Twig::default()).unwrap();

    test.assert_no_violation();
}

/// `getInvalidValues()` (twig-rs reports the column of syntax errors, as
/// Twig 3.28 does).
#[rstest]
// Invalid syntax example (missing end tag)
#[case::missing_end_tag("{% if condition %}Oops", "Unexpected end of template at line 1.", 1)]
// Another syntax error example (unclosed variable)
#[case::unclosed_variable(
    "Hello {{ name",
    "Unexpected token \"end of template\" (\"end of print statement\" expected) at line 1 column 14.",
    1
)]
// Unknown filter error
#[case::unknown_filter(
    "Hello {{ name|unknown_filter }}",
    "Unknown \"unknown_filter\" filter at line 1.",
    1
)]
// Invalid variable syntax
#[case::invalid_variable(
    "Hello {{ .name }}",
    "Unexpected token \"operator\" of value \".\" at line 1.",
    1
)]
fn testInvalidValues(#[case] value: &str, #[case] message: &str, #[case] line: i64) {
    let mut test = ConstraintValidatorTestCase::new(create_validator);
    let constraint = Twig::new(Some("myMessageTest"), None, Common::default());

    test.validate_with(value, &constraint).unwrap();

    test.build_violation("myMessageTest")
        .set_parameter("{{ error }}", message)
        .set_parameter("{{ line }}", line)
        .set_code(Twig::INVALID_TWIG_ERROR)
        .assert_raised();
}

/// When deprecations are skipped by the validator, the testsuite reporter
/// will catch them so we need to mark the test as ignoring deprecations.
#[test]
fn testTwigWithSkipDeprecation() {
    let mut test = ConstraintValidatorTestCase::new(create_validator);
    let constraint = Twig::new(None, Some(true), Common::default());

    let ((), _deprecations) = symfony_deprecation_contracts::collect(|| {
        test.validate_with("{{ name|deprecated_filter }}", &constraint)
            .unwrap();
    });

    test.assert_no_violation();
}

#[test]
fn testTwigWithoutSkipDeprecation() {
    let mut test = ConstraintValidatorTestCase::new(create_validator);
    let constraint = Twig::new(None, Some(false), Common::default());

    test.validate_with("{{ name|deprecated_filter }}", &constraint)
        .unwrap();

    test.build_violation(constraint.message.as_str())
        .set_parameter(
            "{{ error }}",
            "Since foo/bar 1.1: Twig Filter \"deprecated_filter\" is deprecated.",
        )
        .set_parameter("{{ line }}", 0)
        .set_code(Twig::INVALID_TWIG_ERROR)
        .assert_raised();
}
