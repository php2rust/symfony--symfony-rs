//! Port of ExpressionSyntaxTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/ExpressionSyntaxTest.php

use php2rs_rustfony_validator::constraint::Constraint;
use php2rs_rustfony_validator::constraints::expression_syntax::{
    ExpressionSyntax, ExpressionSyntaxOptions,
};

#[test]
fn testValidatedByStandardValidator() {
    let constraint = ExpressionSyntax::new(ExpressionSyntaxOptions::default());
    assert_eq!(
        constraint.validated_by(),
        "Symfony\\Component\\Validator\\Constraints\\ExpressionSyntaxValidator"
    );
}

#[test]
fn testValidatedByService() {
    // 'named arguments'
    let constraint = ExpressionSyntax::new(ExpressionSyntaxOptions {
        service: Some("my_service".to_owned()),
        ..ExpressionSyntaxOptions::default()
    });
    assert_eq!(constraint.validated_by(), "my_service");

    // 'attribute'
    let metadata = crate::common::load_attributes("ExpressionSyntaxDummy");
    let constraint = crate::common::first_constraint(&metadata, "b");
    assert_eq!(constraint.validated_by(), "my_service");
}

#[test]
fn testAttributes() {
    use crate::common::{default_groups, load_attributes, my_group, property_constraint};

    let metadata = load_attributes("ExpressionSyntaxDummy");

    let a: ExpressionSyntax = property_constraint(&metadata, "a");
    assert_eq!(a.service, None);
    assert_eq!(a.allowed_variables, None);

    let b: ExpressionSyntax = property_constraint(&metadata, "b");
    assert_eq!(b.service.as_deref(), Some("my_service"));
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("ExpressionSyntaxDummy"));

    let c: ExpressionSyntax = property_constraint(&metadata, "c");
    assert_eq!(
        c.allowed_variables,
        Some(vec!["foo".to_owned(), "bar".to_owned()])
    );
    assert_eq!(c.base.groups(), my_group());
}
