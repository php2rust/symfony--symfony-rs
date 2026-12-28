//! Port of AbstractExtensionTest.php.
//!
//! Upstream: symfony/form Tests/AbstractExtensionTest.php

use std::sync::Arc;

use php2rs_rustfony_form::abstract_extension::{AbstractExtension, ExtensionLoader};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_extension_interface::FormExtensionInterface;
use php2rs_rustfony_form::form_type_guesser_interface::FormTypeGuesserRef;
use php2rs_rustfony_form::form_type_interface::FormTypeRef;

use crate::fixtures::types::FooType;

/// `ConcreteExtension extends AbstractExtension`.
struct ConcreteLoader;

impl ExtensionLoader for ConcreteLoader {
    fn load_types(&self) -> Result<Vec<FormTypeRef>, Error> {
        Ok(vec![Arc::new(FooType)])
    }

    fn load_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        Ok(None)
    }
}

/// `new ConcreteExtension()`.
fn concrete_extension() -> AbstractExtension<ConcreteLoader> {
    AbstractExtension::new(ConcreteLoader)
}

#[test]
fn testHasType() {
    let loader = concrete_extension();
    assert!(loader.has_type("Symfony\\Component\\Form\\Tests\\Fixtures\\FooType"));
    assert!(!loader.has_type("foo"));
}

#[test]
fn testGetType() {
    let loader = concrete_extension();
    let type_ = loader
        .get_type("Symfony\\Component\\Form\\Tests\\Fixtures\\FooType")
        .expect("type");
    assert!(type_.as_any().is::<FooType>());
}
