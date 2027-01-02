//! DebugCommandTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Command/DebugCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::command::debug_command::DebugCommand;
use php2rs_rustfony_serializer::mapping::factory::{
    ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::mapping::{AttributeMetadata, ClassMetadata};
use php2rs_rustfony_serializer::{ClassOrObject, Result};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::{declared, fixtures};

/// `new DebugCommand(new ClassMetadataFactory(new AttributeLoader()))`,
/// executed with `class` undecorated: `getDisplay(true)`.
fn display(class: &str) -> String {
    declared::declare();
    fixtures::declare_dummy_classes();
    let factory = ClassMetadataFactory::new(Arc::new(AttributeLoader::default()));
    display_of(Arc::new(factory), class)
}

/// The same with another metadata factory.
fn display_of(factory: Arc<dyn ClassMetadataFactoryInterface>, class: &str) -> String {
    let command = DebugCommand::command(factory).unwrap();
    let mut tester = CommandTester::new(command);
    let mut input = PhpArray::new();
    input.insert("class", Value::string(class));
    tester
        .execute(
            input,
            ExecuteOptions {
                decorated: Some(false),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    tester.get_display(true).unwrap()
}

#[test]
fn testOutputWithClassArgument() {
    assert_eq!(
        concat!(
            "\n",
            "Symfony\\Component\\Serializer\\Tests\\Dummy\\DummyClassOne\n",
            "------------------------------------------------------\n",
            "\n",
            "+----------+-----------------------------------+\n",
            "| Property | Options                           |\n",
            "+----------+-----------------------------------+\n",
            "| code     | [                                 |\n",
            "|          |   \"groups\" => [                   |\n",
            "|          |     \"book:read\",                  |\n",
            "|          |     \"book:write\"                  |\n",
            "|          |   ],                              |\n",
            "|          |   \"maxDepth\" => 1,                |\n",
            "|          |   \"serializedNames\" => [          |\n",
            "|          |     \"*\" => \"identifier\"           |\n",
            "|          |   ],                              |\n",
            "|          |   \"serializedPaths\" => [],        |\n",
            "|          |   \"ignore\" => true,               |\n",
            "|          |   \"normalizationContexts\" => [    |\n",
            "|          |     \"*\" => [                      |\n",
            "|          |       \"groups\" => [               |\n",
            "|          |         \"book:read\"               |\n",
            "|          |       ]                           |\n",
            "|          |     ]                             |\n",
            "|          |   ],                              |\n",
            "|          |   \"denormalizationContexts\" => [  |\n",
            "|          |     \"*\" => [                      |\n",
            "|          |       \"groups\" => [               |\n",
            "|          |         \"book:write\"              |\n",
            "|          |       ]                           |\n",
            "|          |     ]                             |\n",
            "|          |   ]                               |\n",
            "|          | ]                                 |\n",
            "| name     | [                                 |\n",
            "|          |   \"groups\" => [],                 |\n",
            "|          |   \"maxDepth\" => null,             |\n",
            "|          |   \"serializedNames\" => [],        |\n",
            "|          |   \"serializedPaths\" => [          |\n",
            "|          |     \"*\" => \"[data][name]\"         |\n",
            "|          |   ],                              |\n",
            "|          |   \"ignore\" => false,              |\n",
            "|          |   \"normalizationContexts\" => [],  |\n",
            "|          |   \"denormalizationContexts\" => [] |\n",
            "|          | ]                                 |\n",
            "+----------+-----------------------------------+\n",
        ),
        display(fixtures::DUMMY_CLASS_ONE)
    );
}

#[test]
fn testOutputWithDiscriminatorMapClass() {
    assert_eq!(
        concat!(
            "\n",
            "Symfony\\Component\\Serializer\\Tests\\Dummy\\DummyClassWithDiscriminatorMap\n",
            "-----------------------------------------------------------------------\n",
            "\n",
            "+----------+------------------------------------------------------------------------+\n",
            "| Property | Options                                                                |\n",
            "+----------+------------------------------------------------------------------------+\n",
            "| type     | [                                                                      |\n",
            "|          |   \"groups\" => [],                                                      |\n",
            "|          |   \"maxDepth\" => null,                                                  |\n",
            "|          |   \"serializedNames\" => [],                                             |\n",
            "|          |   \"serializedPaths\" => [],                                             |\n",
            "|          |   \"ignore\" => false,                                                   |\n",
            "|          |   \"normalizationContexts\" => [],                                       |\n",
            "|          |   \"denormalizationContexts\" => [],                                     |\n",
            "|          |   \"discriminatorMap\" => [                                              |\n",
            "|          |     \"one\" => \"Symfony\\Component\\Serializer\\Tests\\Dummy\\DummyClassOne\", |\n",
            "|          |     \"two\" => \"Symfony\\Component\\Serializer\\Tests\\Dummy\\DummyClassTwo\"  |\n",
            "|          |   ]                                                                    |\n",
            "|          | ]                                                                      |\n",
            "+----------+------------------------------------------------------------------------+\n",
        ),
        display(&declared::class("Dummy\\DummyClassWithDiscriminatorMap"))
    );
}

#[test]
fn testOutputWithInvalidClassArgument() {
    assert!(
        display("App\\NotFoundResource")
            .contains("[ERROR] Class \"App\\NotFoundResource\" was not found.")
    );
}

/// The stub factory: the metadata of `\stdClass` with a serialized name
/// that looks like a style tag.
struct TagFactory;

impl ClassMetadataFactoryInterface for TagFactory {
    fn get_metadata_for(&self, _: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        let mut attribute_metadata = AttributeMetadata::new("foo");
        attribute_metadata.set_serialized_name(Some("<info>foo</info>".to_owned()));
        let mut class_metadata = ClassMetadata::new("stdClass", None);
        class_metadata.add_attribute_metadata(attribute_metadata);
        Ok(Arc::new(class_metadata))
    }

    fn has_metadata_for(&self, _: ClassOrObject<'_>) -> bool {
        false
    }
}

#[test]
fn testOutputKeepsTextThatLooksLikeStyleTags() {
    assert!(display_of(Arc::new(TagFactory), "stdClass").contains("\"<info>foo</info>\""));
}
