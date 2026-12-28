//! Port of Symfony\Component\Form\Tests\Extension\DependencyInjection\DependencyInjectionExtensionTest.php.
//!
//! `new ContainerBuilder()` is an empty [`TypeContainer`], and each
//! `\ArrayIterator` of services a closure that gives them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/DependencyInjection/DependencyInjectionExtensionTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::dependency_injection::{
    DependencyInjectionExtension, Services, TypeContainer,
};
use php2rs_rustfony_form::form_extension_interface::FormExtensionInterface;
use php2rs_rustfony_form::form_type_extension_interface::{
    FormTypeExtensionInterface, FormTypeExtensionRef,
};
use php2rs_rustfony_form::form_type_guesser_chain::FormTypeGuesserChain;
use php2rs_rustfony_form::form_type_guesser_interface::FormTypeGuesserRef;
use php2rs_rustfony_form::form_type_interface::FormTypeRef;

const NS: &str = "Symfony\\Component\\Form\\Tests\\Extension\\DependencyInjection\\";

/// `new ContainerBuilder()`: no services.
struct EmptyContainer;

impl TypeContainer for EmptyContainer {
    fn has(&self, _: &str) -> bool {
        false
    }

    fn get(&self, id: &str) -> Result<FormTypeRef, Error> {
        Err(Error::new(
            php2rs_rustfony_form::exception::Class::InvalidArgument,
            format!("You have requested a non-existent service \"{id}\"."),
        ))
    }
}

macro_rules! type_extension {
    ($name:ident, [$($type_:literal),*]) => {
        struct $name;

        impl FormTypeExtensionInterface for $name {
            fn get_extended_types(&self) -> Vec<String> {
                vec![$($type_.to_owned()),*]
            }

            fn class(&self) -> &'static str {
                concat!(
                    "Symfony\\Component\\Form\\Tests\\Extension\\DependencyInjection\\",
                    stringify!($name)
                )
            }

            fn as_any(&self) -> &dyn Any {
                self
            }
        }
    };
}

type_extension!(TestTypeExtension, ["test"]);
type_extension!(OtherTypeExtension, ["other"]);
type_extension!(MultipleTypesTypeExtension, ["test", "other"]);

/// `new \ArrayIterator($services)`.
fn iterator<T: Clone + Send + Sync + 'static>(services: Vec<T>) -> Services<T> {
    Box::new(move || Ok(services.clone()))
}

fn same(expected: &[FormTypeExtensionRef], actual: &[FormTypeExtensionRef]) -> bool {
    expected.len() == actual.len() && expected.iter().zip(actual).all(|(a, b)| Arc::ptr_eq(a, b))
}

#[test]
fn testGetTypeExtensions() {
    let type_extension1: FormTypeExtensionRef = Arc::new(TestTypeExtension);
    let type_extension2: FormTypeExtensionRef = Arc::new(TestTypeExtension);
    let type_extension3: FormTypeExtensionRef = Arc::new(OtherTypeExtension);
    let type_extension4: FormTypeExtensionRef = Arc::new(MultipleTypesTypeExtension);

    let extensions = vec![
        (
            "test".to_owned(),
            iterator(vec![
                Arc::clone(&type_extension1),
                Arc::clone(&type_extension2),
                Arc::clone(&type_extension4),
            ]),
        ),
        (
            "other".to_owned(),
            iterator(vec![
                Arc::clone(&type_extension3),
                Arc::clone(&type_extension4),
            ]),
        ),
    ];

    let extension =
        DependencyInjectionExtension::new(Box::new(EmptyContainer), extensions, iterator(vec![]));

    assert!(extension.has_type_extensions("test"));
    assert!(extension.has_type_extensions("other"));
    assert!(!extension.has_type_extensions("unknown"));
    let test = extension.get_type_extensions("test").expect("test");
    assert!(same(
        &[
            type_extension1,
            type_extension2,
            Arc::clone(&type_extension4)
        ],
        &test
    ));
    let other = extension.get_type_extensions("other").expect("other");
    assert!(same(&[type_extension3, type_extension4], &other));
}

#[test]
fn testThrowExceptionForInvalidExtendedType() {
    let extensions = vec![(
        "unmatched".to_owned(),
        iterator(vec![Arc::new(TestTypeExtension) as FormTypeExtensionRef]),
    )];

    let extension =
        DependencyInjectionExtension::new(Box::new(EmptyContainer), extensions, iterator(vec![]));

    let Err(error) = extension.get_type_extensions("unmatched") else {
        panic!("an exception");
    };
    assert!(error.is_a("Symfony\\Component\\Form\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!(
            "The extended type \"unmatched\" specified for the type extension class \"{NS}TestTypeExtension\" does not match any of the actual extended types ([\"test\"])."
        ),
        error.message
    );
}

#[test]
fn testGetTypeGuesser() {
    let chain: FormTypeGuesserRef = Arc::new(FormTypeGuesserChain::new(Vec::new()));
    let extension = DependencyInjectionExtension::new(
        Box::new(EmptyContainer),
        Vec::new(),
        iterator(vec![chain]),
    );

    let guesser = extension
        .get_type_guesser()
        .expect("guesser")
        .expect("a guesser");
    assert!(guesser.as_any().is::<FormTypeGuesserChain>());
}

#[test]
fn testGetTypeGuesserReturnsNullWhenNoTypeGuessersHaveBeenConfigured() {
    let extension =
        DependencyInjectionExtension::new(Box::new(EmptyContainer), Vec::new(), iterator(vec![]));

    assert!(extension.get_type_guesser().expect("guesser").is_none());
}
