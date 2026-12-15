//! Port of JsonDescriptorTest.php: the tests of
//! AbstractDescriptorTestCase.php with the `JsonDescriptor`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Console/Descriptor/JsonDescriptorTest.php

use symfony_form::console::descriptor::JsonDescriptor;

use super::abstract_descriptor_test_case::{
    Format, test_describe_defaults, test_describe_option, test_describe_resolved_form_type,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn testDescribeDefaults() -> TestResult {
    test_describe_defaults(&mut JsonDescriptor, Format::Json)
}

#[test]
fn testDescribeResolvedFormType() -> TestResult {
    test_describe_resolved_form_type(&mut JsonDescriptor, Format::Json)
}

#[test]
fn testDescribeOption() -> TestResult {
    test_describe_option(&mut JsonDescriptor, Format::Json)
}
