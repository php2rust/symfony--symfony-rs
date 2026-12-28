//! Port of TextDescriptorTest.php: the tests of
//! AbstractDescriptorTestCase.php with the `TextDescriptor`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Console/Descriptor/TextDescriptorTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_form::console::descriptor::TextDescriptor;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use php2rs_rustfony_form::resolved_form_type::ResolvedFormType;
use symfony_options_resolver::OptionsResolver;

use super::abstract_descriptor_test_case::{
    Format, describe_option, describe_type, resolver_error, test_describe_defaults,
    test_describe_option, test_describe_resolved_form_type,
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

/// `new class extends AbstractType`, with markup in its block prefix and
/// its option.
#[derive(Debug)]
struct MarkupType;

impl FormTypeInterface for MarkupType {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\AbstractType@anonymous"
    }

    fn get_block_prefix(&self) -> String {
        "prefix<info>".to_owned()
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_required("opt<info>")
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn testDescribeResolvedFormTypeWithMarkup() -> TestResult {
    let display = describe_type(
        &mut TextDescriptor,
        ResolvedFormType::new(Arc::new(MarkupType), Vec::new(), None),
    )?;

    assert!(
        display.contains("(Block prefix: \"prefix<info>\")"),
        "{display}"
    );
    assert!(display.contains("opt<info> (required)"), "{display}");
    Ok(())
}

#[test]
fn testDescribeOptionWithMarkup() -> TestResult {
    for decorated in [false, true] {
        let resolver = OptionsResolver::new();
        resolver.set_default("opt<info>", "</error>")?;
        resolver.set_info("opt<info>", "Use <info>format</info>")?;

        let display = describe_option(&mut TextDescriptor, resolver, "opt<info>", decorated)?;

        for expected in ["(opt<info>)", "Use <info>format</info>", "</error>"] {
            assert!(display.contains(expected), "{expected}: {display}");
        }
    }
    Ok(())
}
