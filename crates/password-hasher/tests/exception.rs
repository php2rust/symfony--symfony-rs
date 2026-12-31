//! An error of the component as a PHP exception.
//!
//! Upstream: none

use php2rs_rustfony_password_hasher::exception::Error;

#[test]
fn an_error_keeps_its_class_and_message() {
    let thrown = Error::invalid_password().to_thrown();
    let class = "Symfony\\Component\\PasswordHasher\\Exception\\InvalidPasswordException";
    assert_eq!(
        (class, "Invalid password."),
        (
            thrown.class.as_str(),
            thrown.message.to_string_lossy().as_ref()
        )
    );
}
