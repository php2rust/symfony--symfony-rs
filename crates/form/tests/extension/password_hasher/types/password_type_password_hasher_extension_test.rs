//! Port of Symfony\Component\Form\Tests\Extension\PasswordHasher\Type\PasswordTypePasswordHasherExtensionTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/PasswordHasher/Type/PasswordTypePasswordHasherExtensionTest.php

use std::sync::Arc;

use php_value::{PhpArray, Thrown, Value};
use symfony_form::abstract_extension::AbstractExtension;
use symfony_form::exception::Error;
use symfony_form::extension::core::core_extension::CoreLoader;
use symfony_form::extension::core::types::{
    form_type, integer_type, password_type, repeated_type, text_type,
};
use symfony_form::extension::password_hasher::{PasswordHasherListener, password_hasher_extension};
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_event::listener;
use symfony_form::form_factory_builder::FormFactoryBuilder;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::{Callable, form_events};
use symfony_password_hasher::hasher::message_digest_password_hasher::MessageDigestPasswordHasher;
use symfony_password_hasher::password_hasher_interface::MAX_PASSWORD_LENGTH;
use symfony_password_hasher::{HasherConfig, PasswordHasherFactory, UserPasswordHasher};

use crate::common::assert_exception;
use crate::fixtures::user::{RepeatedPasswordField, USER, User};

/// `md5('PlainPassword')` as `MessageDigestPasswordHasher('md5', false)`
/// hashes it.
const HASHED_PASSWORD: &str = "ec2d1846a8e988d344750b904739e19b";

/// `setUp()`: the factory with the core extension and
/// `PasswordHasherExtension` over a `UserPasswordHasher` that hashes
/// `User` passwords with MD5.
fn factory() -> FormFactoryRef {
    factory_and_listener().0
}

/// [`factory`] and `$this->passwordHasherListener`.
fn factory_and_listener() -> (FormFactoryRef, Arc<PasswordHasherListener>) {
    User::register();
    let password_hasher = UserPasswordHasher::new(Arc::new(PasswordHasherFactory::new([(
        USER,
        HasherConfig::Hasher(Arc::new(MessageDigestPasswordHasher::new(
            "md5", false, 5000,
        ))),
    )])));
    let mut builder = FormFactoryBuilder::new(true);
    builder.add_extension(Arc::new(AbstractExtension::new(CoreLoader::new(
        None, None, None,
    ))));
    let listener = Arc::new(PasswordHasherListener::new(Arc::new(password_hasher), None));
    builder.add_extension(Arc::new(password_hasher_extension(Arc::clone(&listener))));
    builder.add_type(Arc::new(RepeatedPasswordField));
    (builder.get_form_factory(), listener)
}

/// A builder over `user` with the unmapped field `plainPassword`, hashed
/// into `password`.
fn plain_password_builder(
    factory: &FormFactoryRef,
    user: &Value,
) -> Result<Arc<dyn FormBuilderInterface>, Error> {
    let builder = factory.create_builder(form_type::CLASS, user.clone(), PhpArray::new())?;
    builder.add(
        BuilderChild::from("plainPassword"),
        Some(password_type::CLASS),
        options(&[
            ("hash_property_path", Value::from("password")),
            ("mapped", Value::Bool(false)),
        ]),
    )?;
    Ok(builder)
}

/// Submits `PlainPassword` for a new user: the password is hashed.
fn assert_hashes_the_next_password(factory: &FormFactoryRef) -> Result<(), Error> {
    let user = User::object();
    plain_password_builder(factory, &user)?.get_form()?.submit(
        Value::Array(options(&[("plainPassword", Value::from("PlainPassword"))])),
        true,
    )?;

    assert_eq!(Value::from(HASHED_PASSWORD), User::get_password(&user));
    Ok(())
}

fn options(entries: &[(&str, Value)]) -> PhpArray {
    let mut options = PhpArray::new();
    for (key, value) in entries {
        options.insert(*key, value.clone());
    }
    options
}

#[test]
fn testPasswordHashSuccess() -> Result<(), Error> {
    let factory = factory();
    let user = User::object();

    let plain_password = "PlainPassword";

    assert!(User::get_password(&user).is_null());

    let builder = factory.create_builder(form_type::CLASS, user.clone(), PhpArray::new())?;
    builder.add(
        BuilderChild::from("plainPassword"),
        Some(password_type::CLASS),
        options(&[
            ("hash_property_path", Value::from("password")),
            ("mapped", Value::Bool(false)),
        ]),
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(options(&[("plainPassword", Value::from(plain_password))])),
        true,
    )?;

    assert!(form.is_valid()?);
    assert!(User::get_password(&user).identical(&Value::from(HASHED_PASSWORD)));
    Ok(())
}

#[test]
fn testResetDiscardsThePasswordsOfAnInterruptedSubmission() -> Result<(), Error> {
    let (factory, password_hasher_listener) = factory_and_listener();
    let interrupted_user = User::object();
    let builder = plain_password_builder(&factory, &interrupted_user)?;
    builder.add(
        BuilderChild::from("nickname"),
        Some(text_type::CLASS),
        options(&[("mapped", Value::Bool(false))]),
    )?;
    builder.get("nickname")?.add_event_listener(
        form_events::POST_SUBMIT,
        listener(|_| {
            Err(Error::php(Thrown::new(
                "RuntimeException",
                "Interrupted.",
                0,
            )))
        }),
        0,
    )?;

    assert_exception(
        r"\RuntimeException",
        builder.get_form()?.submit(
            Value::Array(options(&[
                ("plainPassword", Value::from("FirstPassword")),
                ("nickname", Value::from("first")),
            ])),
            true,
        ),
    );

    password_hasher_listener.reset();

    assert_hashes_the_next_password(&factory)?;
    assert!(User::get_password(&interrupted_user).is_null());
    Ok(())
}

#[test]
fn testPasswordThatFailedToHashIsNotHashedAgain() -> Result<(), Error> {
    let factory = factory();
    let too_long = "a".repeat(MAX_PASSWORD_LENGTH + 1);

    assert_exception(
        r"Symfony\Component\PasswordHasher\Exception\InvalidPasswordException",
        plain_password_builder(&factory, &User::object())?
            .get_form()?
            .submit(
                Value::Array(options(&[("plainPassword", Value::from(too_long))])),
                true,
            ),
    );

    assert_hashes_the_next_password(&factory)
}

#[test]
fn testPasswordHashSkippedWithEmptyPassword() -> Result<(), Error> {
    let factory = factory();
    let old_hashed_password = "PreviousHashedPassword";

    let user = User::object();
    User::set_password(&user, old_hashed_password);

    assert!(User::get_password(&user).identical(&Value::from(old_hashed_password)));

    let builder = factory.create_builder(form_type::CLASS, user.clone(), PhpArray::new())?;
    builder.add(
        BuilderChild::from("plainPassword"),
        Some(password_type::CLASS),
        options(&[
            ("hash_property_path", Value::from("password")),
            ("mapped", Value::Bool(false)),
            ("required", Value::Bool(false)),
        ]),
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(options(&[("plainPassword", Value::from(""))])),
        true,
    )?;

    assert!(form.is_valid()?);
    assert!(User::get_password(&user).identical(&Value::from(old_hashed_password)));
    Ok(())
}

#[test]
fn testPasswordHashSuccessWithEmptyData() -> Result<(), Error> {
    let factory = factory();
    let user = User::object();

    let plain_password = "PlainPassword";

    assert!(User::get_password(&user).is_null());

    let empty_data_user = user.clone();
    let builder = factory.create_builder(
        form_type::CLASS,
        Value::Null,
        options(&[
            ("data_class", Value::from(USER)),
            (
                "empty_data",
                Callable::new(move |_| Ok(empty_data_user.clone())).to_value(),
            ),
        ]),
    )?;
    builder.add(
        BuilderChild::from("plainPassword"),
        Some(password_type::CLASS),
        options(&[
            ("hash_property_path", Value::from("password")),
            ("mapped", Value::Bool(false)),
        ]),
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(options(&[("plainPassword", Value::from(plain_password))])),
        true,
    )?;

    assert!(form.is_valid()?);
    assert!(User::get_password(&user).identical(&Value::from(HASHED_PASSWORD)));
    Ok(())
}

/// `provideRepeatedPasswordField()`.
fn provide_repeated_password_field() -> Vec<(&'static str, PhpArray)> {
    vec![
        // 'RepeatedType'
        (
            repeated_type::CLASS,
            options(&[
                ("type", Value::from(password_type::CLASS)),
                (
                    "first_options",
                    Value::Array(options(&[("hash_property_path", Value::from("password"))])),
                ),
                ("mapped", Value::Bool(false)),
            ]),
        ),
        // 'RepeatedType child'
        (RepeatedPasswordField::CLASS, PhpArray::new()),
    ]
}

#[test]
fn testRepeatedPasswordField() -> Result<(), Error> {
    for (type_, field_options) in provide_repeated_password_field() {
        repeated_password_field(type_, field_options)?;
    }
    Ok(())
}

fn repeated_password_field(type_: &str, field_options: PhpArray) -> Result<(), Error> {
    let factory = factory();
    let user = User::object();

    let plain_password = "PlainPassword";

    assert!(User::get_password(&user).is_null());

    let builder = factory.create_builder(form_type::CLASS, user.clone(), PhpArray::new())?;
    builder.add(
        BuilderChild::from("plainPassword"),
        Some(type_),
        field_options,
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(options(&[(
            "plainPassword",
            Value::Array(options(&[
                ("first", Value::from(plain_password)),
                ("second", Value::from(plain_password)),
            ])),
        )])),
        true,
    )?;

    assert!(form.is_valid()?);
    assert!(User::get_password(&user).identical(&Value::from(HASHED_PASSWORD)));
    Ok(())
}

#[test]
fn testPasswordHashOnInvalidForm() -> Result<(), Error> {
    let factory = factory();
    let user = User::object();

    assert!(User::get_password(&user).is_null());

    let builder = factory.create_builder(form_type::CLASS, user.clone(), PhpArray::new())?;
    builder.add(
        BuilderChild::from("plainPassword"),
        Some(password_type::CLASS),
        options(&[
            ("hash_property_path", Value::from("password")),
            ("mapped", Value::Bool(false)),
        ]),
    )?;
    builder.add(
        BuilderChild::from("integer"),
        Some(integer_type::CLASS),
        options(&[("mapped", Value::Bool(false))]),
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(options(&[
            ("plainPassword", Value::from("PlainPassword")),
            ("integer", Value::from("text")),
        ])),
        true,
    )?;

    assert!(!form.is_valid()?);
    assert!(User::get_password(&user).is_null());
    Ok(())
}

#[test]
fn testPasswordHashOnInvalidData() -> Result<(), Error> {
    let factory = factory();
    let builder = factory.create_builder(
        form_type::CLASS,
        Value::Array(PhpArray::new()),
        PhpArray::new(),
    )?;
    builder.add(
        BuilderChild::from("plainPassword"),
        Some(password_type::CLASS),
        options(&[
            ("hash_property_path", Value::from("password")),
            ("mapped", Value::Bool(false)),
        ]),
    )?;
    let form = builder.get_form()?;

    let result = form.submit(
        Value::Array(options(&[("plainPassword", Value::from("PlainPassword"))])),
        true,
    );
    let message = match &result {
        Err(error) => error.to_thrown().message.to_string_lossy().into_owned(),
        Ok(()) => String::new(),
    };
    assert_exception("InvalidConfigurationException", result);
    assert_eq!(
        message,
        "The \"hash_property_path\" option only supports \"Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface\" objects, \"array\" given."
    );
    Ok(())
}

#[test]
fn testPasswordHashOnMappedFieldForbidden() -> Result<(), Error> {
    let factory = factory();
    let builder = factory.create_builder(form_type::CLASS, User::object(), PhpArray::new())?;
    builder.add(
        BuilderChild::from("password"),
        Some(password_type::CLASS),
        options(&[
            ("hash_property_path", Value::from("password")),
            ("mapped", Value::Bool(true)),
        ]),
    )?;
    let form = builder.get_form()?;

    let result = form.submit(
        Value::Array(options(&[("password", Value::from("PlainPassword"))])),
        true,
    );
    let message = match &result {
        Err(error) => error.to_thrown().message.to_string_lossy().into_owned(),
        Ok(()) => String::new(),
    };
    assert_exception("InvalidConfigurationException", result);
    assert_eq!(
        message,
        "The \"hash_property_path\" option cannot be used on mapped field."
    );
    Ok(())
}
