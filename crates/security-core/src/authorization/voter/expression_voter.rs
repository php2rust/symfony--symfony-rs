//! Port of Symfony\Component\Security\Core\Authorization\Voter\ExpressionVoter.php:
//! votes on `Expression` attributes, evaluated with the token, the user,
//! the subject, the role names and the authorization checker.
//!
//! The authorization checker and the trust resolver are the PHP values the
//! expressions see (`auth_checker`, `trust_resolver`), as the voter's
//! constructor gets them.
//!
//! Upstream: symfony/security-core Authorization/Voter/ExpressionVoter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_expression_language::expression::Expression;

use super::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
    add_reason,
};
use crate::authentication::token::TokenRef;
use crate::authentication::token::storage::TokenStorageInterface;
use crate::authentication::token::token_interface::token_value;
use crate::authorization::AccessDecisionManagerInterface;
use crate::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject, authorization_checker_of,
};
use crate::authorization::expression_language::Evaluate;
use crate::authorization::nested_authorization_checker::{
    NESTED_AUTHORIZATION_CHECKER, NestedAuthorizationChecker,
};
use crate::authorization::token_authorization_checker::TokenChecks;
use crate::exception::Error;
use crate::role::RoleHierarchyInterface;

/// `Symfony\Component\Security\Core\Authorization\Voter\ExpressionVoter`.
pub const EXPRESSION_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\ExpressionVoter";

/// `Symfony\Component\HttpFoundation\Request`.
const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// `class ExpressionVoter implements CacheableVoterInterface`.
pub struct ExpressionVoter {
    expression_language: Arc<dyn Evaluate>,
    trust_resolver: Option<Value>,
    auth_checker: Value,
    role_hierarchy: Option<Arc<dyn RoleHierarchyInterface>>,
    token_checks: Option<TokenChecks>,
}

impl std::fmt::Debug for ExpressionVoter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExpressionVoter").finish_non_exhaustive()
    }
}

impl ExpressionVoter {
    /// `new ExpressionVoter($expressionLanguage, $trustResolver,
    /// $authChecker, $roleHierarchy)`.
    pub fn new(
        expression_language: Arc<dyn Evaluate>,
        trust_resolver: Option<Value>,
        auth_checker: Value,
        role_hierarchy: Option<Arc<dyn RoleHierarchyInterface>>,
    ) -> Self {
        Self {
            expression_language,
            trust_resolver,
            auth_checker,
            role_hierarchy,
            token_checks: None,
        }
    }

    /// `new ExpressionVoter(..., $accessDecisionManager, $tokenStorage)`: the
    /// checks an expression makes decide for the token that is voted on.
    /// Without a token storage every check asks the manager.
    #[must_use]
    pub fn deciding_for_the_token(
        mut self,
        access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
        token_storage: Option<Arc<dyn TokenStorageInterface>>,
    ) -> Self {
        self.token_checks = Some(TokenChecks {
            manager: access_decision_manager,
            storage: token_storage,
        });
        self
    }

    /// `auth_checker` of an expression that is evaluated for `token`. An
    /// `$authChecker` that holds no authorization checker stays as it is.
    fn nested_checker(&self, token: &TokenRef) -> Option<Arc<NestedAuthorizationChecker>> {
        let checker = authorization_checker_of(&self.auth_checker)?;
        Some(Arc::new(NestedAuthorizationChecker::new(
            match &self.token_checks {
                Some(token_checks) => token_checks.checker(token, checker),
                None => checker,
            },
        )))
    }

    /// `getVariables($token, $subject)`.
    fn get_variables(&self, token: &TokenRef, subject: &Value) -> PhpArray {
        let mut role_names = token.get_role_names();
        if let Some(role_hierarchy) = &self.role_hierarchy {
            role_names = role_hierarchy.get_reachable_role_names(&role_names);
        }

        let mut variables = PhpArray::new();
        variables.insert("token", token_value(token));
        variables.insert(
            "user",
            token.get_user().map_or(Value::Null, |user| {
                Value::Object(user as php2rs_compatibility_tools::value::Object)
            }),
        );
        variables.insert("object", subject.clone());
        variables.insert("subject", subject.clone());
        variables.insert(
            "role_names",
            Value::Array(PhpArray::list(role_names.into_iter().map(Value::from))),
        );
        variables.insert("auth_checker", self.auth_checker.clone());

        if let Some(trust_resolver) = &self.trust_resolver {
            variables.insert("trust_resolver", trust_resolver.clone());
        }

        // this is mainly to propose a better experience when the expression is used
        // in an access control rule, as the developer does not know that it's going
        // to be handled by this voter
        if let Value::Object(object) = subject
            && (object.class().eq_ignore_ascii_case(REQUEST) || object.instance_of(REQUEST))
        {
            variables.insert("request", subject.clone());
        }

        variables
    }
}

/// An expression-language error as a security `Error`.
fn thrown(error: &symfony_expression_language::syntax_error::Error) -> Error {
    Error::thrown(Thrown::new(
        error.class().name(),
        error.message().to_string_lossy().into_owned(),
        0,
    ))
}

impl VoterInterface for ExpressionVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        mut vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        let mut result = ACCESS_ABSTAIN;
        let mut variables = None;
        let mut failing_expressions = Vec::new();
        let mut re_authentication_attribute = None;
        for attribute in attributes {
            let Some(expression) = Expression::of(attribute) else {
                continue;
            };

            let variables = variables.get_or_insert_with(|| self.get_variables(token, subject));

            let checker = self.nested_checker(token);
            if let Some(checker) = &checker {
                variables.insert(
                    "auth_checker",
                    AuthorizationCheckerObject::value(
                        NESTED_AUTHORIZATION_CHECKER,
                        Arc::clone(checker) as Arc<dyn AuthorizationCheckerInterface>,
                    ),
                );
            }

            result = ACCESS_DENIED;

            let source = expression.as_php_string().to_string_lossy().into_owned();
            let granted = self
                .expression_language
                .evaluate(expression, variables)
                .map(|granted| granted.is_truthy())
                .map_err(|e| thrown(&e));
            if let (Some(vote), Some(checker)) = (&mut vote, &checker) {
                checker.report(vote, granted.as_ref().ok().copied());
            }
            if granted? {
                add_reason(&mut vote, format!("Expression ({source}) is true."));

                return Ok(ACCESS_GRANTED);
            }

            failing_expressions.push(source);
            if re_authentication_attribute.is_none() {
                re_authentication_attribute =
                    checker.and_then(|checker| checker.re_authentication_attribute());
            }
        }

        if !failing_expressions.is_empty() {
            add_reason(
                &mut vote,
                format!(
                    "Expression ({}) is false.",
                    failing_expressions.join(") || (")
                ),
            );
        }

        if let (Some(vote), Some(attribute)) = (vote, re_authentication_attribute) {
            vote.request_re_authentication(attribute);
        }

        Ok(result)
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        Some(self)
    }

    fn name(&self) -> String {
        EXPRESSION_VOTER.to_owned()
    }
}

impl CacheableVoterInterface for ExpressionVoter {
    /// `supportsAttribute()`: `false`.
    fn supports_attribute(&self, _attribute: &str) -> bool {
        false
    }

    /// `supportsType()`: `true`.
    fn supports_type(&self, _subject_type: &str) -> bool {
        true
    }
}
