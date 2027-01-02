//! An application's own voters, and the authorization checker, the
//! `Security` helper, the firewall map and a firewall's configuration
//! called by name on PHP values, checked against
//! `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name; the objects come from the constructors of the
//! services.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use php2rs_rustfony_security_bundle::services::{authorization_checker_of, register_classes};
use rstest::rstest;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::user::user_interface::{USER_INTERFACE, user_value};
use symfony_security_core::user::{InMemoryUser, UserRef};

pub type Case = Result<Value, Thrown>;

pub fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

pub fn list<const N: usize>(values: [Case; N]) -> Case {
    let values: Result<Vec<Value>, Thrown> = values.into_iter().collect();
    Ok(PhpArray::list(values?).into())
}

/// `new $class(...$arguments)`.
pub fn construct(class: &str, arguments: &PhpArray) -> Value {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
    constructor.call(arguments).unwrap()
}

/// `new ServiceLocator([$id => static fn () => $service])`.
fn locator(services: Vec<(&str, Value)>) -> Value {
    let services = services.into_iter().map(|(id, service)| {
        let entry = LocatorEntry::new(move |_| Ok(service.clone()));
        (id.to_owned(), entry)
    });
    ServiceLocator::new(services.collect()).into_value()
}

/// `OrderVoter` of the recorder.
#[derive(Debug, Default)]
struct OrderVoter(Mutex<Vec<Value>>);

const AUTHORIZATION_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationChecker";
const VOTER: &str = "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface";
const CACHEABLE_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\CacheableVoterInterface";

impl OrderVoter {
    fn log(&self, entry: PhpArray) {
        self.0.lock().unwrap().push(entry.into());
    }

    fn vote(&self, arguments: &[Value]) -> Case {
        let [token, subject, attributes, vote] = arguments else {
            panic!("four arguments")
        };
        let user = call(token, "getUser", &[])?;
        self.log(php_array![
            "vote",
            call(&user, "getUserIdentifier", &[])?,
            subject.clone(),
            attributes.clone(),
            vote.as_object()
                .map_or(Value::Null, |vote| vote.class().into())
        ]);
        if *subject == "broken".into() {
            return Err(Thrown::new("LogicException", "No order.", 0));
        }
        if *subject == "mine".into() {
            return Ok(1.into());
        }
        if !vote.is_null() {
            call(
                vote,
                "addReason",
                &["The order is of another customer.".into()],
            )?;
            call(vote, "addReason", &["It is locked.".into()])?;
        }
        Ok((-1).into())
    }
}

impl PhpObject for OrderVoter {
    fn class(&self) -> &'static str {
        "OrderVoter"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["OrderVoter", VOTER, CACHEABLE_VOTER].contains(&class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        let given = arguments.first()?.clone();
        Some(match name {
            "supportsAttribute" => {
                self.log(php_array![name, given.clone()]);
                let attribute = given.to_php_string()?;
                Ok(attribute.as_bytes().starts_with(b"ORDER_").into())
            }
            "supportsType" => {
                self.log(php_array![name, given.clone()]);
                Ok((given != "int".into()).into())
            }
            "vote" => self.vote(arguments),
            _ => return None,
        })
    }
}

/// `AnyVoter` of the recorder.
#[derive(Debug)]
struct AnyVoter;

impl PhpObject for AnyVoter {
    fn class(&self) -> &'static str {
        "AnyVoter"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["AnyVoter", VOTER].contains(&class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        (name == "vote").then(|| Ok(i64::from(arguments[1] == "any".into()).into()))
    }
}

/// `AppUser` of the recorder.
#[derive(Debug)]
pub struct AppUser;

impl PhpObject for AppUser {
    fn class(&self) -> &'static str {
        "AppUser"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["AppUser", USER_INTERFACE].contains(&class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Case> {
        Some(Ok(match name {
            "getRoles" => php_array!["ROLE_APP"].into(),
            "getUserIdentifier" => "app".into(),
            _ => return None,
        }))
    }
}

pub fn user() -> UserRef {
    let roles = vec!["ROLE_USER".to_owned()];
    Arc::new(InMemoryUser::new(Some("anna"), Some("pass"), roles, true).unwrap())
}

fn token_storage(signed_in: bool) -> Value {
    let storage = Arc::new(TokenStorage::new());
    if signed_in {
        let roles = vec!["ROLE_USER".to_owned()];
        let token = UsernamePasswordToken::new(user(), "main", roles).unwrap();
        storage.set_token(Some(Arc::new(token))).unwrap();
    }
    ServiceObject::value(
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage",
        &[
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
        ],
        storage,
    )
}

pub fn checker(voter: Value) -> Value {
    checker_with(voter, token_storage(true))
}

fn checker_with(voter: Value, token_storage: Value) -> Value {
    let manager = construct(
        "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager",
        &php_array![php_array![voter]],
    );
    construct(AUTHORIZATION_CHECKER, &php_array![token_storage, manager])
}

fn order_checker() -> Value {
    checker(Value::new_object(OrderVoter::default()))
}

/// `$ask($attribute, $subject)` of the recorder.
fn ask(attribute: &str, subject: impl Into<Value>) -> Case {
    let voter = Arc::new(OrderVoter::default());
    let checker = checker(Value::Object(Arc::clone(&voter) as _));
    let granted = call(&checker, "isGranted", &[attribute.into(), subject.into()])?;
    let log = voter.0.lock().unwrap().clone();
    list([Ok(granted), Ok(PhpArray::list(log).into())])
}

fn firewall_map(known: bool) -> Value {
    let class = |name: &str| format!("Symfony\\Bundle\\SecurityBundle\\Security\\{name}");
    let config = construct(
        &class("FirewallConfig"),
        &php_array![
            "main",
            "app.checker",
            "app.matcher",
            true,
            true,
            "app.users",
            "main",
            "app.entry",
            "app.denied",
            "/denied",
            php_array!["form_login", "remember_me"],
            php_array!["parameter" => "_switch_user"],
            php_array!["path" => "/logout"]
        ],
    );
    let context = construct(
        &class("FirewallContext"),
        &php_array![PhpArray::new(), Value::Null, Value::Null, config],
    );
    let entries = RewindableGenerator::new(
        move || {
            let entry = known.then(|| Ok(("main".into(), Value::Null)));
            Box::new(entry.into_iter())
        },
        known.into(),
    );
    construct(
        &class("FirewallMap"),
        &php_array![locator(vec![("main", context)]), entries.into_value()],
    )
}

fn helper(token_storage: Value, firewall_map: Value) -> Value {
    let voter = Value::new_object(OrderVoter::default());
    construct(
        "Symfony\\Bundle\\SecurityBundle\\Security",
        &php_array![locator(vec![
            ("security.token_storage", token_storage.clone()),
            (
                "security.authorization_checker",
                checker_with(voter, token_storage)
            ),
            ("security.firewall.map", firewall_map),
        ])],
    )
}

/// `$helper()` of the recorder.
fn signed_in() -> Value {
    helper(token_storage(true), firewall_map(true))
}

fn firewall_config(object: &Value) -> Case {
    let request = Handle::new(Request::new(Parameters::default()).unwrap());
    call(
        object,
        "getFirewallConfig",
        &[RequestObject::value(request)],
    )
}

fn read(config: &Value) -> Case {
    list(
        [
            "getName",
            "getUserChecker",
            "getRequestMatcher",
            "isSecurityEnabled",
            "isStateless",
            "getProvider",
            "getContext",
            "getEntryPoint",
            "getAccessDeniedHandler",
            "getAccessDeniedUrl",
            "getAuthenticators",
            "getSwitchUser",
            "getLogout",
        ]
        .map(|method| call(config, method, &[])),
    )
}

fn a_voter_without_a_cache() -> Case {
    list(["any", "none"].map(|subject| {
        let checker = checker(Value::new_object(AnyVoter));
        call(&checker, "isGranted", &["A".into(), subject.into()])
    }))
}

fn the_reasons() -> Value {
    let mut decision = AccessDecision::default();
    authorization_checker_of(&order_checker())
        .unwrap()
        .is_granted(&"ORDER_VIEW".into(), &"other".into(), Some(&mut decision))
        .unwrap();
    decision.get_message().into()
}

fn the_checker_for_a_user() -> Case {
    list(["mine", "other"].map(|subject| {
        let arguments = [user_value(&user()), "ORDER_VIEW".into(), subject.into()];
        call(&order_checker(), "isGrantedForUser", &arguments)
    }))
}

fn an_own_user() -> Case {
    let voter = Arc::new(OrderVoter::default());
    let checker = checker(Value::Object(Arc::clone(&voter) as _));
    let arguments = [
        Value::new_object(AppUser),
        "ORDER_VIEW".into(),
        "mine".into(),
    ];
    let granted = call(&checker, "isGrantedForUser", &arguments)?;
    let log = voter.0.lock().unwrap().clone();
    list([Ok(granted), Ok(PhpArray::list(log).into())])
}

fn the_helper() -> Case {
    let helper = signed_in();
    let granted = |subject: &str| {
        let arguments = ["ORDER_VIEW".into(), subject.into()];
        call(&helper, "isGranted", &arguments)
    };
    let token = call(&helper, "getToken", &[])?;
    list([
        granted("mine"),
        granted("other"),
        call(&call(&helper, "getUser", &[])?, "getUserIdentifier", &[]),
        Ok(token.as_object().unwrap().class().into()),
    ])
}

/// The result of a case, as the recorder writes it.
pub fn told(actual: Case) -> Outcome {
    match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    }
}

pub fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

#[rstest]
#[case::an_own_voter_grants("an_own_voter_grants", ask("ORDER_VIEW", "mine"))]
#[case::an_own_voter_denies("an_own_voter_denies", ask("ORDER_VIEW", "other"))]
#[case::an_attribute_it_does_not_support(
    "an_attribute_it_does_not_support",
    ask("ROLE_USER", "mine")
)]
#[case::a_type_it_does_not_support("a_type_it_does_not_support", ask("ORDER_VIEW", 5))]
#[case::an_own_voter_that_throws("an_own_voter_that_throws", ask("ORDER_VIEW", "broken"))]
#[case::a_voter_without_a_cache("a_voter_without_a_cache", a_voter_without_a_cache())]
#[case::the_reasons("the_reasons", Ok(the_reasons()))]
#[case::the_checker_for_a_user("the_checker_for_a_user", the_checker_for_a_user())]
#[case::an_own_user("an_own_user", an_own_user())]
#[case::the_helper("the_helper", the_helper())]
#[case::the_helper_without_a_token(
    "the_helper_without_a_token",
    list(["getUser", "getToken"].map(|method| call(&helper(token_storage(false), firewall_map(true)), method, &[])))
)]
#[case::the_helper_with_a_voter_that_throws(
    "the_helper_with_a_voter_that_throws",
    call(&signed_in(), "isGranted", &["ORDER_VIEW".into(), "broken".into()])
)]
#[case::the_firewall_of_the_helper(
    "the_firewall_of_the_helper",
    firewall_config(&signed_in()).and_then(|config| read(&config))
)]
#[case::the_firewall_of_the_map(
    "the_firewall_of_the_map",
    firewall_config(&firewall_map(true)).and_then(|config| read(&config))
)]
#[case::no_firewall(
    "no_firewall",
    list([firewall_config(&helper(token_storage(true), firewall_map(false))), firewall_config(&firewall_map(false))])
)]
fn the_security_services_do_what_php_does(#[case] name: &str, #[case] actual: Case) {
    assert_eq!(told(actual), recorded(name));
}
