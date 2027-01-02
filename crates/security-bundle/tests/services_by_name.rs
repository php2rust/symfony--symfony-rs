//! The access decision manager, the role hierarchy, the user provider, the
//! user checker and the access map, which PHP-style code makes by class
//! name and calls by method name, checked against the cases of the same
//! name in `tests/data/objects_by_name.json` (see `objects_by_name.rs`).
//!
//! Upstream: none

use std::slice;

use php2rs_compatibility_tools::value::{Handle, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::user::InMemoryUser;
use symfony_security_core::user::user_interface::user_value;

use crate::objects_by_name::{Case, call, construct, list, recorded, told};

fn user(identifier: &str, enabled: bool) -> Value {
    let user = InMemoryUser::new(Some(identifier), Some("pass"), Vec::new(), enabled);
    user_value(&user.unwrap().into_ref())
}

/// `new UsernamePasswordToken($anna, 'main', ['ROLE_USER'])`.
fn token() -> Value {
    let anna = InMemoryUser::new(Some("anna"), Some("pass"), Vec::new(), true).unwrap();
    let roles = vec!["ROLE_USER".to_owned()];
    let token = UsernamePasswordToken::new(anna.into_ref(), "main", roles).unwrap();
    Value::new_object(token)
}

fn the_access_decision_manager() -> Case {
    let voter = construct(
        "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleVoter",
        &php_array![],
    );
    let manager = construct(
        "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager",
        &php_array![php_array![voter]],
    );
    let token = token();
    let decide = |role: &str| {
        let roles = php_array![role].into();
        call(&manager, "decide", &[token.clone(), roles])
    };
    let more = [
        token.clone(),
        php_array!["ROLE_ADMIN", "ROLE_USER"].into(),
        Value::Null,
        Value::Null,
        true.into(),
    ];
    list([
        decide("ROLE_USER"),
        decide("ROLE_ADMIN"),
        call(&manager, "decide", &more),
    ])
}

fn the_role_hierarchy() -> Case {
    let hierarchy = construct(
        "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy",
        &php_array![php_array!["ROLE_ADMIN" => php_array!["ROLE_USER"]]],
    );
    let roles = php_array!["ROLE_ADMIN", "ROLE_X"].into();
    call(&hierarchy, "getReachableRoleNames", &[roles])
}

/// `new InMemoryUserProvider(['anna' => [...]])`.
fn user_provider() -> Value {
    let anna = php_array!["password" => "pass", "roles" => php_array!["ROLE_USER"]];
    construct(
        "Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider",
        &php_array![php_array!["anna" => anna]],
    )
}

fn the_user_provider() -> Case {
    let provider = user_provider();
    let user = call(&provider, "loadUserByIdentifier", &["anna".into()])?;
    let class = user.as_object().unwrap().class().into();
    list([
        call(&user, "getUserIdentifier", &[]),
        call(&call(&provider, "refreshUser", &[user])?, "getRoles", &[]),
        call(&provider, "supportsClass", &[class]),
        call(&provider, "supportsClass", &["stdClass".into()]),
    ])
}

fn user_checker() -> Value {
    construct(
        "Symfony\\Component\\Security\\Core\\User\\InMemoryUserChecker",
        &php_array![],
    )
}

fn the_user_checker() -> Case {
    let token = token();
    let anna = user("anna", true);
    list([
        call(&user_checker(), "checkPreAuth", slice::from_ref(&anna)),
        call(&user_checker(), "checkPostAuth", &[anna, token]),
    ])
}

fn the_access_map() -> Case {
    let matcher = construct(
        "Symfony\\Component\\HttpFoundation\\RequestMatcher\\PathRequestMatcher",
        &php_array!["^/a"],
    );
    let map = construct(
        "Symfony\\Component\\Security\\Http\\AccessMap",
        &php_array![],
    );
    let rule = [matcher, php_array!["ROLE_A"].into(), "https".into()];
    call(&map, "add", &rule)?;
    list(["/a", "/b"].map(|path| {
        let request = RequestObject::value(Handle::new(Request::create(path).unwrap()));
        call(&map, "getPatterns", &[request])
    }))
}

#[rstest]
#[case::decision_manager("the_access_decision_manager", the_access_decision_manager())]
#[case::role_hierarchy("the_role_hierarchy", the_role_hierarchy())]
#[case::user_provider("the_user_provider", the_user_provider())]
#[case::unknown_user(
    "a_user_that_is_not_there",
    call(&user_provider(), "loadUserByIdentifier", &["bert".into()])
)]
#[case::user_checker("the_user_checker", the_user_checker())]
#[case::disabled_user(
    "a_disabled_user",
    call(&user_checker(), "checkPreAuth", &[user("bert", false)])
)]
#[case::access_map("the_access_map", the_access_map())]
fn a_service_called_by_name_does_what_php_does(#[case] name: &str, #[case] actual: Case) {
    assert_eq!(told(actual), recorded(name));
}
