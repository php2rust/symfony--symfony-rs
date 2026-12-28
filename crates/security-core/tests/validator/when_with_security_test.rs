//! Port of the upstream test `Tests/Validator/WhenWithSecurityTest.php`:
//! the `When` constraint evaluating the security functions through the
//! services, which is how the validator expression language uses the
//! provider.
//!
//! Upstream: symfony/security-core Tests/Validator/WhenWithSecurityTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_security_core::authentication::token::storage::TokenStorage;
use php2rs_rustfony_security_core::authorization::expression_language::ExpressionLanguageProvider;
use symfony_expression_language::ExpressionLanguage;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_validator::ConstraintRef;
use symfony_validator::constraint_validator_factory::{
    ConstraintValidatorFactory, ConstraintValidatorRef,
};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::constraints::when::{When, WhenOptions, WhenValidator};
use symfony_validator::validation::create_validator_builder;
use symfony_validator::validator::{Constraints, ValidatorInterface};

use crate::expression_language_provider_test::StubChecker;

/// The number of violations of `''` for `new When(expression:
/// 'is_granted("ROLE_ADMIN")', constraints: [new NotBlank()])`.
fn violations(is_granted: bool) -> usize {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::new(Parameters::default()).unwrap()));

    let provider = ExpressionLanguageProvider::new(
        Some(Arc::new(StubChecker(is_granted))),
        Some(Arc::new(TokenStorage::new())),
    )
    .with_request_stack(request_stack);
    let mut expression_language = ExpressionLanguage::new();
    expression_language.register_provider(&provider).unwrap();

    let when_validator: ConstraintValidatorRef =
        Arc::new(WhenValidator::with_language(Arc::new(expression_language)));
    let factory = ConstraintValidatorFactory::new([(
        "Symfony\\Component\\Validator\\Constraints\\WhenValidator".to_owned(),
        when_validator,
    )]);
    let mut builder = create_validator_builder();
    builder.set_constraint_validator_factory(Arc::new(factory));

    let not_blank: ConstraintRef = Arc::new(NotBlank::new(NotBlankOptions::default()));
    let when = When::new(
        "is_granted(\"ROLE_ADMIN\")",
        Some(vec![not_blank.into()]),
        WhenOptions::default(),
    )
    .unwrap();
    builder
        .get_validator()
        .validate(
            &Value::from(""),
            Some(Constraints::One(Arc::new(when))),
            None,
        )
        .unwrap()
        .iter()
        .count()
}

#[test]
fn testConstraintIsAppliedWhenGranted() {
    assert_eq!(1, violations(true));
}

#[test]
fn testConstraintIsSkippedWhenNotGranted() {
    assert_eq!(0, violations(false));
}
