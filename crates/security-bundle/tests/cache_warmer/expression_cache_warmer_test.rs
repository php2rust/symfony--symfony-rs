//! Port of `Tests/CacheWarmer/ExpressionCacheWarmerTest.php`.
//!
//! The mocked `ExpressionLanguage` is a [`ParseExpression`] that checks
//! each call against the expected series. `ArrayAdapter` is a pool that
//! keeps its keys in the order they are saved (`getValues()`).
//!
//! Upstream: symfony/security-bundle Tests/CacheWarmer/ExpressionCacheWarmerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_security_bundle::cache_warmer::{ExpressionCacheWarmer, ParseExpression};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_language::CacheItemPool;
use symfony_expression_language::parsed_expression::ParsedExpression;
use symfony_expression_language::syntax_error::Error as ExpressionError;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_trust_resolver::AuthenticationTrustResolver;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use symfony_security_core::authorization::expression_language::expression_language;
use symfony_security_core::authorization::voter::VoterInterface;
use symfony_security_core::authorization::voter::expression_voter::ExpressionVoter;

/// The expected `parse()` calls, in order.
struct MockExpressionLanguage {
    series: Mutex<Vec<(Expression, Vec<&'static str>)>>,
}

impl ParseExpression for MockExpressionLanguage {
    fn parse(&self, expression: &Expression, names: &[&str]) -> Result<(), ExpressionError> {
        let mut series = self.series.lock().unwrap();
        assert!(!series.is_empty(), "parse() called more than expected");
        let (expected_expression, expected_names) = series.remove(0);

        assert_eq!(&expected_expression, expression);
        assert_eq!(expected_names.as_slice(), names);

        Ok(())
    }
}

#[test]
fn testWarmUp() {
    let expressions = vec![Expression::new("A"), Expression::new("B")];

    let names = vec![
        "token",
        "user",
        "object",
        "subject",
        "role_names",
        "auth_checker",
        "request",
        "trust_resolver",
    ];
    let series = vec![
        (expressions[0].clone(), names.clone()),
        (expressions[1].clone(), names),
    ];

    let expression_lang = Arc::new(MockExpressionLanguage {
        series: Mutex::new(series),
    });

    ExpressionCacheWarmer::new(
        expressions,
        Arc::clone(&expression_lang) as Arc<dyn ParseExpression>,
    )
    .warm_up("", None)
    .unwrap();
    // expects($this->exactly(2))
    assert!(expression_lang.series.lock().unwrap().is_empty());
}

/// `new ArrayAdapter()`: the saved keys, in order.
#[derive(Default)]
struct ArrayAdapter {
    values: Mutex<Vec<(Vec<u8>, Arc<ParsedExpression>)>>,
}

impl ArrayAdapter {
    /// `array_keys($cache->getValues())`.
    fn keys(&self) -> Vec<Vec<u8>> {
        self.values
            .lock()
            .unwrap()
            .iter()
            .map(|(key, _)| key.clone())
            .collect()
    }
}

impl CacheItemPool for ArrayAdapter {
    fn get_item(&self, key: &[u8]) -> Option<Arc<ParsedExpression>> {
        self.values
            .lock()
            .unwrap()
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, parsed)| Arc::new((**parsed).clone()))
    }

    fn save(&self, key: &[u8], value: Arc<ParsedExpression>) -> bool {
        let mut values = self.values.lock().unwrap();
        if let Some(slot) = values.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value;
        } else {
            values.push((key.to_vec(), value));
        }
        true
    }
}

/// `createStub(AuthorizationCheckerInterface::class)`.
struct StubAuthorizationChecker;

impl AuthorizationCheckerInterface for StubAuthorizationChecker {
    fn is_granted(
        &self,
        _: &Value,
        _: &Value,
        _: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Ok(false)
    }
}

#[test]
fn testWarmUpPrimesTheCacheEntriesReadByTheExpressionVoter() {
    let cache = Arc::new(ArrayAdapter::default());
    let expression_language = Arc::new(
        expression_language(Some(Arc::clone(&cache) as Arc<dyn CacheItemPool>), &[]).unwrap(),
    );
    let expression = Expression::new(r#"is_granted("ROLE_USER")"#);

    ExpressionCacheWarmer::new(
        vec![expression],
        Arc::clone(&expression_language) as Arc<dyn ParseExpression>,
    )
    .warm_up("", None)
    .unwrap();
    let warmed_keys = cache.keys();

    let voter = ExpressionVoter::new(
        expression_language,
        Some(ServiceObject::value(
            "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolver",
            &[
                "Symfony\\Component\\Security\\Core\\Authentication\\AuthenticationTrustResolverInterface",
            ],
            Arc::new(AuthenticationTrustResolver::default()),
        )),
        AuthorizationCheckerObject::value(
            "MockObject_AuthorizationCheckerInterface",
            Arc::new(StubAuthorizationChecker),
        ),
        None,
    );
    let request = RequestObject::value(Handle::new(Request::new(Parameters::default()).unwrap()));
    voter
        .vote(
            &NullToken::new_ref(),
            &request,
            &[Expression::object(r#"is_granted("ROLE_USER")"#)],
            None,
        )
        .unwrap();

    assert_eq!(warmed_keys, cache.keys());
}
