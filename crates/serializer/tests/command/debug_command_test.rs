//! DebugCommandTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Command/DebugCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::command::debug_command::DebugCommand;
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactory;
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::{declared, fixtures};

/// `new DebugCommand(new ClassMetadataFactory(new AttributeLoader()))`,
/// executed with `class` undecorated: `getDisplay(true)`.
fn display(class: &str) -> String {
    declared::declare();
    fixtures::declare_dummy_classes();
    let command = DebugCommand::command(Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    ))))
    .unwrap();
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
