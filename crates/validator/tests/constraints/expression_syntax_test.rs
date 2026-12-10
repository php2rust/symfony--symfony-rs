//! Port of ExpressionSyntaxTest.php. `testAttributes` and the
//! `attribute` case of `testValidatedByService` wait for the
//! `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/ExpressionSyntaxTest.php

use symfony_validator::constraint::Constraint;
use symfony_validator::constraints::expression_syntax::{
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
}
