//! `Tests\Authorization\OAuth2ScopeVoterTest`.
//!
//! Upstream: symfony/security-http Tests/Authorization/OAuth2ScopeVoterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_security_http::authenticator::access_token_authenticator::SCOPE_ATTRIBUTE;
use php2rs_rustfony_security_http::authenticator::token::PostAuthenticationToken;
use php2rs_rustfony_security_http::authorization::OAuth2ScopeVoter;
use php2rs_rustfony_security_http::authorization::oauth2_scope_voter::{
    REQUIRED_SCOPES, get_required_scopes,
};
use rstest::rstest;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
};
use symfony_security_core::user::InMemoryUser;

fn strings(values: &[&str]) -> Vec<Value> {
    values.iter().map(|value| Value::from(*value)).collect()
}

fn token_without_scopes() -> TokenRef {
    let user = InMemoryUser::new(Some("john"), None, Vec::new(), true).unwrap();

    PostAuthenticationToken::new(Arc::new(user), "main", Vec::new())
        .unwrap()
        .into_ref()
}

fn create_token(scopes: &[&str]) -> TokenRef {
    let token = token_without_scopes();
    token
        .set_attribute(
            SCOPE_ATTRIBUTE,
            Value::Array(PhpArray::list(strings(scopes))),
        )
        .unwrap();
    token
}

fn vote(token: &TokenRef, attributes: &[Value]) -> i32 {
    OAuth2ScopeVoter
        .vote(token, &Value::Null, attributes, None)
        .unwrap()
}

/// The `Vote` that the voter fills.
fn cast(scopes: &[&str], attributes: &[&str]) -> Vote {
    let mut vote = Vote::default();
    OAuth2ScopeVoter
        .vote(
            &create_token(scopes),
            &Value::Null,
            &strings(attributes),
            Some(&mut vote),
        )
        .unwrap();
    vote
}

#[rstest]
#[case::the_granted_scope_is_required(&["profile:read"], strings(&["OAUTH2_SCOPE(profile:read)"]), ACCESS_GRANTED)]
#[case::one_of_the_granted_scopes_is_required(&["openid", "profile:read"], strings(&["OAUTH2_SCOPE(profile:read)"]), ACCESS_GRANTED)]
#[case::the_required_scope_was_not_granted(&["openid"], strings(&["OAUTH2_SCOPE(profile:read)"]), ACCESS_DENIED)]
#[case::no_scope_was_granted_at_all(&[], strings(&["OAUTH2_SCOPE(profile:read)"]), ACCESS_DENIED)]
#[case::scopes_are_case_sensitive(&["profile:read"], strings(&["OAUTH2_SCOPE(PROFILE:READ)"]), ACCESS_DENIED)]
#[case::every_scope_an_attribute_lists_is_required(&["openid", "profile:read"], strings(&["OAUTH2_SCOPE(openid profile:read)"]), ACCESS_GRANTED)]
#[case::one_missing_scope_denies_the_whole_attribute(&["openid"], strings(&["OAUTH2_SCOPE(openid profile:read)"]), ACCESS_DENIED)]
#[case::the_scopes_of_an_attribute_are_separated_by_any_run_of_spaces(&["openid", "profile:read"], strings(&["OAUTH2_SCOPE(  openid \t profile:read )"]), ACCESS_GRANTED)]
#[case::a_scope_required_twice(&["openid"], strings(&["OAUTH2_SCOPE(openid openid)"]), ACCESS_GRANTED)]
#[case::the_order_an_attribute_lists_its_scopes_in_does_not_matter(&["openid", "profile:read"], strings(&["OAUTH2_SCOPE(profile:read openid)"]), ACCESS_GRANTED)]
#[case::the_order_the_scopes_were_granted_in_does_not_matter(&["profile:read", "openid"], strings(&["OAUTH2_SCOPE(openid profile:read)"]), ACCESS_GRANTED)]
#[case::a_missing_scope_listed_first(&["profile:read"], strings(&["OAUTH2_SCOPE(openid profile:read)"]), ACCESS_DENIED)]
#[case::a_missing_scope_listed_last(&["profile:read"], strings(&["OAUTH2_SCOPE(profile:read openid)"]), ACCESS_DENIED)]
#[case::any_of_several_attributes_is_enough(&["openid"], strings(&["OAUTH2_SCOPE(profile:read)", "OAUTH2_SCOPE(openid)"]), ACCESS_GRANTED)]
#[case::none_of_several_attributes_is_granted(&["openid"], strings(&["OAUTH2_SCOPE(profile:read)", "OAUTH2_SCOPE(admin:manage)"]), ACCESS_DENIED)]
#[case::a_role_attribute_is_left_to_the_role_voter(&["profile:read"], strings(&["ROLE_USER"]), ACCESS_ABSTAIN)]
#[case::an_attribute_merely_starting_like_a_scope_one(&["profile:read"], strings(&["OAUTH2_SCOPE_profile:read"]), ACCESS_ABSTAIN)]
#[case::an_attribute_that_is_not_a_string(&["profile:read"], vec![StdClass::object(PhpArray::new())], ACCESS_ABSTAIN)]
#[case::an_attribute_listing_no_scope_at_all(&["profile:read"], strings(&["OAUTH2_SCOPE()"]), ACCESS_ABSTAIN)]
#[case::no_attribute_at_all(&["profile:read"], strings(&[]), ACCESS_ABSTAIN)]
fn testVote(#[case] scopes: &[&str], #[case] attributes: Vec<Value>, #[case] expected: i32) {
    assert_eq!(expected, vote(&create_token(scopes), &attributes));
}

#[rstest]
fn testVoteReportsTheScopesItDecidedOn() {
    assert_eq!(
        vec!["The access token was granted openid."],
        cast(&["openid"], &["OAUTH2_SCOPE(openid)"]).reasons
    );
    assert_eq!(
        vec!["The access token was not granted profile:read, admin:manage."],
        cast(
            &["openid"],
            &[
                "OAUTH2_SCOPE(openid profile:read)",
                "OAUTH2_SCOPE(admin:manage)"
            ]
        )
        .reasons
    );
}

#[rstest]
fn testTheReportedScopesFollowTheOrderTheAttributeListsThemIn() {
    assert_eq!(
        vec!["The access token was not granted profile:read."],
        cast(&["openid"], &["OAUTH2_SCOPE(openid profile:read)"]).reasons
    );
    assert_eq!(
        vec!["The access token was granted profile:read, openid."],
        cast(
            &["openid", "profile:read"],
            &["OAUTH2_SCOPE(profile:read openid)"]
        )
        .reasons
    );
}

#[rstest]
fn testADenyingVoteListsTheScopesTheDeniedAttributesRequire() {
    let required = |attributes: &[&str]| {
        cast(&["openid"], attributes)
            .extra_data
            .get(&Key::from(REQUIRED_SCOPES))
            .cloned()
    };

    assert_eq!(
        Some(Value::Array(PhpArray::list(strings(&[
            "openid",
            "profile:read",
            "admin:manage",
        ])))),
        required(&[
            "OAUTH2_SCOPE(openid profile:read)",
            "OAUTH2_SCOPE(openid admin:manage)",
        ])
    );
    assert_eq!(None, required(&["OAUTH2_SCOPE(openid)"]));
    assert_eq!(None, required(&["ROLE_USER"]));
}

#[rstest]
fn testVoteDeniesATokenCarryingNoScopeAttribute() {
    let token = token_without_scopes();

    assert_eq!(
        ACCESS_DENIED,
        vote(&token, &strings(&["OAUTH2_SCOPE(profile:read)"]))
    );
    assert_eq!(ACCESS_ABSTAIN, vote(&token, &strings(&["ROLE_USER"])));
}

/// A malformed attribute is abstained on rather than read as the scopes it
/// seems to list, so that a typo denies nothing and grants nothing.
#[rstest]
#[case::a_single_scope("OAUTH2_SCOPE(profile:read)", Some(&["profile:read"][..]))]
#[case::several_scopes("OAUTH2_SCOPE(openid profile:read)", Some(&["openid", "profile:read"][..]))]
#[case::an_attribute_of_another_voter("ROLE_USER", None)]
#[case::nothing_between_the_parentheses("OAUTH2_SCOPE()", None)]
#[case::only_spaces_between_the_parentheses("OAUTH2_SCOPE(   )", None)]
#[case::the_closing_parenthesis_is_missing("OAUTH2_SCOPE(profile:read", None)]
#[case::a_doubled_closing_parenthesis("OAUTH2_SCOPE(profile:read))", Some(&["profile:read)"][..]))]
#[case::trailing_characters("OAUTH2_SCOPE(profile:read)x", None)]
fn testGetRequiredScopes(#[case] attribute: &str, #[case] expected: Option<&[&str]>) {
    assert_eq!(
        expected.map(|scopes| scopes.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()),
        get_required_scopes(attribute)
    );
}

#[rstest]
fn testSupportsAttribute() {
    assert!(OAuth2ScopeVoter.supports_attribute("OAUTH2_SCOPE(profile:read)"));
    assert!(!OAuth2ScopeVoter.supports_attribute("ROLE_USER"));
    assert!(OAuth2ScopeVoter.supports_type("string"));
}
