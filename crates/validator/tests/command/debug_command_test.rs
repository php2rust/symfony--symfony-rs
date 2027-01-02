//! Port of DebugCommandTest.php.
//!
//! Upstream: symfony/validator Tests/Command/DebugCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::Error;
use php2rs_rustfony_validator::command::DebugCommand;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::mapping::MetadataRef;
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::mapping::factory::{
    LazyLoadingMetadataFactory, MetadataFactoryInterface,
};
use php2rs_rustfony_validator::mapping::loader::AttributeLoader;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::common::TestResult;

const DUMMY_CLASS_ONE: &str = "Symfony\\Component\\Validator\\Tests\\Dummy\\DummyClassOne";

/// `['decorated' => false]`.
fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

/// `['class' => $class]`.
fn class_input(class: &str) -> PhpArray {
    let mut input = PhpArray::new();
    input.insert("class", Value::from(class));
    input
}

/// `new DebugCommand(new LazyLoadingMetadataFactory(new AttributeLoader()))`.
fn command_tester() -> Result<CommandTester, Box<dyn std::error::Error>> {
    crate::class_def::declare_fixtures();
    let command = DebugCommand::command(Arc::new(LazyLoadingMetadataFactory::new(Some(
        Arc::new(AttributeLoader::default()),
    ))))?;
    Ok(CommandTester::new(command))
}

#[test]
fn testOutputWithClassArgument() -> TestResult {
    let mut tester = command_tester()?;
    tester.execute(class_input(DUMMY_CLASS_ONE), undecorated())?;

    assert_eq!(
        tester.get_display(true)?,
        r#"
Symfony\Component\Validator\Tests\Dummy\DummyClassOne
-----------------------------------------------------

+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+
| Property      | Name                                               | Groups                 | Options                                                    |
+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+
| -             | Symfony\Component\Validator\Constraints\Expression | Default, DummyClassOne | [                                                          |
|               |                                                    |                        |   "expression" => "1 + 1 = 2",                             |
|               |                                                    |                        |   "message" => "This value is not valid.",                 |
|               |                                                    |                        |   "negate" => true,                                        |
|               |                                                    |                        |   "payload" => null,                                       |
|               |                                                    |                        |   "values" => []                                           |
|               |                                                    |                        | ]                                                          |
| code          | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "None",                             |
|               |                                                    |                        |   "autoMappingStrategy" => "None",                         |
|               |                                                    |                        |   "traversalStrategy" => "None"                            |
|               |                                                    |                        | ]                                                          |
| code          | Symfony\Component\Validator\Constraints\NotBlank   | Default, DummyClassOne | [                                                          |
|               |                                                    |                        |   "allowNull" => false,                                    |
|               |                                                    |                        |   "message" => "This value should not be blank.",          |
|               |                                                    |                        |   "normalizer" => null,                                    |
|               |                                                    |                        |   "payload" => null                                        |
|               |                                                    |                        | ]                                                          |
| email         | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "None",                             |
|               |                                                    |                        |   "autoMappingStrategy" => "None",                         |
|               |                                                    |                        |   "traversalStrategy" => "None"                            |
|               |                                                    |                        | ]                                                          |
| email         | Symfony\Component\Validator\Constraints\Email      | Default, DummyClassOne | [                                                          |
|               |                                                    |                        |   "message" => "This value is not a valid email address.", |
|               |                                                    |                        |   "mode" => null,                                          |
|               |                                                    |                        |   "normalizer" => null,                                    |
|               |                                                    |                        |   "payload" => null                                        |
|               |                                                    |                        | ]                                                          |
| dummyClassTwo | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "Cascade",                          |
|               |                                                    |                        |   "autoMappingStrategy" => "None",                         |
|               |                                                    |                        |   "traversalStrategy" => "Implicit"                        |
|               |                                                    |                        | ]                                                          |
+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+
"#
    );
    Ok(())
}

#[test]
fn testOutputWithPathArgument() -> TestResult {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/validator/Tests/Command/../Dummy");
    if !dir.is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return Ok(());
    }
    let mut tester = command_tester()?;
    tester.execute(class_input(&dir.to_string_lossy()), undecorated())?;

    assert_eq!(
        tester.get_display(true)?,
        r#"
Symfony\Component\Validator\Tests\Dummy\DummyClassOne
-----------------------------------------------------

+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+
| Property      | Name                                               | Groups                 | Options                                                    |
+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+
| -             | Symfony\Component\Validator\Constraints\Expression | Default, DummyClassOne | [                                                          |
|               |                                                    |                        |   "expression" => "1 + 1 = 2",                             |
|               |                                                    |                        |   "message" => "This value is not valid.",                 |
|               |                                                    |                        |   "negate" => true,                                        |
|               |                                                    |                        |   "payload" => null,                                       |
|               |                                                    |                        |   "values" => []                                           |
|               |                                                    |                        | ]                                                          |
| code          | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "None",                             |
|               |                                                    |                        |   "autoMappingStrategy" => "None",                         |
|               |                                                    |                        |   "traversalStrategy" => "None"                            |
|               |                                                    |                        | ]                                                          |
| code          | Symfony\Component\Validator\Constraints\NotBlank   | Default, DummyClassOne | [                                                          |
|               |                                                    |                        |   "allowNull" => false,                                    |
|               |                                                    |                        |   "message" => "This value should not be blank.",          |
|               |                                                    |                        |   "normalizer" => null,                                    |
|               |                                                    |                        |   "payload" => null                                        |
|               |                                                    |                        | ]                                                          |
| email         | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "None",                             |
|               |                                                    |                        |   "autoMappingStrategy" => "None",                         |
|               |                                                    |                        |   "traversalStrategy" => "None"                            |
|               |                                                    |                        | ]                                                          |
| email         | Symfony\Component\Validator\Constraints\Email      | Default, DummyClassOne | [                                                          |
|               |                                                    |                        |   "message" => "This value is not a valid email address.", |
|               |                                                    |                        |   "mode" => null,                                          |
|               |                                                    |                        |   "normalizer" => null,                                    |
|               |                                                    |                        |   "payload" => null                                        |
|               |                                                    |                        | ]                                                          |
| dummyClassTwo | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "Cascade",                          |
|               |                                                    |                        |   "autoMappingStrategy" => "None",                         |
|               |                                                    |                        |   "traversalStrategy" => "Implicit"                        |
|               |                                                    |                        | ]                                                          |
+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+

Symfony\Component\Validator\Tests\Dummy\DummyClassTwo
-----------------------------------------------------

+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+
| Property      | Name                                               | Groups                 | Options                                                    |
+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+
| -             | Symfony\Component\Validator\Constraints\Expression | Default, DummyClassTwo | [                                                          |
|               |                                                    |                        |   "expression" => "1 + 1 = 2",                             |
|               |                                                    |                        |   "message" => "This value is not valid.",                 |
|               |                                                    |                        |   "negate" => true,                                        |
|               |                                                    |                        |   "payload" => null,                                       |
|               |                                                    |                        |   "values" => []                                           |
|               |                                                    |                        | ]                                                          |
| code          | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "None",                             |
|               |                                                    |                        |   "autoMappingStrategy" => "None",                         |
|               |                                                    |                        |   "traversalStrategy" => "None"                            |
|               |                                                    |                        | ]                                                          |
| code          | Symfony\Component\Validator\Constraints\NotBlank   | Default, DummyClassTwo | [                                                          |
|               |                                                    |                        |   "allowNull" => false,                                    |
|               |                                                    |                        |   "message" => "This value should not be blank.",          |
|               |                                                    |                        |   "normalizer" => null,                                    |
|               |                                                    |                        |   "payload" => null                                        |
|               |                                                    |                        | ]                                                          |
| email         | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "None",                             |
|               |                                                    |                        |   "autoMappingStrategy" => "None",                         |
|               |                                                    |                        |   "traversalStrategy" => "None"                            |
|               |                                                    |                        | ]                                                          |
| email         | Symfony\Component\Validator\Constraints\Email      | Default, DummyClassTwo | [                                                          |
|               |                                                    |                        |   "message" => "This value is not a valid email address.", |
|               |                                                    |                        |   "mode" => null,                                          |
|               |                                                    |                        |   "normalizer" => null,                                    |
|               |                                                    |                        |   "payload" => null                                        |
|               |                                                    |                        | ]                                                          |
| dummyClassOne | property options                                   |                        | [                                                          |
|               |                                                    |                        |   "cascadeStrategy" => "None",                             |
|               |                                                    |                        |   "autoMappingStrategy" => "Disabled",                     |
|               |                                                    |                        |   "traversalStrategy" => "None"                            |
|               |                                                    |                        | ]                                                          |
+---------------+----------------------------------------------------+------------------------+------------------------------------------------------------+
"#
    );
    Ok(())
}

#[test]
fn testOutputWithInvalidClassArgument() -> TestResult {
    let command = DebugCommand::command(Arc::new(LazyLoadingMetadataFactory::new(None)))?;
    let mut tester = CommandTester::new(command);
    tester.execute(class_input("App\\NotFoundResource"), undecorated())?;

    let display = tester.get_display(true)?;
    assert!(
        display
            .contains(r#"Neither class nor path were found with "App\NotFoundResource" argument."#),
        "{display}"
    );
    Ok(())
}

#[test]
fn testOutputWithPathArgumentAndClassInComment() -> TestResult {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/validator/Tests/Command/../Fixtures/DebugCommand");
    if !dir.is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return Ok(());
    }
    let mut tester = command_tester()?;
    let status = tester.execute(class_input(&dir.to_string_lossy()), undecorated())?;

    assert_eq!(status, 0);
    let display = tester.get_display(true)?;
    assert!(
        display.contains(
            "Symfony\\Component\\Validator\\Tests\\Fixtures\\DebugCommand\\DocumentedClass\n"
        ),
        "{display}"
    );
    assert!(
        display.contains("| name     | Symfony\\Component\\Validator\\Constraints\\NotBlank   | Default, DocumentedClass |"),
        "{display}"
    );
    Ok(())
}

/// A factory that gives one metadata.
struct StubFactory(MetadataRef);

impl MetadataFactoryInterface for StubFactory {
    fn get_metadata_for(&self, _value: &Value) -> Result<MetadataRef, Error> {
        Ok(self.0.clone())
    }

    fn has_metadata_for(&self, _value: &Value) -> bool {
        false
    }
}

#[test]
fn testOutputKeepsTextThatLooksLikeStyleTags() -> TestResult {
    crate::class_def::declare_fixtures();
    let mut metadata = ClassMetadata::new(DUMMY_CLASS_ONE);
    metadata.add_property_constraint(
        "code",
        Arc::new(NotNull::new(Some("<info>foo</info>"), Common::default())),
    )?;

    let factory = StubFactory(SharedClassMetadata::new(metadata));
    let mut tester = CommandTester::new(DebugCommand::command(Arc::new(factory))?);
    tester.execute(class_input(DUMMY_CLASS_ONE), undecorated())?;

    let display = tester.get_display(true)?;
    assert!(
        display.contains(r#""message" => "<info>foo</info>""#),
        "{display}"
    );
    Ok(())
}
