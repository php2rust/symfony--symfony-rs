//! A user class of an application that is a PHP object: the session and the
//! password hashers know it.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::{Classes, declare_class};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};
use php2rs_rustfony_security_core::php::unserialize_session;
use php2rs_rustfony_security_core::user::password_user::PasswordUser;
use php2rs_rustfony_security_core::user::user_interface::PasswordAuthenticatedUserInterface;
use php2rs_rustfony_security_core::user::{UserInterface, UserRef};
use rstest::rstest;
use symfony_password_hasher::user::UserObject as _;

const CLASS: &str = "App\\Entity\\Customer";

/// `class Customer implements CustomerInterface`.
#[derive(Debug)]
struct Customer;

impl PhpObject for Customer {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "App\\Entity\\CustomerInterface"
    }
}

/// The customer as a user of the component.
#[derive(Debug)]
struct CustomerUser(Object);

impl PhpObject for CustomerUser {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl UserInterface for CustomerUser {
    fn get_roles(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_user_identifier(&self) -> String {
        "anna".to_owned()
    }

    fn object(&self) -> Option<Object> {
        Some(Arc::clone(&self.0))
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl PasswordAuthenticatedUserInterface for CustomerUser {
    fn get_password(&self) -> Option<String> {
        None
    }
}

/// `password_hashers: { App\Entity\CustomerInterface: auto }`.
#[rstest]
#[case::own_interface("App\\Entity\\CustomerInterface", true)]
#[case::user_interface("Symfony\\Component\\Security\\Core\\User\\UserInterface", true)]
#[case::other_interface("App\\Entity\\AdminInterface", false)]
fn a_password_hasher_finds_the_interface_of_the_user(#[case] interface: &str, #[case] is: bool) {
    let user: UserRef = Arc::new(CustomerUser(Arc::new(Customer)));
    let user = PasswordUser::of(&user).unwrap();
    assert_eq!(user.instance_of(interface), is);
}

#[test]
fn the_session_knows_a_declared_class() {
    declare_class(CLASS, Arc::new(|_| Ok(Arc::new(Customer) as Object)));
    let data = br#"O:19:"App\Entity\Customer":0:{}"#;
    let user = unserialize_session(data, &Classes::new()).unwrap();
    let is_customer = |user: &Value| user.as_object().is_some_and(|user| user.class() == CLASS);
    assert!(user.as_ref().is_some_and(is_customer));
}

/// The error of `ContextListener::handleUnserializeCallback()`.
#[test]
fn a_class_that_is_not_there_is_an_error() {
    let data = br#"O:11:"App\Missing":0:{}"#;
    let error = unserialize_session(data, &Classes::new()).unwrap_err();
    assert_eq!(
        (
            error.class.as_str(),
            &*error.message.to_string_lossy(),
            error.code
        ),
        (
            "ErrorException",
            "Class not found: App\\Missing",
            0x0373_13bc
        )
    );
}
