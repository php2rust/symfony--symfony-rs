//! Port of Tests/Extension/SecurityExtensionTest.php.
//!
//! `FieldVote` is symfony/acl's (not ported): the tests declare a
//! fixture class of that name with its two constructor arguments as
//! properties, and `ClassExistsMock::withMockedClasses()` is
//! `security_extension::with_mocked_classes()`.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/SecurityExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpObject, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{SwitchUserToken, UsernamePasswordToken};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, GuestAuthorizationCheckerInterface,
    UserAuthorizationCheckerInterface,
};
use symfony_security_core::exception::Error;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::UserRef;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerInterface, Error as CsrfError};
use symfony_security_http::impersonate::ImpersonateUrlGenerator;
use symfony_security_http::impersonate::impersonate_url_generator::SwitchUserConfigs;
use symfony_twig_bridge::extension::SecurityExtension;
use symfony_twig_bridge::extension::security_extension::{
    ACCESS_DECISION, FIELD_VOTE, SecurityChecker, register_field_vote, with_mocked_classes,
};
use twig::extension::Extension;

use crate::callables::environment;

/// `new FieldVote($domainObject, $field)`.
#[derive(Debug)]
struct FieldVote {
    domain_object: Value,
    field: Value,
}

impl PhpObject for FieldVote {
    fn class(&self) -> &str {
        FIELD_VOTE
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(Key::from("domainObject"), self.domain_object.clone());
        properties.insert(Key::from("field"), self.field.clone());
        properties
    }
}

fn field_vote(domain_object: Value, field: Value) -> Value {
    Value::Object(Arc::new(FieldVote {
        domain_object,
        field,
    }))
}

/// `setUpBeforeClass()` and `tearDown()`: `FieldVote` and
/// `AccessDecision` exist.
fn set_up() {
    register_field_vote(field_vote);
    with_mocked_classes(&[(FIELD_VOTE, true), (ACCESS_DECISION, true)]);
}

/// A call to `isGranted()` the mock checker saw.
type IsGrantedCall = (Value, Value, bool);

/// `createMock(AuthorizationCheckerInterface::class)` with
/// `->method('isGranted')->willReturnCallback(...)`: records each call,
/// sets `$accessDecision->isGranted` and returns `granted`.
struct IsGrantedMock {
    granted: bool,
    calls: Mutex<Vec<IsGrantedCall>>,
}

impl IsGrantedMock {
    fn new(granted: bool) -> Arc<Self> {
        Arc::new(Self {
            granted,
            calls: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self) -> Vec<IsGrantedCall> {
        self.calls.lock().unwrap().clone()
    }
}

impl AuthorizationCheckerInterface for IsGrantedMock {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.calls.lock().unwrap().push((
            attribute.clone(),
            subject.clone(),
            access_decision.is_some(),
        ));
        if let Some(access_decision) = access_decision {
            access_decision.is_granted = self.granted;
        }
        Ok(self.granted)
    }
}

/// `createMockAuthorizationChecker()`: an anonymous class that
/// implements both interfaces and records `isGrantedForUser()`'s
/// arguments.
#[derive(Default)]
pub struct MockAuthorizationChecker {
    seen: Mutex<Option<(Option<UserRef>, Value, Value)>>,
}

impl MockAuthorizationChecker {
    fn seen(&self) -> (Option<UserRef>, Value, Value) {
        self.seen
            .lock()
            .unwrap()
            .clone()
            .expect("isGrantedForUser() called")
    }
}

impl AuthorizationCheckerInterface for MockAuthorizationChecker {
    fn is_granted(
        &self,
        _attribute: &Value,
        _subject: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        Err(Error::php(
            "BadMethodCallException",
            "This method should not be called.",
        ))
    }
}

impl UserAuthorizationCheckerInterface for MockAuthorizationChecker {
    fn is_granted_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.is_granted_for_user_or_guest(Some(user), attribute, subject, access_decision)
    }
}

impl GuestAuthorizationCheckerInterface for MockAuthorizationChecker {
    fn is_granted_for_user_or_guest(
        &self,
        user: Option<&UserRef>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        *self.seen.lock().unwrap() = Some((user.cloned(), attribute.clone(), subject.clone()));
        if let Some(access_decision) = access_decision {
            access_decision.is_granted = true;
        }
        Ok(true)
    }
}

fn user() -> UserRef {
    Arc::new(InMemoryUser::new(Some("john"), Some("password"), Vec::new(), true).unwrap())
}

fn assert_logic_exception(error: &Error, message: &str) {
    let thrown = error.to_thrown();
    assert_eq!(thrown.class, "LogicException");
    assert_eq!(thrown.message, message);
}

/// `provideObjectFieldAclCases()`: `[$object, $field, $expectedSubject]`.
fn expected_subject(case: usize) -> Value {
    match case {
        0 => Value::Null,
        1 => Value::from("object"),
        2 => field_vote(Value::from("object"), Value::Bool(false)),
        3 => field_vote(Value::from("object"), Value::Int(0)),
        4 => field_vote(Value::from("object"), Value::from("")),
        _ => field_vote(Value::from("object"), Value::from("field")),
    }
}

#[rstest]
#[case::case_0(0, Value::Null, None)]
#[case::case_1(1, Value::from("object"), None)]
#[case::case_2(2, Value::from("object"), Some(""))]
#[case::case_3(3, Value::from("object"), Some("0"))]
#[case::case_4(4, Value::from("object"), Some(""))]
#[case::case_5(5, Value::from("object"), Some("field"))]
fn testIsGrantedCreatesFieldVoteObjectWhenFieldNotNull(
    #[case] case: usize,
    #[case] object: Value,
    #[case] field: Option<&str>,
) {
    set_up();
    let security_checker = IsGrantedMock::new(true);

    let security_extension =
        SecurityExtension::new(Some(SecurityChecker::new(security_checker.clone())), None);
    assert!(
        security_extension
            .is_granted(&Value::from("ROLE"), object, field, None)
            .unwrap()
    );

    // expects($this->once())->method('isGranted')->with('ROLE', $expectedSubject)
    let calls = security_checker.calls();
    assert_eq!(calls.len(), 1);
    assert!(loose_equals(&calls[0].0, &Value::from("ROLE")));
    assert!(loose_equals(&calls[0].1, &expected_subject(case)));
}

#[test]
fn testIsGrantedThrowsWhenFieldNotNullAndFieldVoteClassDoesNotExist() {
    set_up();
    with_mocked_classes(&[(FIELD_VOTE, false)]);

    let security_extension =
        SecurityExtension::new(Some(SecurityChecker::new(IsGrantedMock::new(false))), None);
    let error = security_extension
        .is_granted(
            &Value::from("ROLE"),
            Value::from("object"),
            Some("bar"),
            None,
        )
        .unwrap_err();
    assert!(
        error.to_thrown().message.starts_with(
            b"Passing a $field to the \"is_granted()\" function requires symfony/acl."
        )
    );
    assert_eq!(error.to_thrown().class, "LogicException");
}

#[rstest]
#[case::case_0(0, Value::Null, None)]
#[case::case_1(1, Value::from("object"), None)]
#[case::case_2(2, Value::from("object"), Some(""))]
#[case::case_3(3, Value::from("object"), Some("0"))]
#[case::case_4(4, Value::from("object"), Some(""))]
#[case::case_5(5, Value::from("object"), Some("field"))]
fn testIsGrantedForUserCreatesFieldVoteObjectWhenFieldNotNull(
    #[case] case: usize,
    #[case] object: Value,
    #[case] field: Option<&str>,
) {
    set_up();
    let user = user();
    let security_checker = Arc::new(MockAuthorizationChecker::default());

    let security_extension = SecurityExtension::new(
        Some(SecurityChecker::with_user_checker(security_checker.clone())),
        None,
    );
    assert!(
        security_extension
            .is_granted_for_user(
                Some(&user),
                &Value::from("ROLE"),
                object.clone(),
                field,
                None
            )
            .unwrap()
    );
    let (seen_user, attribute, subject) = security_checker.seen();
    assert!(Arc::ptr_eq(&seen_user.unwrap(), &user));
    assert!(attribute.identical(&Value::from("ROLE")));

    if field.is_none() {
        assert!(subject.identical(&object));
    } else {
        assert!(loose_equals(&subject, &expected_subject(case)));
    }
}

#[test]
fn testIsGrantedForUserThrowsWhenFieldNotNullAndFieldVoteClassDoesNotExist() {
    set_up();
    let security_checker = Arc::new(MockAuthorizationChecker::default());

    with_mocked_classes(&[(FIELD_VOTE, false)]);

    let security_extension = SecurityExtension::new(
        Some(SecurityChecker::with_user_checker(security_checker)),
        None,
    );
    let error = security_extension
        .is_granted_for_user(
            Some(&user()),
            &Value::from("ROLE"),
            Value::from("object"),
            Some("bar"),
            None,
        )
        .unwrap_err();
    assert_eq!(error.to_thrown().class, "LogicException");
    assert!(error.to_thrown().message.starts_with(
        b"Passing a $field to the \"is_granted_for_user()\" function requires symfony/acl."
    ));
}

#[test]
fn testAccessDecision() {
    set_up();
    let security_checker = IsGrantedMock::new(true);

    let security_extension =
        SecurityExtension::new(Some(SecurityChecker::new(security_checker.clone())), None);
    let access_decision = security_extension
        .get_access_decision(&Value::from("ROLE"), Value::from("object"), None)
        .unwrap();

    // ->with('ROLE', 'object', $this->isInstanceOf(AccessDecision::class))
    let calls = security_checker.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].0.identical(&Value::from("ROLE")));
    assert!(calls[0].1.identical(&Value::from("object")));
    assert!(calls[0].2);
    assert!(access_decision.is_granted);
}

#[test]
fn testAccessDecisionWithField() {
    set_up();
    let security_checker = IsGrantedMock::new(false);

    let security_extension =
        SecurityExtension::new(Some(SecurityChecker::new(security_checker.clone())), None);
    let access_decision = security_extension
        .get_access_decision(&Value::from("ROLE"), Value::from("object"), Some("field"))
        .unwrap();

    // ->with('ROLE', $this->isInstanceOf(FieldVote::class), $this->isInstanceOf(AccessDecision::class))
    let calls = security_checker.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].0.identical(&Value::from("ROLE")));
    assert!(matches!(&calls[0].1, Value::Object(o) if o.class() == FIELD_VOTE));
    assert!(calls[0].2);
    assert!(!access_decision.is_granted);
}

#[test]
fn testAccessDecisionThrowsWhenAccessDecisionClassDoesNotExist() {
    set_up();
    with_mocked_classes(&[(ACCESS_DECISION, false)]);

    let security_extension =
        SecurityExtension::new(Some(SecurityChecker::new(IsGrantedMock::new(false))), None);
    let error = security_extension
        .get_access_decision(&Value::from("ROLE"), Value::from("object"), None)
        .unwrap_err();
    assert_logic_exception(
        &error,
        "Using the \"access_decision()\" function requires symfony/security-core >= 7.3. Try running \"composer update symfony/security-core\".",
    );
}

#[test]
fn testAccessDecisionForUser() {
    set_up();
    let user = user();
    let security_checker = Arc::new(MockAuthorizationChecker::default());

    let security_extension = SecurityExtension::new(
        Some(SecurityChecker::with_user_checker(security_checker.clone())),
        None,
    );
    let access_decision = security_extension
        .get_access_decision_for_user(
            Some(&user),
            &Value::from("ROLE"),
            Value::from("object"),
            None,
        )
        .unwrap();

    assert!(access_decision.is_granted);
    let (seen_user, attribute, subject) = security_checker.seen();
    assert!(Arc::ptr_eq(&seen_user.unwrap(), &user));
    assert!(attribute.identical(&Value::from("ROLE")));
    assert!(subject.identical(&Value::from("object")));
}

#[test]
fn testAccessDecisionForUserWithField() {
    set_up();
    let user = user();
    let security_checker = Arc::new(MockAuthorizationChecker::default());

    let security_extension = SecurityExtension::new(
        Some(SecurityChecker::with_user_checker(security_checker.clone())),
        None,
    );
    let access_decision = security_extension
        .get_access_decision_for_user(
            Some(&user),
            &Value::from("ROLE"),
            Value::from("object"),
            Some("field"),
        )
        .unwrap();

    assert!(access_decision.is_granted);
    let (seen_user, attribute, subject) = security_checker.seen();
    assert!(Arc::ptr_eq(&seen_user.unwrap(), &user));
    assert!(attribute.identical(&Value::from("ROLE")));
    assert!(loose_equals(
        &subject,
        &field_vote(Value::from("object"), Value::from("field"))
    ));
}

#[test]
fn testAccessDecisionForUserThrowsWhenAccessDecisionClassDoesNotExist() {
    set_up();
    with_mocked_classes(&[(ACCESS_DECISION, false)]);

    let security_checker = Arc::new(MockAuthorizationChecker::default());
    let security_extension = SecurityExtension::new(
        Some(SecurityChecker::with_user_checker(security_checker)),
        None,
    );

    let error = security_extension
        .get_access_decision_for_user(
            Some(&user()),
            &Value::from("ROLE"),
            Value::from("object"),
            None,
        )
        .unwrap_err();
    assert_logic_exception(
        &error,
        "Using the \"access_decision_for_user()\" function requires symfony/security-core >= 7.3. Try running \"composer update symfony/security-core\".",
    );
}

/// `render($template, $extension)`.
fn render(template: &str, extension: SecurityExtension) -> String {
    let twig = environment(Rc::new(extension));
    String::from_utf8(twig.render(template.as_bytes(), PhpArray::new()).unwrap()).unwrap()
}

/// A firewall that switches users on `/switch-user`.
struct SwitchUser {
    csrf: bool,
}

impl SwitchUserConfigs for SwitchUser {
    fn get_switch_user(&self, _request: &RequestHandle) -> Result<Option<PhpArray>, Throwable> {
        Ok(Some(php_array![
            "parameter" => "_switch_user",
            "path" => "/switch-user",
            "enable_csrf" => self.csrf,
            "csrf_parameter" => "_csrf_token",
            "csrf_token_id" => "switch_user",
        ]))
    }
}

#[derive(Debug)]
struct TokenManager;

impl CsrfTokenManagerInterface for TokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        Ok(CsrfToken::new(token_id, Some("T0K3N")))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        self.get_token(token_id)
    }

    fn remove_token(&self, _token_id: &str) -> Result<Option<String>, CsrfError> {
        Ok(None)
    }

    fn is_token_valid(&self, _token: &CsrfToken) -> Result<bool, CsrfError> {
        Ok(false)
    }
}

/// The mocked `ImpersonateUrlGenerator`: a real one that gives the forms of
/// the tests.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the two facts of upstream's helper"
)]
fn generator(csrf: bool, impersonating: bool) -> Arc<ImpersonateUrlGenerator> {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::create("/").unwrap()));
    let token = UsernamePasswordToken::new(user(), "main", Vec::new())
        .unwrap()
        .into_ref();
    let token = if impersonating {
        SwitchUserToken::new(user(), "main", Vec::new(), token, None)
            .unwrap()
            .into_ref()
    } else {
        token
    };
    let token_storage = TokenStorage::new();
    token_storage.set_token(Some(token)).unwrap();
    Arc::new(
        ImpersonateUrlGenerator::new(
            request_stack,
            Arc::new(SwitchUser { csrf }),
            Arc::new(token_storage),
        )
        .with_csrf_token_manager(Some(Arc::new(TokenManager))),
    )
}

fn csrf_protection() -> PhpArray {
    php_array!["data-controller" => "csrf-protection"]
}

#[test]
fn testImpersonationFormsAreEmptyWithoutAnImpersonateUrlGenerator() {
    let extension = SecurityExtension::new(None, None);
    let empty = php_array![
        "action" => "",
        "fields" => PhpArray::new(),
        "csrf_field" => Value::Null,
    ];

    assert_eq!(
        empty,
        extension
            .get_impersonate_form("kuba", None)
            .unwrap()
            .to_array()
    );
    assert_eq!(
        empty,
        extension
            .get_impersonate_exit_form(None)
            .unwrap()
            .to_array()
    );
}

#[test]
fn testImpersonationButtonsAreEmptyWithoutAnImpersonateUrlGenerator() {
    // {{ impersonation_button("Impersonate", "kuba") }}{{ impersonation_exit_button() }}
    assert_eq!(
        "",
        render(
            "security_ImpersonationButtonsAreEmptyWithoutAnImpersonateUrlGenerator",
            SecurityExtension::new(None, None)
        )
    );
}

#[test]
fn testImpersonationButtonRendersTheImpersonationForm() {
    // {{ impersonation_button("Impersonate <kuba>", "kuba", target_uri: "/dashboard", attr: {class: "link"}, form_attr: {class: "inline"}) }}
    assert_eq!(
        r#"<form method="post" action="/switch-user" class="inline"><input type="hidden" name="_switch_user" value="kuba"><input type="hidden" name="_csrf_token" value="T0K3N" data-controller="csrf-protection"><input type="hidden" name="_target_path" value="/dashboard"><button type="submit" class="link">Impersonate &lt;kuba&gt;</button></form>"#,
        render(
            "security_ImpersonationButtonRendersTheImpersonationForm",
            SecurityExtension::new(None, Some(generator(true, false)))
                .with_csrf_field_attr(csrf_protection())
        )
    );
}

#[test]
fn testImpersonationExitButtonRendersTheExitForm() {
    // {{ impersonation_exit_button(target_uri: "/admin/users") }}
    assert_eq!(
        r#"<form method="post" action="/switch-user"><input type="hidden" name="_switch_user" value="_exit"><input type="hidden" name="_target_path" value="/admin/users"><button type="submit">Exit impersonation</button></form>"#,
        render(
            "security_ImpersonationExitButtonRendersTheExitForm",
            SecurityExtension::new(None, Some(generator(false, true)))
                .with_csrf_field_attr(csrf_protection())
        )
    );
}

#[test]
fn testImpersonationExitButtonIsEmptyWhenNotImpersonating() {
    // {{ impersonation_exit_button("Back") }}
    assert_eq!(
        "",
        render(
            "security_ImpersonationExitButtonIsEmptyWhenNotImpersonating",
            SecurityExtension::new(None, Some(generator(false, false)))
        )
    );
}

#[rstest]
#[case::case_0(0, Value::Null, None)]
#[case::case_1(1, Value::from("object"), None)]
#[case::case_2(2, Value::from("object"), Some(""))]
#[case::case_3(3, Value::from("object"), Some("0"))]
#[case::case_4(4, Value::from("object"), Some(""))]
#[case::case_5(5, Value::from("object"), Some("field"))]
fn testIsGrantedForGuestCreatesFieldVoteObjectWhenFieldNotNull(
    #[case] case: usize,
    #[case] object: Value,
    #[case] field: Option<&str>,
) {
    set_up();
    let security_checker = Arc::new(MockAuthorizationChecker::default());

    let security_extension = SecurityExtension::new(
        Some(SecurityChecker::with_guest_checker(
            security_checker.clone(),
        )),
        None,
    );
    assert!(
        security_extension
            .is_granted_for_user(None, &Value::from("ROLE"), object.clone(), field, None)
            .unwrap()
    );
    let (seen_user, attribute, subject) = security_checker.seen();
    assert!(seen_user.is_none());
    assert!(attribute.identical(&Value::from("ROLE")));

    if field.is_none() {
        assert!(subject.identical(&object));
    } else {
        assert!(loose_equals(&subject, &expected_subject(case)));
    }
}

#[test]
fn testAccessDecisionForGuestWithField() {
    set_up();
    let security_checker = Arc::new(MockAuthorizationChecker::default());

    let security_extension = SecurityExtension::new(
        Some(SecurityChecker::with_guest_checker(
            security_checker.clone(),
        )),
        None,
    );
    let access_decision = security_extension
        .get_access_decision_for_user(
            None,
            &Value::from("ROLE"),
            Value::from("object"),
            Some("field"),
        )
        .unwrap();

    assert!(access_decision.is_granted);
    let (seen_user, attribute, subject) = security_checker.seen();
    assert!(seen_user.is_none());
    assert!(attribute.identical(&Value::from("ROLE")));
    assert!(loose_equals(
        &subject,
        &field_vote(Value::from("object"), Value::from("field"))
    ));
}

#[test]
fn testFunctionsForUserAreRegisteredWithAGuestChecker() {
    let extension = SecurityExtension::new(
        Some(SecurityChecker::with_guest_checker(Arc::new(
            MockAuthorizationChecker::default(),
        ))),
        None,
    );
    let functions = extension.functions();
    let has = |name: &[u8]| functions.iter().any(|function| function.name() == name);

    assert!(has(b"is_granted_for_user"));
    assert!(has(b"access_decision_for_user"));
}

/// Upstream's message for a guest and a checker that takes only users.
#[test]
fn a_null_user_needs_a_guest_checker() {
    set_up();
    let extension = SecurityExtension::new(
        Some(SecurityChecker::with_user_checker(Arc::new(
            MockAuthorizationChecker::default(),
        ))),
        None,
    );

    let error = extension
        .is_granted_for_user(None, &Value::from("ROLE"), Value::Null, None, None)
        .unwrap_err();

    assert_logic_exception(
        &error,
        "You cannot use \"Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::isGrantedForUser()\" with a null user if the authorization checker doesn't implement \"Symfony\\Component\\Security\\Core\\Authorization\\GuestAuthorizationCheckerInterface\".",
    );
}
