//! Port of FormFactoryBuilderTest.php.
//!
//! The test reads `FormFactory::$registry` by reflection: here with
//! `FormFactory::registry()`.
//!
//! Upstream: symfony/form Tests/FormFactoryBuilderTest.php

use std::sync::Arc;

use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;

use crate::fixtures::types::{FooType, NullFormTypeGuesser};

#[test]
fn testAddType() {
    let mut factory_builder = FormFactoryBuilder::new(false);
    factory_builder.add_type(Arc::new(FooType));

    let factory = factory_builder.get_form_factory();
    let extensions = factory.registry().get_extensions();

    assert_eq!(1, extensions.len());
    assert!(extensions[0].has_type(FooType::CLASS));
    assert!(extensions[0].get_type_guesser().expect("guesser").is_none());
}

#[test]
fn testAddTypeGuesser() {
    let mut factory_builder = FormFactoryBuilder::new(false);
    factory_builder.add_type_guesser(Arc::new(NullFormTypeGuesser));

    let factory = factory_builder.get_form_factory();
    let extensions = factory.registry().get_extensions();

    assert_eq!(1, extensions.len());
    assert!(extensions[0].get_type_guesser().expect("guesser").is_some());
}
