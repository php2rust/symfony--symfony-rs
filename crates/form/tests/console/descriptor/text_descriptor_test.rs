//! Port of TextDescriptorTest.php: the tests of
//! AbstractDescriptorTestCase.php with the `TextDescriptor`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Console/Descriptor/TextDescriptorTest.php

use symfony_form::console::descriptor::TextDescriptor;

use super::abstract_descriptor_test_case::{
    Format, test_describe_defaults, test_describe_option, test_describe_resolved_form_type,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn testDescribeDefaults() -> TestResult {
    test_describe_defaults(&mut TextDescriptor, Format::Txt)
}

#[test]
fn testDescribeResolvedFormType() -> TestResult {
    test_describe_resolved_form_type(&mut TextDescriptor, Format::Txt)
}

#[test]
fn testDescribeOption() -> TestResult {
    test_describe_option(&mut TextDescriptor, Format::Txt)
}
