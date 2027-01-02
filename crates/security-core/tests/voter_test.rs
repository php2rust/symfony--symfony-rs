//! Port of the upstream tests `Tests/Authorization/Voter/RoleVoterTest.php`,
//! `RoleHierarchyVoterTest.php`, `AuthenticatedVoterTest.php`,
//! `VoterTest.php` and `Tests/Role/RoleHierarchyTest.php`.
//!
//! Upstream: symfony/security-core Tests/Authorization/Voter/RoleVoterTest.php Tests/Authorization/Voter/RoleHierarchyVoterTest.php Tests/Authorization/Voter/AuthenticatedVoterTest.php Tests/Authorization/Voter/VoterTest.php Tests/Role/RoleHierarchyTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_rustfony_security_core::authentication::AuthenticationTrustResolver;
use php2rs_rustfony_security_core::authentication::token::abstract_token::{
    ABSTRACT_TOKEN, AbstractToken, AbstractTokenSubclass, call_token_method, token_methods,
};
use php2rs_rustfony_security_core::authentication::token::token_interface::TOKEN_INTERFACE;
use php2rs_rustfony_security_core::authentication::token::{
    NullToken, RememberMeToken, SwitchUserToken, TokenInterface, TokenRef,
};
use php2rs_rustfony_security_core::authorization::authorization_checker::OfflineToken;
use php2rs_rustfony_security_core::authorization::voter::authenticated_voter::{
    IS_AUTHENTICATED, IS_AUTHENTICATED_FULLY, IS_AUTHENTICATED_RECENTLY,
    IS_AUTHENTICATED_REMEMBERED, IS_AUTHENTICATED_VERY_RECENTLY, IS_IMPERSONATOR, IS_REMEMBERED,
    PUBLIC_ACCESS,
};
use php2rs_rustfony_security_core::authorization::voter::voter::{Voter, string_attribute, vote};
use php2rs_rustfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
};
use php2rs_rustfony_security_core::authorization::voter::{AuthenticatedVoter, RoleVoter};
use php2rs_rustfony_security_core::exception::Error;
use php2rs_rustfony_security_core::role::{RoleHierarchy, RoleHierarchyInterface};
use rstest::rstest;

use crate::common::{ConcreteToken, roles, user};

/// `createMock(AbstractToken::class)` whose `getRoleNames()` returns
/// `$roles` (once).
#[derive(Debug)]
struct RoleNamesToken {
    roles: Vec<String>,
    calls: Mutex<usize>,
    base: AbstractToken,
}

impl AbstractTokenSubclass for RoleNamesToken {
    fn abstract_token(&self) -> &AbstractToken {
        &self.base
    }
}

impl PhpObject for RoleNamesToken {
    fn class(&self) -> &'static str {
        "MockObject_AbstractToken"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(""))
    }

    fn instance_of(&self, class: &str) -> bool {
        [ABSTRACT_TOKEN, TOKEN_INTERFACE].contains(&class.trim_start_matches('\\'))
    }

    fn methods(&self) -> Vec<String> {
        token_methods(false)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        call_token_method(self, name, arguments)
    }
}

/// The mocked `getRoleNames()`, checked to be called once.
pub(crate) struct ExpectOnce(Arc<RoleNamesToken>);

impl Drop for ExpectOnce {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(
                1,
                *self.0.calls.lock().unwrap(),
                "getRoleNames() called once"
            );
        }
    }
}

/// `getTokenWithRoleNames($roles)`: the token and its expectation.
pub(crate) fn get_token_with_role_names(roles: &[&str]) -> (TokenRef, ExpectOnce) {
    let token = Arc::new(RoleNamesToken {
        roles: crate::common::roles(roles),
        calls: Mutex::new(0),
        base: AbstractToken::new(Vec::new()),
    });
    let expectation = ExpectOnce(Arc::clone(&token));
    (Arc::new(Mocked(token)), expectation)
}

/// The mock as a token whose `getRoleNames()` is mocked.
#[derive(Debug)]
struct Mocked(Arc<RoleNamesToken>);

impl PhpObject for Mocked {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl TokenInterface for Mocked {
    fn to_string(&self) -> String {
        String::new()
    }

    fn get_user_identifier(&self) -> String {
        String::new()
    }

    fn get_role_names(&self) -> Vec<String> {
        *self.0.calls.lock().unwrap() += 1;
        self.0.roles.clone()
    }

    fn get_user(&self) -> Option<php2rs_rustfony_security_core::user::UserRef> {
        None
    }

    fn set_user(&self, _user: php2rs_rustfony_security_core::user::UserRef) -> Result<(), Error> {
        Ok(())
    }

    fn get_attributes(&self) -> PhpArray {
        PhpArray::new()
    }

    fn set_attributes(&self, _attributes: PhpArray) -> Result<(), Error> {
        Ok(())
    }

    fn has_attribute(&self, _name: &str) -> bool {
        false
    }

    fn get_attribute(&self, _name: &str) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn set_attribute(&self, _name: &str, _value: Value) -> Result<(), Error> {
        Ok(())
    }

    fn serialize_data(&self) -> PhpArray {
        PhpArray::new()
    }
}

fn std_class() -> Value {
    Value::new_object(StdClass::default())
}

/// `RoleVoterTest::getVoteTests()`.
fn get_vote_tests() -> Vec<(Vec<&'static str>, Vec<Value>, i32)> {
    vec![
        (vec![], vec![], ACCESS_ABSTAIN),
        (vec![], vec![Value::from("FOO")], ACCESS_ABSTAIN),
        (vec![], vec![Value::from("ROLE_FOO")], ACCESS_DENIED),
        (
            vec!["ROLE_FOO"],
            vec![Value::from("ROLE_FOO")],
            ACCESS_GRANTED,
        ),
        (
            vec!["ROLE_FOO"],
            vec![Value::from("FOO"), Value::from("ROLE_FOO")],
            ACCESS_GRANTED,
        ),
        (
            vec!["ROLE_BAR", "ROLE_FOO"],
            vec![Value::from("ROLE_FOO")],
            ACCESS_GRANTED,
        ),
        // Test mixed Types
        (vec![], vec![Value::Array(PhpArray::new())], ACCESS_ABSTAIN),
        (vec![], vec![std_class()], ACCESS_ABSTAIN),
    ]
}

#[test]
fn role_testVoteUsingTokenThatReturnsRoleNames() {
    for (roles, attributes, expected) in get_vote_tests() {
        let voter = RoleVoter::default();

        let (token, _once) = get_token_with_role_names(&roles);
        assert_eq!(
            expected,
            voter.vote(&token, &Value::Null, &attributes, None).unwrap()
        );
    }
}

#[rstest]
#[case::role_foo("ROLE_", "ROLE_foo", true)]
#[case::role("ROLE_", "ROLE_", true)]
#[case::foo_bar("FOO_", "FOO_bar", true)]
#[case::empty("ROLE_", "", false)]
#[case::foo("ROLE_", "foo", false)]
fn role_testSupportsAttribute(
    #[case] prefix: &str,
    #[case] attribute: &str,
    #[case] expected: bool,
) {
    let voter = RoleVoter::new(prefix);

    assert_eq!(expected, voter.supports_attribute(attribute));
}

#[test]
fn role_testSupportsType() {
    let voter = AuthenticatedVoter::new(Box::new(AuthenticationTrustResolver::default()));

    assert!(voter.supports_type(&Value::from("foo").debug_type()));
    assert!(voter.supports_type(&Value::Null.debug_type()));
    assert!(voter.supports_type(&std_class().debug_type()));
}

#[test]
fn role_hierarchy_testVoteUsingTokenThatReturnsRoleNames() {
    let mut tests = get_vote_tests();
    tests.push((
        vec!["ROLE_FOO"],
        vec![Value::from("ROLE_FOOBAR")],
        ACCESS_GRANTED,
    ));
    // ROLE_FOO_A => ROLE_FOO_* => ROLE_BAR_A
    // ROLE_FOO_A => ROLE_FOO_* => ROLE_FOO => ROLE_FOOBAR
    // ROLE_FOO_A => ROLE_FOO_* => ROLE_BAR_A => ROLE_BAR_* => ROLE_BAZ
    for reachable in ["ROLE_BAR_A", "ROLE_FOOBAR", "ROLE_BAZ"] {
        tests.push((
            vec!["ROLE_FOO_A"],
            vec![Value::from(reachable)],
            ACCESS_GRANTED,
        ));
    }
    for (roles, attributes, expected) in tests {
        let voter = RoleVoter::with_hierarchy(
            Box::new(hierarchy(&[
                ("ROLE_FOO", &["ROLE_FOOBAR"]),
                ("ROLE_FOO_*", &["ROLE_BAR_A", "ROLE_FOO"]),
                ("ROLE_BAR_*", &["ROLE_BAZ"]),
            ])),
            "ROLE_",
        );

        let (token, _once) = get_token_with_role_names(&roles);
        assert_eq!(
            expected,
            voter.vote(&token, &Value::Null, &attributes, None).unwrap()
        );
    }
}

#[test]
fn role_hierarchy_testVoteWithEmptyHierarchyUsingTokenThatReturnsRoleNames() {
    for (roles, attributes, expected) in get_vote_tests() {
        let voter = RoleVoter::with_hierarchy(Box::new(RoleHierarchy::new(Vec::new())), "ROLE_");

        let (token, _once) = get_token_with_role_names(&roles);
        assert_eq!(
            expected,
            voter.vote(&token, &Value::Null, &attributes, None).unwrap()
        );
    }
}

#[rstest]
#[case::role_foo("ROLE_", "ROLE_foo", true)]
#[case::role("ROLE_", "ROLE_", true)]
#[case::foo_bar("FOO_", "FOO_bar", true)]
#[case::empty("ROLE_", "", false)]
#[case::foo("ROLE_", "foo", false)]
fn role_hierarchy_testSupportsAttribute(
    #[case] prefix: &str,
    #[case] attribute: &str,
    #[case] expected: bool,
) {
    let voter = RoleVoter::with_hierarchy(Box::new(RoleHierarchy::new(Vec::new())), prefix);

    assert_eq!(expected, voter.supports_attribute(attribute));
}

#[test]
fn role_hierarchy_testSupportsType() {
    role_testSupportsType();
}

/// `AuthenticatedVoterTest::getToken($authenticated)`.
pub(crate) fn get_token(authenticated: &str) -> TokenRef {
    let user = user("wouter", Some(""), &["ROLE_USER"]);

    match authenticated {
        "fully" => {
            let token = ConcreteToken::new(Vec::new());
            token.set_user(user).unwrap();
            token.into_ref()
        }
        "remembered" => RememberMeToken::new(user, "foo").unwrap().into_ref(),
        "impersonated" => SwitchUserToken::new(
            crate::common::user("John", Some("password"), &[]),
            "main",
            roles(&["ROLE_USER"]),
            NullToken::new_ref(),
            None,
        )
        .unwrap()
        .into_ref(),
        "impersonated_by_remembered" | "impersonated_by_fully" => {
            let impersonator = authenticated.trim_start_matches("impersonated_by_");
            SwitchUserToken::new(
                user,
                "main",
                roles(&["ROLE_USER"]),
                get_token(impersonator),
                None,
            )
            .unwrap()
            .into_ref()
        }
        "offline" => OfflineToken::new_ref(user.get_roles(), None),
        _ => NullToken::new_ref(),
    }
}

#[rstest]
#[case::fully_none("fully", &[], ACCESS_ABSTAIN)]
#[case::fully_foo("fully", &["FOO"], ACCESS_ABSTAIN)]
#[case::remembered_none("remembered", &[], ACCESS_ABSTAIN)]
#[case::remembered_foo("remembered", &["FOO"], ACCESS_ABSTAIN)]
#[case::fully_remembered("fully", &["IS_AUTHENTICATED_REMEMBERED"], ACCESS_GRANTED)]
#[case::remembered_remembered("remembered", &["IS_AUTHENTICATED_REMEMBERED"], ACCESS_GRANTED)]
#[case::fully_fully("fully", &["IS_AUTHENTICATED_FULLY"], ACCESS_GRANTED)]
#[case::remembered_fully("remembered", &["IS_AUTHENTICATED_FULLY"], ACCESS_DENIED)]
#[case::fully_impersonator("fully", &["IS_IMPERSONATOR"], ACCESS_DENIED)]
#[case::remembered_impersonator("remembered", &["IS_IMPERSONATOR"], ACCESS_DENIED)]
#[case::impersonated_impersonator("impersonated", &["IS_IMPERSONATOR"], ACCESS_GRANTED)]
#[case::by_remembered_fully("impersonated_by_remembered", &["IS_AUTHENTICATED_FULLY"], ACCESS_DENIED)]
#[case::by_remembered_remembered("impersonated_by_remembered", &["IS_AUTHENTICATED_REMEMBERED"], ACCESS_GRANTED)]
#[case::by_remembered_is_remembered("impersonated_by_remembered", &["IS_REMEMBERED"], ACCESS_GRANTED)]
#[case::by_remembered_impersonator("impersonated_by_remembered", &["IS_IMPERSONATOR"], ACCESS_GRANTED)]
#[case::by_fully_fully("impersonated_by_fully", &["IS_AUTHENTICATED_FULLY"], ACCESS_GRANTED)]
#[case::by_fully_is_remembered("impersonated_by_fully", &["IS_REMEMBERED"], ACCESS_DENIED)]
fn authenticated_testVote(
    #[case] authenticated: &str,
    #[case] attributes: &[&str],
    #[case] expected: i32,
) {
    let voter = AuthenticatedVoter::new(Box::new(AuthenticationTrustResolver::default()));

    let attributes: Vec<Value> = attributes.iter().map(|a| Value::from(*a)).collect();
    assert_eq!(
        expected,
        voter
            .vote(&get_token(authenticated), &Value::Null, &attributes, None)
            .unwrap()
    );
}

#[rstest]
#[case::fully(IS_AUTHENTICATED_FULLY, true)]
#[case::remembered(IS_AUTHENTICATED_REMEMBERED, true)]
#[case::authenticated(IS_AUTHENTICATED, true)]
#[case::impersonator(IS_IMPERSONATOR, true)]
#[case::is_remembered(IS_REMEMBERED, true)]
#[case::public(PUBLIC_ACCESS, true)]
#[case::recently(IS_AUTHENTICATED_RECENTLY, true)]
#[case::empty("", false)]
#[case::foo("foo", false)]
fn authenticated_testSupportsAttribute(#[case] attribute: &str, #[case] expected: bool) {
    let voter = AuthenticatedVoter::new(Box::new(AuthenticationTrustResolver::default()));

    assert_eq!(expected, voter.supports_attribute(attribute));
}

#[test]
fn authenticated_testSupportsType() {
    role_testSupportsType();
}

#[rstest]
#[case::public(PUBLIC_ACCESS, ACCESS_GRANTED)]
#[case::role("ROLE_FOO", ACCESS_ABSTAIN)]
fn authenticated_testOfflineToken(#[case] attribute: &str, #[case] expected: i32) {
    let voter = AuthenticatedVoter::new(Box::new(AuthenticationTrustResolver::default()));

    assert_eq!(
        expected,
        voter
            .vote(
                &get_token("offline"),
                &Value::Null,
                &[Value::from(attribute)],
                None
            )
            .unwrap()
    );
}

#[rstest]
#[case::fully(IS_AUTHENTICATED_FULLY)]
#[case::remembered(IS_AUTHENTICATED_REMEMBERED)]
#[case::authenticated(IS_AUTHENTICATED)]
#[case::impersonator(IS_IMPERSONATOR)]
#[case::is_remembered(IS_REMEMBERED)]
#[case::recently(IS_AUTHENTICATED_RECENTLY)]
#[case::very_recently(IS_AUTHENTICATED_VERY_RECENTLY)]
fn authenticated_testUnsupportedOfflineToken(#[case] attribute: &str) {
    let voter = AuthenticatedVoter::new(Box::new(AuthenticationTrustResolver::default()));
    let token = get_token("offline");
    token
        .set_user(user("wouter", Some(""), &["ROLE_USER"]))
        .unwrap();

    let e = voter
        .vote(&token, &Value::Null, &[Value::from(attribute)], None)
        .unwrap_err();
    assert!(e.is_a("InvalidArgumentException"));
}

#[rstest]
#[case::fully(IS_AUTHENTICATED_FULLY)]
#[case::remembered(IS_AUTHENTICATED_REMEMBERED)]
#[case::authenticated(IS_AUTHENTICATED)]
#[case::impersonator(IS_IMPERSONATOR)]
#[case::is_remembered(IS_REMEMBERED)]
#[case::recently(IS_AUTHENTICATED_RECENTLY)]
#[case::very_recently(IS_AUTHENTICATED_VERY_RECENTLY)]
fn authenticated_testAGuestIsNotAuthenticated(#[case] attribute: &str) {
    let voter = AuthenticatedVoter::new(Box::new(AuthenticationTrustResolver::default()));

    assert_eq!(
        ACCESS_DENIED,
        voter
            .vote(
                &get_token("offline"),
                &Value::Null,
                &[Value::from(attribute)],
                None
            )
            .unwrap()
    );
}

// VoterTest

/// `VoterTest_Voter`.
struct VoterTestVoter;

impl Voter for VoterTestVoter {
    fn vote_on_attribute(
        &self,
        attribute: &Value,
        _subject: &Value,
        _token: &TokenRef,
        _vote: Option<&mut Vote>,
    ) -> Result<bool, Error> {
        let attribute = string_attribute(attribute, "VoterTest_Voter", "voteOnAttribute")?;
        Ok(attribute == "EDIT")
    }

    fn supports(&self, attribute: &Value, subject: &Value) -> Result<bool, Error> {
        let attribute = string_attribute(attribute, "VoterTest_Voter", "supports")?;
        let is_std_class = matches!(subject, Value::Object(o) if o.class() == "stdClass");
        Ok(is_std_class && ["EDIT", "CREATE"].contains(&attribute.as_str()))
    }
}

/// `IntegerVoterTest_Voter`.
struct IntegerVoterTestVoter;

impl Voter for IntegerVoterTestVoter {
    fn vote_on_attribute(
        &self,
        attribute: &Value,
        _subject: &Value,
        _token: &TokenRef,
        _vote: Option<&mut Vote>,
    ) -> Result<bool, Error> {
        Ok(matches!(attribute, Value::Int(42)))
    }

    fn supports(&self, attribute: &Value, subject: &Value) -> Result<bool, Error> {
        let is_std_class = matches!(subject, Value::Object(o) if o.class() == "stdClass");
        Ok(is_std_class && matches!(attribute, Value::Int(_)))
    }
}

/// `TypeErrorVoterTest_Voter`.
struct TypeErrorVoterTestVoter;

impl Voter for TypeErrorVoterTestVoter {
    fn vote_on_attribute(
        &self,
        _attribute: &Value,
        _subject: &Value,
        _token: &TokenRef,
        _vote: Option<&mut Vote>,
    ) -> Result<bool, Error> {
        Ok(false)
    }

    fn supports(&self, _attribute: &Value, _subject: &Value) -> Result<bool, Error> {
        Err(Error::php("TypeError", "Should error"))
    }
}

/// `class StringableAttribute`.
#[derive(Debug)]
struct StringableAttribute;

impl PhpObject for StringableAttribute {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Core\\Tests\\Authorization\\Voter\\StringableAttribute"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("EDIT"))
    }
}

/// `class@anonymous`.
#[derive(Debug)]
struct Anonymous;

impl PhpObject for Anonymous {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

#[test]
fn testVote() {
    let token = NullToken::new_ref();
    let edit = || Value::from("EDIT");
    let create = || Value::from("CREATE");
    let delete = || Value::from("DELETE");
    let tests: Vec<(&dyn Voter, Vec<Value>, i32, Value)> = vec![
        (&VoterTestVoter, vec![edit()], ACCESS_GRANTED, std_class()),
        (&VoterTestVoter, vec![create()], ACCESS_DENIED, std_class()),
        (
            &VoterTestVoter,
            vec![delete(), edit()],
            ACCESS_GRANTED,
            std_class(),
        ),
        (
            &VoterTestVoter,
            vec![delete(), create()],
            ACCESS_DENIED,
            std_class(),
        ),
        (
            &VoterTestVoter,
            vec![create(), edit()],
            ACCESS_GRANTED,
            std_class(),
        ),
        (&VoterTestVoter, vec![delete()], ACCESS_ABSTAIN, std_class()),
        (
            &VoterTestVoter,
            vec![edit()],
            ACCESS_ABSTAIN,
            Value::new_object(Anonymous),
        ),
        (&VoterTestVoter, vec![edit()], ACCESS_ABSTAIN, Value::Null),
        (&VoterTestVoter, vec![], ACCESS_ABSTAIN, std_class()),
        (
            &VoterTestVoter,
            vec![Value::new_object(StringableAttribute)],
            ACCESS_GRANTED,
            std_class(),
        ),
        (
            &VoterTestVoter,
            vec![std_class()],
            ACCESS_ABSTAIN,
            std_class(),
        ),
        (
            &IntegerVoterTestVoter,
            vec![Value::Int(42)],
            ACCESS_GRANTED,
            std_class(),
        ),
    ];
    for (voter, attributes, expected, object) in tests {
        // without a Vote, then with one
        assert_eq!(
            expected,
            vote(voter, &token, &object, &attributes, None).unwrap()
        );
        let mut v = Vote::default();
        assert_eq!(
            expected,
            vote(voter, &token, &object, &attributes, Some(&mut v)).unwrap()
        );
        assert_eq!(expected, v.result);
    }
}

#[test]
fn testVoteWithTypeError() {
    let e = vote(
        &TypeErrorVoterTestVoter,
        &NullToken::new_ref(),
        &std_class(),
        &[Value::from("EDIT")],
        None,
    )
    .unwrap_err();
    assert!(e.is_a("\\TypeError"));
    assert_eq!("Should error", e.message);
}

/// The voters of the `Voter` tests that override `supports()` of
/// `VoterTest_Voter`.
struct SupportsVoter(fn(&Value, &Value) -> Result<bool, Error>);

impl Voter for SupportsVoter {
    fn vote_on_attribute(
        &self,
        attribute: &Value,
        subject: &Value,
        token: &TokenRef,
        vote: Option<&mut Vote>,
    ) -> Result<bool, Error> {
        VoterTestVoter.vote_on_attribute(attribute, subject, token, vote)
    }

    fn supports(&self, attribute: &Value, subject: &Value) -> Result<bool, Error> {
        (self.0)(attribute, subject)
    }
}

#[test]
fn testVoteWithNonStringAttributeOnAnonymousVoter() {
    let voter = SupportsVoter(|attribute, _| {
        string_attribute(attribute, "VoterTest_Voter@anonymous", "supports")?;
        Ok(true)
    });

    let result = vote(
        &voter,
        &NullToken::new_ref(),
        &std_class(),
        &[std_class()],
        None,
    );
    assert_eq!(ACCESS_ABSTAIN, result.unwrap());
}

/// `NestedTypeErrorVoterTest_Voter::supports()`:
/// `parent::supports($object, $attribute)`.
fn nested_supports(attribute: &Value, subject: &Value) -> Result<bool, Error> {
    let attribute = string_attribute(attribute, "NestedTypeErrorVoterTest_Voter", "supports")?;
    VoterTestVoter.supports(subject, &Value::from(attribute))
}

/// `NestedVoteVoterTest_Voter::supports()`: the vote of a
/// `WidenedSupportsVoterTest_Voter`.
fn nested_vote(attribute: &Value, subject: &Value) -> Result<bool, Error> {
    string_attribute(attribute, "NestedVoteVoterTest_Voter", "supports")?;
    let widened = SupportsVoter(|_, _| Ok(true));
    let result = vote(
        &widened,
        &NullToken::new_ref(),
        subject,
        &[std_class()],
        None,
    )?;
    Ok(result == ACCESS_GRANTED)
}

#[rstest]
#[case::testVoteWithTypeErrorFromNestedSupportsCall(nested_supports, "supports")]
#[case::testVoteWithTypeErrorFromNestedVote(nested_vote, "voteOnAttribute")]
fn nested_type_errors(
    #[case] supports: fn(&Value, &Value) -> Result<bool, Error>,
    #[case] method: &str,
) {
    let e = vote(
        &SupportsVoter(supports),
        &NullToken::new_ref(),
        &std_class(),
        &[Value::from("EDIT")],
        None,
    )
    .unwrap_err();

    assert!(e.is_a("\\TypeError"));
    assert_eq!(
        format!(
            "VoterTest_Voter::{method}(): Argument #1 ($attribute) must be of type string, stdClass given"
        ),
        e.message
    );
}

// RoleHierarchyTest

fn canonical(mut roles: Vec<String>) -> Vec<String> {
    roles.sort();
    roles
}

fn hierarchy(entries: &[(&str, &[&str])]) -> RoleHierarchy {
    RoleHierarchy::new(
        entries
            .iter()
            .map(|(main, roles)| ((*main).to_owned(), crate::common::roles(roles)))
            .collect(),
    )
}

#[test]
fn testGetReachableRoleNames() {
    let role = hierarchy(&[
        ("ROLE_ADMIN", &["ROLE_USER"]),
        ("ROLE_SUPER_ADMIN", &["ROLE_ADMIN", "ROLE_FOO"]),
    ]);
    let reachable = |r: &[&str]| canonical(role.get_reachable_role_names(&roles(r)));

    assert_eq!(canonical(roles(&["ROLE_USER"])), reachable(&["ROLE_USER"]));
    assert_eq!(canonical(roles(&["ROLE_FOO"])), reachable(&["ROLE_FOO"]));
    assert_eq!(
        canonical(roles(&["ROLE_ADMIN", "ROLE_USER"])),
        reachable(&["ROLE_ADMIN"])
    );
    assert_eq!(
        canonical(roles(&["ROLE_FOO", "ROLE_ADMIN", "ROLE_USER"])),
        reachable(&["ROLE_FOO", "ROLE_ADMIN"])
    );
    assert_eq!(
        canonical(roles(&[
            "ROLE_SUPER_ADMIN",
            "ROLE_ADMIN",
            "ROLE_FOO",
            "ROLE_USER"
        ])),
        reachable(&["ROLE_SUPER_ADMIN"])
    );
    assert_eq!(
        canonical(roles(&[
            "ROLE_SUPER_ADMIN",
            "ROLE_ADMIN",
            "ROLE_FOO",
            "ROLE_USER"
        ])),
        reachable(&["ROLE_SUPER_ADMIN", "ROLE_SUPER_ADMIN"])
    );
}

#[test]
fn testGetParentRoleNames() {
    let role = hierarchy(&[
        ("ROLE_ADMIN", &["ROLE_USER"]),
        ("ROLE_SUPER_ADMIN", &["ROLE_ADMIN", "ROLE_FOO"]),
        ("ROLE_USER", &["ROLE_BAR"]),
    ]);
    let parents = |r: &[&str]| canonical(role.get_parent_role_names(&roles(r)));

    assert_eq!(
        canonical(roles(&["ROLE_SUPER_ADMIN"])),
        parents(&["ROLE_SUPER_ADMIN"])
    );
    assert_eq!(
        canonical(roles(&["ROLE_ADMIN", "ROLE_SUPER_ADMIN"])),
        parents(&["ROLE_ADMIN"])
    );
    assert_eq!(
        canonical(roles(&["ROLE_USER", "ROLE_ADMIN", "ROLE_SUPER_ADMIN"])),
        parents(&["ROLE_USER"])
    );
    assert_eq!(
        canonical(roles(&[
            "ROLE_BAR",
            "ROLE_ADMIN",
            "ROLE_SUPER_ADMIN",
            "ROLE_USER"
        ])),
        parents(&["ROLE_BAR"])
    );
    assert_eq!(
        canonical(roles(&["ROLE_SUPER_ADMIN"])),
        parents(&["ROLE_SUPER_ADMIN", "ROLE_SUPER_ADMIN"])
    );
    assert_eq!(
        canonical(roles(&["ROLE_SUPER_ADMIN", "ROLE_USER", "ROLE_ADMIN"])),
        parents(&["ROLE_SUPER_ADMIN", "ROLE_USER"])
    );
    assert_eq!(
        canonical(roles(&[
            "ROLE_BAR",
            "ROLE_FOO",
            "ROLE_ADMIN",
            "ROLE_SUPER_ADMIN",
            "ROLE_USER"
        ])),
        parents(&["ROLE_BAR", "ROLE_FOO"])
    );
}

#[test]
fn std_class_is_not_a_string_attribute() {
    // the TypeError message `string_attribute()` gives PHP's text
    let e = string_attribute(&std_class(), "V", "supports").unwrap_err();
    assert_eq!(
        "V::supports(): Argument #1 ($attribute) must be of type string, stdClass given",
        e.message
    );
}

/// `assertEquals($expected, $role->getReachableRoleNames($roles))`: the
/// lists are equal, with their order.
fn assert_reachable(role: &RoleHierarchy, given: &[&str], expected: &[&str]) {
    assert_eq!(
        roles(expected),
        role.get_reachable_role_names(&roles(given)),
        "{given:?}"
    );
}

#[test]
fn testGetReachableRoleNamesWithPlaceholders() {
    let role = hierarchy(&[
        ("ROLE_BAZ_*", &["ROLE_USER"]),
        ("ROLE_FOO_*", &["ROLE_BAZ_FOO"]),
        ("ROLE_BAR_*", &["ROLE_BAZ_BAR"]),
        ("ROLE_QUX_*_BAR", &["ROLE_FOOBAR"]),
    ]);

    assert_reachable(&role, &["ROLE_BAZ_A"], &["ROLE_BAZ_A", "ROLE_USER"]);
    assert_reachable(
        &role,
        &["ROLE_FOO_A"],
        &["ROLE_FOO_A", "ROLE_BAZ_FOO", "ROLE_USER"],
    );

    // Multiple roles matching the same placeholder
    assert_reachable(
        &role,
        &["ROLE_FOO_A", "ROLE_FOO_B"],
        &["ROLE_FOO_A", "ROLE_FOO_B", "ROLE_BAZ_FOO", "ROLE_USER"],
    );

    // Multiple roles matching multiple placeholders
    assert_reachable(
        &role,
        &["ROLE_FOO_A", "ROLE_BAR_A"],
        &[
            "ROLE_FOO_A",
            "ROLE_BAR_A",
            "ROLE_BAZ_FOO",
            "ROLE_BAZ_BAR",
            "ROLE_USER",
        ],
    );

    // Test placeholders don't match more than the pattern
    assert_reachable(&role, &["FOO_ROLE_FOO_A"], &["FOO_ROLE_FOO_A"]); // Doesn't start with ROLE_FOO_
    assert_reachable(&role, &["ROLE_QUX_A_BARA"], &["ROLE_QUX_A_BARA"]); // Doesn't end with _BAR
}

#[test]
fn testGetReachableRoleNamesWithRecursivePlaceholders() {
    let role = hierarchy(&[
        ("ROLE_FOO_*", &["ROLE_BAR_BAZ"]),
        ("ROLE_BAR_*", &["ROLE_FOO_BAZ"]),
        ("ROLE_QUX_*", &["ROLE_QUX_BAZ"]),
    ]);

    // ROLE_FOO_* expanded once
    assert_reachable(
        &role,
        &["ROLE_FOO_A"],
        &["ROLE_FOO_A", "ROLE_BAR_BAZ", "ROLE_FOO_BAZ"],
    );

    // ROLE_FOO_* expanded once even with multiple ROLE_FOO_* input roles
    assert_reachable(
        &role,
        &["ROLE_FOO_A", "ROLE_FOO_B"],
        &["ROLE_FOO_A", "ROLE_FOO_B", "ROLE_BAR_BAZ", "ROLE_FOO_BAZ"],
    );

    // ROLE_BAR_* expanded once with ROLE_FOO_A => ROLE_FOO_* => ROLE_BAR_BAZ => ROLE_BAR_* => ROLE_FOO_BAZ
    assert_reachable(
        &role,
        &["ROLE_FOO_A", "ROLE_BAR_A"],
        &["ROLE_FOO_A", "ROLE_BAR_A", "ROLE_BAR_BAZ", "ROLE_FOO_BAZ"],
    );

    // Self matching placeholder
    assert_reachable(&role, &["ROLE_QUX_A"], &["ROLE_QUX_A", "ROLE_QUX_BAZ"]);
    assert_reachable(&role, &["ROLE_QUX_BAZ"], &["ROLE_QUX_BAZ"]);
}

#[test]
fn testInvalidPlaceholderSyntaxAreNotResolved() {
    let role = hierarchy(&[
        ("ROLE_FOO*", &["ROLE_FOOBAR"]),
        ("ROLE_*FOO", &["ROLE_FOOBAR"]),
        ("ROLE_FOO_*BAR", &["ROLE_FOOBAR"]),
        ("ROLE_FOO*_BAR", &["ROLE_FOOBAR"]),
    ]);

    assert_reachable(&role, &["ROLE_FOOA"], &["ROLE_FOOA"]);
    assert_reachable(&role, &["ROLE_AFOO"], &["ROLE_AFOO"]);
    assert_reachable(&role, &["ROLE_FOO_ABAR"], &["ROLE_FOO_ABAR"]);
    assert_reachable(&role, &["ROLE_FOOA_BAR"], &["ROLE_FOOA_BAR"]);
}

#[test]
fn testPlaceholderMatchingARoleHoldingARegexDelimiter() {
    let role = hierarchy(&[("ROLE_A/B_*", &["ROLE_USER"])]);

    assert_reachable(&role, &["ROLE_A/B_READ"], &["ROLE_A/B_READ", "ROLE_USER"]);
}

#[test]
fn testGetParentRoleNamesDoesNotReturnPlaceholders() {
    let role = hierarchy(&[
        ("ROLE_FOO_*", &["ROLE_USER"]),
        ("ROLE_ADMIN", &["ROLE_USER"]),
    ]);

    assert_eq!(
        roles(&["ROLE_USER", "ROLE_ADMIN"]),
        role.get_parent_role_names(&roles(&["ROLE_USER"]))
    );
}

/// `assertEqualsCanonicalizing()`: the same roles, in any order.
fn sorted(mut roles: Vec<String>) -> Vec<String> {
    roles.sort();
    roles
}

#[rstest]
#[case::user(
    "ROLE_USER",
    &["ROLE_USER", "ROLE_READER", "ROLE_BLOG_EDITOR", "ROLE_WRITER", "ROLE_ADMIN", "ROLE_BLOG_MODERATOR", "GUEST"]
)]
#[case::reader(
    "ROLE_READER",
    &["ROLE_READER", "ROLE_BLOG_EDITOR", "ROLE_BLOG_MODERATOR", "ROLE_ADMIN", "GUEST"]
)]
#[case::writer("ROLE_WRITER", &["ROLE_WRITER", "ROLE_BLOG_EDITOR", "ROLE_ADMIN"])]
fn testGetParentRoleNamesWithPlaceholders(#[case] role: &str, #[case] expected: &[&str]) {
    let hierarchy = hierarchy(&[
        ("ROLE_*", &["ROLE_USER"]),
        ("ROLE_BLOG_*", &["ROLE_READER"]),
        ("ROLE_BLOG_EDITOR", &["ROLE_WRITER"]),
        ("ROLE_ADMIN", &["ROLE_BLOG_EDITOR", "ROLE_BLOG_MODERATOR"]),
        ("GUEST", &["ROLE_READER"]),
    ]);

    assert_eq!(
        sorted(roles(expected)),
        sorted(hierarchy.get_parent_role_names(&roles(&[role])))
    );
}
