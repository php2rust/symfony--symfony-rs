//! Port of `Tests/DataCollector/SecurityDataCollectorTest.php`.
//!
//! The mocked `FirewallMap`s are real ones whose only context matches
//! every request; the stubbed `TraceableAccessDecisionManager` is a
//! [`TraceableAccessDecisions`] that returns the stubbed values.
//! `assertEquals()` on the decision log is PHP's `==` (`loose_equals`),
//! under which a `ClassStub` equals its class name.
//!
//! Upstream: symfony/security-bundle Tests/DataCollector/SecurityDataCollectorTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::data_collector::{
    LinkMatcher, SecurityDataCollector, TraceableAccessDecisions,
};
use php2rs_rustfony_security_bundle::debug::TraceableFirewallListener;
use php2rs_rustfony_security_bundle::dependency_injection::main_configuration::MainConfiguration;
use php2rs_rustfony_security_bundle::event_listener::VoteListener;
use php2rs_rustfony_security_bundle::event_listener::firewall_listener::Map;
use php2rs_rustfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
    FirewallContextLocator, FirewallMap,
};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::data_collector::{DataCollectorInterface, LateDataCollectorInterface};
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::profiler::ProfiledCollector as _;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_security_core::Error;
use symfony_security_core::authentication::AuthenticationTrustResolver;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{
    SwitchUserToken, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::authorization::traceable_access_decision_manager::{
    DecisionLog, VoterDetail,
};
use symfony_security_core::authorization::voter::authenticated_voter::AuthenticatedVoter;
use symfony_security_core::authorization::voter::role_voter::RoleVoter;
use symfony_security_core::authorization::voter::traceable_voter::TraceableVoter;
use symfony_security_core::authorization::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, Vote, VoterInterface,
};
use symfony_security_core::authorization::{
    AccessDecisionManager, AccessDecisionManagerInterface as _, TraceableAccessDecisionManager,
};
use symfony_security_core::role::{RoleHierarchy, RoleHierarchyInterface};
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::event::TokenDeauthenticatedEvent;
use symfony_security_http::firewall::FirewallListenerInterface;
use symfony_security_http::impersonate::{ImpersonateUrlGenerator, SwitchUserConfigs};
use symfony_security_http::logout::LogoutUrlGenerator;
use symfony_var_dumper::Data;

use crate::definitions::item;
use crate::routes::{self, Matcher, TokenManager};

const USERNAME_PASSWORD_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken";
const SWITCH_USER_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\SwitchUserToken";
const DUMMY_VOTER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\DataCollector\\DummyVoter";

/// `final class DummyVoter implements VoterInterface`.
struct DummyVoter;

impl VoterInterface for DummyVoter {
    fn vote(
        &self,
        _: &TokenRef,
        _: &Value,
        _: &[Value],
        _: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        Ok(ACCESS_ABSTAIN)
    }

    fn name(&self) -> String {
        DUMMY_VOTER.to_owned()
    }
}

/// `new class implements EventDispatcherInterface`.
struct StubDispatcher;

impl EventDispatcherInterface for StubDispatcher {
    fn dispatch(&self, _: &mut dyn EventObject, _: Option<&str>) -> Result<(), Throwable> {
        Ok(())
    }
}

/// `createStub(TraceableAccessDecisionManager::class)`.
struct StubManager {
    strategy: &'static str,
    voters: Vec<Arc<dyn VoterInterface>>,
    decision_log: Vec<DecisionLog>,
}

impl TraceableAccessDecisions for StubManager {
    fn get_strategy(&self) -> String {
        self.strategy.to_owned()
    }

    fn get_voters(&self) -> Vec<Arc<dyn VoterInterface>> {
        self.voters.clone()
    }

    fn get_decision_log(&self) -> Vec<DecisionLog> {
        self.decision_log.clone()
    }
}

/// The context of every request.
struct Contexts {
    context: Arc<dyn FirewallContextInterface>,
    gets: AtomicUsize,
}

impl FirewallContextLocator for Contexts {
    fn get(
        &self,
        _: &str,
    ) -> Result<Arc<dyn FirewallContextInterface>, symfony_http_kernel::exception::Throwable> {
        self.gets.fetch_add(1, Ordering::SeqCst);
        Ok(Arc::clone(&self.context))
    }
}

/// A `FirewallMap` whose one context (for every request) has the
/// listeners and the config, with the locator that counts its `get()`
/// calls.
fn firewall_map(
    listeners: Vec<Arc<dyn FirewallListenerInterface>>,
    config: Option<FirewallConfig>,
) -> (Arc<Contexts>, Arc<FirewallMap>) {
    let contexts = Arc::new(Contexts {
        context: Arc::new(FirewallContext::new(
            listeners,
            None,
            None,
            config.map(Arc::new),
        )),
        gets: AtomicUsize::new(0),
    });
    let map = FirewallMap::new(
        Arc::clone(&contexts) as Arc<dyn FirewallContextLocator>,
        vec![("security.firewall.map.context.dummy".to_owned(), None)],
    );
    (contexts, Arc::new(map))
}

/// `new FirewallMap(new Container(), [])`.
fn empty_firewall_map() -> Arc<FirewallMap> {
    let contexts = Arc::new(Contexts {
        context: Arc::new(FirewallContext::new(Vec::new(), None, None, None)),
        gets: AtomicUsize::new(0),
    });
    Arc::new(FirewallMap::new(contexts, Vec::new()))
}

fn traceable_firewall(map: &Arc<FirewallMap>) -> Arc<TraceableFirewallListener> {
    Arc::new(TraceableFirewallListener::new(
        Map::Bundle(Arc::clone(map)),
        Arc::new(LogoutUrlGenerator::new(None, None, None)),
    ))
}

fn request() -> Request {
    Request::new(Parameters::default()).unwrap()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&v| v.to_owned()).collect()
}

fn user(name: &str, roles: &[&str]) -> UserRef {
    Arc::new(InMemoryUser::new(Some(name), Some("P4$$w0rD"), strings(roles), true).unwrap())
}

fn role_hierarchy() -> Arc<dyn RoleHierarchyInterface> {
    Arc::new(RoleHierarchy::new(vec![
        (
            "ROLE_ADMIN".to_owned(),
            strings(&["ROLE_USER", "ROLE_ALLOWED_TO_SWITCH"]),
        ),
        ("ROLE_OPERATOR".to_owned(), strings(&["ROLE_USER"])),
    ]))
}

fn token_storage(token: Option<TokenRef>) -> Arc<dyn TokenStorageInterface> {
    let storage = TokenStorage::new();
    storage.set_token(token).unwrap();
    Arc::new(storage)
}

/// `new \stdClass()`.
fn std_class() -> Value {
    Value::new_object(GenericObject::new("stdClass", PhpArray::new()))
}

/// `$data->getValue($recursive)` of a cloned value.
fn data_value(value: &Value, recursive: bool) -> Value {
    Data::from_value(value)
        .expect("a Data")
        .get_value(recursive)
}

fn string_array(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|&v| Value::from(v))))
}

fn count(value: &Value) -> usize {
    match value {
        Value::Array(array) => array.len(),
        value => {
            usize::try_from(Data::from_value(value).expect("a Data").count().unwrap()).unwrap()
        }
    }
}

fn collector(
    token_storage: Option<Arc<dyn TokenStorageInterface>>,
    role_hierarchy: Option<Arc<dyn RoleHierarchyInterface>>,
    access_decision_manager: Option<Arc<dyn TraceableAccessDecisions>>,
    firewall_map: Option<Map>,
    firewall: Option<Arc<TraceableFirewallListener>>,
) -> SecurityDataCollector {
    SecurityDataCollector::new(
        token_storage,
        role_hierarchy,
        None,
        access_decision_manager,
        firewall_map,
        firewall,
    )
}

#[test]
fn testCollectWhenSecurityIsDisabled() {
    let mut collector = collector(None, None, None, None, None);
    collector.collect(&request(), &Response::default(), None);

    assert_eq!("security", collector.get_name());
    assert!(!collector.is_enabled());
    assert!(!collector.is_authenticated());
    assert!(!collector.is_impersonated());
    assert_eq!(None, collector.get_impersonator_user());
    assert_eq!(None, collector.get_impersonation_exit_path());
    assert!(collector.get_token_class().is_null());
    assert!(!collector.supports_role_hierarchy());
    assert_eq!(0, count(&collector.get_roles()));
    assert_eq!(0, count(&collector.get_inherited_roles()));
    assert_eq!("", collector.get_user());
    assert!(collector.get_firewall().is_null());
}

#[test]
fn testCollectWhenAuthenticationTokenIsNull() {
    let mut collector = collector(
        Some(token_storage(None)),
        Some(role_hierarchy()),
        None,
        None,
        None,
    );
    collector.collect(&request(), &Response::default(), None);

    assert!(collector.is_enabled());
    assert!(!collector.is_authenticated());
    assert!(!collector.is_impersonated());
    assert_eq!(None, collector.get_impersonator_user());
    assert_eq!(None, collector.get_impersonation_exit_path());
    assert!(collector.get_token_class().is_null());
    assert!(collector.supports_role_hierarchy());
    assert_eq!(0, count(&collector.get_roles()));
    assert_eq!(0, count(&collector.get_inherited_roles()));
    assert_eq!("", collector.get_user());
    assert!(collector.get_firewall().is_null());
}

#[rstest]
// Basic roles
#[case::basic_roles(&["ROLE_USER"], &["ROLE_USER"], &[])]
// Inherited roles
#[case::inherited_roles(&["ROLE_ADMIN"], &["ROLE_ADMIN"], &["ROLE_USER", "ROLE_ALLOWED_TO_SWITCH"])]
#[case::two_roles(
    &["ROLE_ADMIN", "ROLE_OPERATOR"],
    &["ROLE_ADMIN", "ROLE_OPERATOR"],
    &["ROLE_USER", "ROLE_ALLOWED_TO_SWITCH"]
)]
fn testCollectAuthenticationTokenAndRoles(
    #[case] roles: &[&str],
    #[case] normalized_roles: &[&str],
    #[case] inherited_roles: &[&str],
) {
    let token: TokenRef = Arc::new(
        UsernamePasswordToken::new(user("hhamon", roles), "provider", strings(roles)).unwrap(),
    );

    let mut collector = collector(
        Some(token_storage(Some(token))),
        Some(role_hierarchy()),
        None,
        None,
        None,
    );
    collector.collect(&request(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);

    assert!(collector.is_enabled());
    assert!(collector.is_authenticated());
    assert!(!collector.is_impersonated());
    assert_eq!(None, collector.get_impersonator_user());
    assert_eq!(None, collector.get_impersonation_exit_path());
    assert!(
        data_value(&collector.get_token_class(), false)
            .identical(&Value::from(USERNAME_PASSWORD_TOKEN))
    );
    assert!(collector.supports_role_hierarchy());
    assert!(data_value(&collector.get_roles(), true).identical(&string_array(normalized_roles)));
    assert!(
        data_value(&collector.get_inherited_roles(), true)
            .identical(&string_array(inherited_roles))
    );
    assert_eq!("hhamon", collector.get_user());
}

#[test]
fn testCollectSwitchUserToken() {
    let admin_token: TokenRef = Arc::new(
        UsernamePasswordToken::new(
            user("yceruto", &["ROLE_ADMIN"]),
            "provider",
            strings(&["ROLE_ADMIN"]),
        )
        .unwrap(),
    );
    let token: TokenRef = Arc::new(
        SwitchUserToken::new(
            user("hhamon", &["ROLE_USER"]),
            "provider",
            strings(&["ROLE_USER"]),
            admin_token,
            None,
        )
        .unwrap(),
    );

    let mut collector = collector(
        Some(token_storage(Some(token))),
        Some(role_hierarchy()),
        None,
        None,
        None,
    );
    collector.collect(&request(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);

    assert!(collector.is_enabled());
    assert!(collector.is_authenticated());
    assert!(collector.is_impersonated());
    assert_eq!(
        Some("yceruto".to_owned()),
        collector.get_impersonator_user()
    );
    assert!(
        data_value(&collector.get_token_class(), false).identical(&Value::from(SWITCH_USER_TOKEN))
    );
    assert!(collector.supports_role_hierarchy());
    assert!(data_value(&collector.get_roles(), true).identical(&string_array(&["ROLE_USER"])));
    assert!(data_value(&collector.get_inherited_roles(), true).identical(&string_array(&[])));
    assert_eq!("hhamon", collector.get_user());
}

#[rstest]
#[case::lazy_firewall_not_triggered(true, FirewallConfigOptions::default(), None, false)]
#[case::firewall_already_run(true, FirewallConfigOptions::default(), Some("_security_main"), true)]
#[case::stateless_firewall(
    true,
    FirewallConfigOptions { stateless: true, ..FirewallConfigOptions::default() },
    None,
    true
)]
#[case::security_disabled(
    true,
    FirewallConfigOptions { security_enabled: false, ..FirewallConfigOptions::default() },
    None,
    true
)]
#[case::stateful_request(false, FirewallConfigOptions::default(), None, true)]
fn testCollectDoesNotTriggerLazyFirewallOnStatelessRequest(
    #[case] stateless: bool,
    #[case] options: FirewallConfigOptions,
    #[case] firewall_run: Option<&str>,
    #[case] expected_initialized: bool,
) {
    let initialized = Arc::new(AtomicUsize::new(0));
    let storage = TokenStorage::new();
    let initializer = Arc::clone(&initialized);
    storage.set_initializer(Some(Box::new(move || {
        initializer.fetch_add(1, Ordering::SeqCst);
        Ok(())
    })));

    let mut attributes = php2rs_compatibility_tools::value::php_array!["_stateless" => stateless];
    if let Some(run) = firewall_run {
        attributes.insert("_security_firewall_run", Value::from(run));
    }
    let request = Request::new(Parameters {
        attributes,
        ..Parameters::default()
    })
    .unwrap();
    let config = FirewallConfig::new("main", "security.user_checker.main", options);
    let (_, map) = firewall_map(Vec::new(), Some(config));

    let mut collector = collector(
        Some(Arc::new(storage)),
        None,
        None,
        Some(Map::Bundle(map)),
        None,
    );
    collector.collect(&request, &Response::default(), None);

    assert!(collector.is_enabled());
    assert!(!collector.is_authenticated());
    assert_eq!(
        expected_initialized,
        initialized.load(Ordering::SeqCst) == 1
    );
}

#[test]
fn testGetFirewall() {
    let firewall_config = FirewallConfig::new(
        "dummy",
        "security.request_matcher.dummy",
        FirewallConfigOptions {
            request_matcher: Some("security.user_checker.dummy".to_owned()),
            ..FirewallConfigOptions::default()
        },
    );
    let (contexts, map) = firewall_map(Vec::new(), Some(firewall_config.clone()));

    let mut collector = collector(
        None,
        None,
        None,
        Some(Map::Bundle(Arc::clone(&map))),
        Some(traceable_firewall(&map)),
    );
    collector.collect(&request(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);
    // expects($this->once())->method('getFirewallConfig')
    assert_eq!(1, contexts.gets.load(Ordering::SeqCst));
    let collected = collector.get_firewall();
    let collected = Data::from_value(&collected).expect("a Data");
    let get = |name: &str| collected.get(&Key::from(name));
    let optional = |value: Option<&str>| value.map_or(Value::Null, Value::from);

    assert!(get("name").identical(&Value::from(firewall_config.get_name())));
    assert!(get("request_matcher").identical(&optional(firewall_config.get_request_matcher())));
    assert!(get("security_enabled").identical(&Value::Bool(firewall_config.is_security_enabled())));
    assert!(get("stateless").identical(&Value::Bool(firewall_config.is_stateless())));
    assert!(get("provider").identical(&optional(firewall_config.get_provider())));
    assert!(get("context").identical(&optional(firewall_config.get_context())));
    assert!(get("entry_point").identical(&optional(firewall_config.get_entry_point())));
    assert!(
        get("access_denied_handler")
            .identical(&optional(firewall_config.get_access_denied_handler()))
    );
    assert!(get("access_denied_url").identical(&optional(firewall_config.get_access_denied_url())));
    assert!(get("user_checker").identical(&Value::from(firewall_config.get_user_checker())));
    let authenticators: Vec<&str> = firewall_config
        .get_authenticators()
        .iter()
        .map(String::as_str)
        .collect();
    assert!(data_value(&get("authenticators"), false).identical(&string_array(&authenticators)));
}

#[test]
fn testGetFirewallReturnsNull() {
    let request = request();
    let response = Response::default();

    // Don't inject any firewall map
    let mut collector = collector(None, None, None, None, None);
    collector.collect(&request, &response, None);
    assert!(collector.get_firewall().is_null());

    // Inject an instance that is not context aware
    let map = empty_firewall_map();

    let mut collector = collector_with_map(&map);
    collector.collect(&request, &response, None);
    assert!(collector.get_firewall().is_null());

    // Null config
    let map = empty_firewall_map();

    let mut collector = collector_with_map(&map);
    collector.collect(&request, &response, None);
    assert!(collector.get_firewall().is_null());
}

fn collector_with_map(map: &Arc<FirewallMap>) -> SecurityDataCollector {
    collector(
        None,
        None,
        None,
        Some(Map::Bundle(Arc::clone(map))),
        Some(traceable_firewall(map)),
    )
}

/// `new class extends AbstractListener`.
#[derive(Default)]
struct CountingListener {
    call_count: AtomicUsize,
}

impl FirewallListenerInterface for CountingListener {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Firewall\\AbstractListener@anonymous"
    }

    fn supports(
        &self,
        _: &RequestHandle,
    ) -> Result<Option<bool>, symfony_http_kernel::exception::Throwable> {
        Ok(Some(true))
    }

    fn authenticate(
        &self,
        _: &mut RequestEvent,
    ) -> Result<(), symfony_http_kernel::exception::Throwable> {
        self.call_count.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// `createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(
        &self,
        _: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, symfony_http_kernel::exception::Throwable> {
        unreachable!()
    }
}

#[test]
fn testGetListeners() {
    let request = Handle::new(request());
    let mut event = RequestEvent::new(
        Arc::new(StubKernel),
        request.clone(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );
    let mut response = Response::default();
    event.set_response(Handle::new(response.clone()));
    let listener = Arc::new(CountingListener::default());
    let (_, map) = firewall_map(vec![listener.clone()], None);

    let firewall = traceable_firewall(&map);
    firewall.on_kernel_request(&mut event).unwrap();

    let mut collector = collector(
        None,
        None,
        None,
        Some(Map::Bundle(Arc::clone(&map))),
        Some(firewall),
    );
    collector.collect_handle(&request, &mut response, None);

    assert_eq!(1, collector.get_listeners().len());
    LateDataCollectorInterface::late_collect(&mut collector);
    assert_eq!(1, listener.call_count.load(Ordering::SeqCst));
}

fn detail(voter: &Arc<dyn VoterInterface>, attributes: &[&str], vote: i32) -> VoterDetail {
    VoterDetail {
        voter: Arc::clone(voter),
        attributes: attributes.iter().map(|&a| Value::from(a)).collect(),
        vote,
        reasons: Vec::new(),
    }
}

fn log(attributes: &[&str], result: bool, voter_details: Vec<VoterDetail>) -> DecisionLog {
    DecisionLog {
        attributes: attributes.iter().map(|&a| Value::from(a)).collect(),
        object: std_class(),
        voter_details,
        result: Some(result),
    }
}

/// An expected `voter_details` entry.
fn expected_detail(class: &str, attributes: &[&str], vote: i32) -> Value {
    let mut detail = PhpArray::new();
    detail.insert("class", Value::from(class));
    detail.insert("attributes", string_array(attributes));
    detail.insert("vote", Value::Int(i64::from(vote)));
    detail.insert("reasons", Value::Array(PhpArray::new()));
    Value::Array(detail)
}

/// An expected decision log entry.
fn expected_log(attributes: &[&str], result: bool, details: Vec<Value>) -> Value {
    let mut entry = PhpArray::new();
    entry.insert("attributes", string_array(attributes));
    entry.insert("object", std_class());
    entry.insert("result", Value::Bool(result));
    entry.insert("voter_details", Value::Array(PhpArray::list(details)));
    Value::Array(entry)
}

/// `array_map(fn (ClassStub $classStub): string => (string) $classStub,
/// $dataCollector->getVoters())`.
fn voter_classes(voters: &Value) -> Vec<String> {
    let Value::Array(voters) = voters else {
        panic!("an array");
    };
    voters
        .iter()
        .map(|(_, stub)| {
            let Value::Object(stub) = stub else {
                panic!("a ClassStub");
            };
            stub.to_php_string().unwrap().to_string_lossy().into_owned()
        })
        .collect()
}

fn decorated(voter: &Arc<dyn VoterInterface>) -> Arc<dyn VoterInterface> {
    Arc::new(TraceableVoter::new(
        Arc::clone(voter),
        Arc::new(StubDispatcher),
    ))
}

#[test]
fn testCollectCollectsDecisionLogWhenStrategyIsAffirmative() {
    let voter1: Arc<dyn VoterInterface> = Arc::new(DummyVoter);
    let voter2: Arc<dyn VoterInterface> = Arc::new(DummyVoter);

    let decorated_voter1 = decorated(&voter1);

    let strategy = MainConfiguration::STRATEGY_AFFIRMATIVE;

    let access_decision_manager = StubManager {
        strategy,
        voters: vec![Arc::clone(&decorated_voter1), decorated_voter1],
        decision_log: vec![log(
            &["view"],
            true,
            vec![
                detail(&voter1, &["view"], ACCESS_ABSTAIN),
                detail(&voter2, &["view"], ACCESS_ABSTAIN),
            ],
        )],
    };

    let mut data_collector = collector(
        None,
        None,
        Some(Arc::new(access_decision_manager)),
        None,
        None,
    );

    data_collector.collect(&request(), &Response::default(), None);

    let actual_decision_log = data_collector.get_access_decision_log();

    let expected_decision_log = Value::Array(PhpArray::list([expected_log(
        &["view"],
        true,
        vec![
            expected_detail(DUMMY_VOTER, &["view"], ACCESS_ABSTAIN),
            expected_detail(DUMMY_VOTER, &["view"], ACCESS_ABSTAIN),
        ],
    )]));

    assert!(
        loose_equals(&actual_decision_log, &expected_decision_log),
        "Wrong value returned by getAccessDecisionLog"
    );

    let actual_voter_classes = voter_classes(&data_collector.get_voters());

    let expected_voter_classes = strings(&[DUMMY_VOTER, DUMMY_VOTER]);

    assert_eq!(
        actual_voter_classes, expected_voter_classes,
        "Wrong value returned by getVoters"
    );

    assert_eq!(
        data_collector.get_voter_strategy(),
        strategy,
        "Wrong value returned by getVoterStrategy"
    );
}

#[test]
fn testCollectCollectsDecisionLogWhenStrategyIsUnanimous() {
    let voter1: Arc<dyn VoterInterface> = Arc::new(DummyVoter);
    let voter2: Arc<dyn VoterInterface> = Arc::new(DummyVoter);

    let decorated_voter1 = decorated(&voter1);

    let strategy = MainConfiguration::STRATEGY_UNANIMOUS;

    let access_decision_manager = StubManager {
        strategy,
        voters: vec![Arc::clone(&decorated_voter1), decorated_voter1],
        decision_log: vec![
            log(
                &["view", "edit"],
                false,
                vec![
                    detail(&voter1, &["view"], ACCESS_DENIED),
                    detail(&voter1, &["edit"], ACCESS_DENIED),
                    detail(&voter2, &["view"], ACCESS_GRANTED),
                    detail(&voter2, &["edit"], ACCESS_GRANTED),
                ],
            ),
            log(
                &["update"],
                true,
                vec![
                    detail(&voter1, &["update"], ACCESS_GRANTED),
                    detail(&voter2, &["update"], ACCESS_GRANTED),
                ],
            ),
        ],
    };

    let mut data_collector = collector(
        None,
        None,
        Some(Arc::new(access_decision_manager)),
        None,
        None,
    );

    data_collector.collect(&request(), &Response::default(), None);

    let actual_decision_log = data_collector.get_access_decision_log();

    let expected_decision_log = Value::Array(PhpArray::list([
        expected_log(
            &["view", "edit"],
            false,
            vec![
                expected_detail(DUMMY_VOTER, &["view"], ACCESS_DENIED),
                expected_detail(DUMMY_VOTER, &["edit"], ACCESS_DENIED),
                expected_detail(DUMMY_VOTER, &["view"], ACCESS_GRANTED),
                expected_detail(DUMMY_VOTER, &["edit"], ACCESS_GRANTED),
            ],
        ),
        expected_log(
            &["update"],
            true,
            vec![
                expected_detail(DUMMY_VOTER, &["update"], ACCESS_GRANTED),
                expected_detail(DUMMY_VOTER, &["update"], ACCESS_GRANTED),
            ],
        ),
    ]));

    assert!(
        loose_equals(&actual_decision_log, &expected_decision_log),
        "Wrong value returned by getAccessDecisionLog"
    );

    let actual_voter_classes = voter_classes(&data_collector.get_voters());

    let expected_voter_classes = strings(&[DUMMY_VOTER, DUMMY_VOTER]);

    assert_eq!(
        actual_voter_classes, expected_voter_classes,
        "Wrong value returned by getVoters"
    );

    assert_eq!(
        data_collector.get_voter_strategy(),
        strategy,
        "Wrong value returned by getVoterStrategy"
    );
}

#[test]
fn testGetVotersIfAccessDecisionManagerHasNoVoters() {
    let strategy = MainConfiguration::STRATEGY_AFFIRMATIVE;

    let access_decision_manager = StubManager {
        strategy,
        voters: Vec::new(),
        decision_log: vec![log(&["view"], true, Vec::new())],
    };

    let mut data_collector = collector(
        None,
        None,
        Some(Arc::new(access_decision_manager)),
        None,
        None,
    );

    data_collector.collect(&request(), &Response::default(), None);

    assert!(
        data_collector
            .get_voters()
            .identical(&Value::Array(PhpArray::new()))
    );
}

const IN_MEMORY_USER_PROVIDER: &str =
    "Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider";

/// `new UsernamePasswordToken(new InMemoryUser('jane', 'password'),
/// 'main', ['ROLE_USER'])`.
fn jane() -> TokenRef {
    UsernamePasswordToken::new(user("jane", &[]), "main", strings(&["ROLE_USER"]))
        .unwrap()
        .into_ref()
}

/// `new TokenDeauthenticatedEvent($token, new Request())`.
fn deauthenticated() -> TokenDeauthenticatedEvent {
    TokenDeauthenticatedEvent::new(jane(), Handle::new(request()))
}

/// The event with a reason and the in-memory user provider.
fn deauthenticated_because(reason: &str) -> TokenDeauthenticatedEvent {
    deauthenticated().with_reason(
        Some(reason.to_owned()),
        strings(&[IN_MEMORY_USER_PROVIDER]),
        None,
    )
}

/// `new SecurityDataCollector(new TokenStorage())`.
fn enabled_collector() -> SecurityDataCollector {
    collector(Some(token_storage(None)), None, None, None, None)
}

fn assert_identical(expected: PhpArray, actual: &Value) {
    assert!(Value::Array(expected).identical(actual), "{actual:?}");
}

/// `unserialize(serialize($collector))`.
fn unserialized(collector: &SecurityDataCollector) -> SecurityDataCollector {
    SecurityDataCollector::unserialized(&collector.serialize())
}

#[test]
fn testCollectDeauthentication() {
    let mut collector = enabled_collector();
    collector.collect_deauthentication(&deauthenticated_because("the user has changed"));
    collector.collect(&request(), &Response::default(), None);

    assert_identical(
        php_array![
            "reason" => "the user has changed",
            "providers" => php_array![IN_MEMORY_USER_PROVIDER],
            "user" => "jane",
        ],
        &collector.get_deauthentication(),
    );
}

#[test]
fn testDeauthenticationReachesEveryProfileOfTheRequest() {
    let mut collector = enabled_collector();
    collector.collect_deauthentication(&deauthenticated());

    // a sub-request finishes before the main one, so it collects first
    collector.collect(&request(), &Response::default(), None);
    assert!(!collector.get_deauthentication().is_null());

    collector.collect(&request(), &Response::default(), None);
    assert!(!collector.get_deauthentication().is_null());
}

#[test]
fn testResetClearsDeauthentication() {
    let mut collector = enabled_collector();
    collector.collect_deauthentication(&deauthenticated());
    collector.reset();
    collector.collect(&request(), &Response::default(), None);

    assert!(collector.get_deauthentication().is_null());
}

#[test]
fn testGetDeauthenticationAfterLateCollect() {
    let reason = "the user could not be found by any user provider";
    let mut collector = enabled_collector();
    collector.collect_deauthentication(&deauthenticated_because(reason));
    collector.collect(&request(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);

    assert_identical(
        php_array![
            "reason" => reason,
            "providers" => php_array![IN_MEMORY_USER_PROVIDER],
            "user" => "jane",
        ],
        &data_value(&collector.get_deauthentication(), true),
    );
}

/// The token storage of the impersonated user `hhamon`.
fn impersonated() -> Arc<dyn TokenStorageInterface> {
    let admin_token = UsernamePasswordToken::new(
        user("yceruto", &["ROLE_ADMIN"]),
        "provider",
        strings(&["ROLE_ADMIN"]),
    )
    .unwrap()
    .into_ref();
    let token = SwitchUserToken::new(
        user("hhamon", &["ROLE_USER"]),
        "provider",
        strings(&["ROLE_USER"]),
        admin_token,
        None,
    )
    .unwrap()
    .into_ref();
    token_storage(Some(token))
}

/// The collector of the impersonated user on `/profile`, after it
/// collected, with the routes of the URL generators, if there are any.
fn collect_impersonation(path: &str, routes: Option<&RouteCollection>) -> SecurityDataCollector {
    let token_storage = impersonated();
    let config = FirewallConfig::new(
        "dummy",
        "security.user_checker.dummy",
        FirewallConfigOptions {
            switch_user: Some(php_array![
                "parameter" => "_switch_user",
                "path" => path,
                "enable_csrf" => true,
                "csrf_parameter" => "_csrf_token",
                "csrf_token_id" => "switch_user",
            ]),
            ..FirewallConfigOptions::default()
        },
    );
    let (_, firewall_map) = firewall_map(Vec::new(), Some(config));

    let request = Handle::new(Request::create("/profile").unwrap());
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let context = RequestContext::default();
    let impersonate_url_generator = ImpersonateUrlGenerator::new(
        request_stack,
        Arc::clone(&firewall_map) as Arc<dyn SwitchUserConfigs>,
        Arc::clone(&token_storage),
    )
    .with_url_generator(routes.map(|routes| routes::generator(routes, &context)))
    .with_csrf_token_manager(Some(Arc::new(TokenManager::default())));

    let mut collector = collector(
        Some(token_storage),
        None,
        None,
        Some(Map::Bundle(firewall_map)),
        None,
    )
    .with_impersonate_url_generator(Some(Arc::new(impersonate_url_generator)));
    if let Some(routes) = routes {
        collector = collector.with_url_matcher(
            Some(Matcher::new(routes, &context)),
            php_array!["data-controller" => "csrf-protection"],
        );
    }
    collector.collect_handle(&request, &mut Response::default(), None);
    collector
}

#[test]
fn testCollectImpersonationExitPathFromTheUrlGenerator() {
    let collector = collect_impersonation("/switch-user", None);

    assert_eq!(
        Some("/switch-user?_switch_user=_exit&_csrf_token=T0K3N&_target_path=%2Fprofile"),
        collector.get_impersonation_exit_path().as_deref()
    );
}

/// `new Route($path)` with the methods.
fn route(path: &str, methods: &[&str]) -> Route {
    let mut route = Route::new(path).unwrap();
    route.set_methods(methods.iter().copied());
    route
}

/// A collection with the one route `app_logout`.
fn logout_routes(route: Route) -> RouteCollection {
    let mut routes = RouteCollection::default();
    routes.add("app_logout", route, 0);
    routes
}

/// `(new RequestContext())->setHost('app.example.com')`.
fn app_context() -> RequestContext {
    let mut context = RequestContext::default();
    context.set_host("app.example.com");
    context
}

/// `createLogoutCollector($logoutPath, $routes, $context, ...)`, after it
/// collected.
fn collect_logout_with(
    logout_path: &str,
    routes: &RouteCollection,
    context: &RequestContext,
    url_matcher: Option<Arc<dyn LinkMatcher>>,
    csrf_field_attr: PhpArray,
) -> SecurityDataCollector {
    let token = UsernamePasswordToken::new(
        user("hhamon", &["ROLE_USER"]),
        "main",
        strings(&["ROLE_USER"]),
    )
    .unwrap()
    .into_ref();
    let token_storage = token_storage(Some(token));

    let mut request = Request::create("/profile").unwrap();
    request.set_method(context.method().as_bytes());
    let request = Handle::new(request);
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let logout_url_generator = LogoutUrlGenerator::new(
        Some(request_stack),
        Some(routes::generator(routes, context)),
        Some(Arc::clone(&token_storage)),
    );
    logout_url_generator.register_listener(
        "main",
        logout_path,
        Some("logout"),
        Some("_csrf_token"),
        Some(Arc::new(TokenManager::default())),
        None,
    );

    let mut collector = SecurityDataCollector::new(
        Some(token_storage),
        None,
        Some(Arc::new(logout_url_generator)),
        None,
        None,
        None,
    )
    .with_url_matcher(url_matcher, csrf_field_attr);
    collector.collect_handle(&request, &mut Response::default(), None);
    collector
}

/// The same with a real matcher and the default attributes.
fn collect_logout(
    logout_path: &str,
    routes: &RouteCollection,
    context: &RequestContext,
) -> SecurityDataCollector {
    collect_logout_with(
        logout_path,
        routes,
        context,
        Some(Matcher::new(routes, context)),
        php_array!["data-controller" => "csrf-protection"],
    )
}

fn logout_form() -> PhpArray {
    php_array![
        "action" => "/logout",
        "fields" => php_array!["_csrf_token" => "T0K3N"],
        "csrf_field" => "_csrf_token",
        "csrf_field_attr" => php_array!["data-controller" => "csrf-protection"],
    ]
}

fn assert_form(expected: Option<PhpArray>, actual: Option<PhpArray>) {
    match (expected, actual) {
        (None, None) => {}
        (Some(expected), Some(actual)) => assert_identical(expected, &Value::Array(actual)),
        (_, actual) => panic!("{actual:?}"),
    }
}

/// `$collector->getLogoutForm()[$key]`.
fn logout_form_item(collector: &SecurityDataCollector, key: &str) -> Value {
    item(&collector.get_logout_form().unwrap(), key)
}

#[rstest]
#[case::get_only(&["GET"], false)]
#[case::post_only(&["POST"], true)]
#[case::any_method(&[], false)]
#[case::get_and_post(&["GET", "POST"], false)]
#[case::post_and_delete(&["POST", "DELETE"], true)]
#[case::delete_only(&["DELETE"], false)]
#[case::head_only(&["HEAD"], false)]
fn testCollectLogoutFormOnlyWhenTheLogoutRouteRejectsGet(
    #[values("app_logout", "/logout")] logout_path: &str,
    #[case] methods: &[&str],
    #[case] expects_form: bool,
) {
    let routes = logout_routes(route("/logout", methods));
    let mut context = RequestContext::default();
    context.set_method("POST");
    let matcher = Matcher::new(&routes, &context);

    let mut collector = collect_logout_with(
        logout_path,
        &routes,
        &context,
        Some(Arc::clone(&matcher) as Arc<dyn LinkMatcher>),
        php_array!["data-controller" => "csrf-protection"],
    );

    assert_eq!(
        Some("/logout?_csrf_token=T0K3N"),
        collector.get_logout_url().as_deref()
    );
    let expected = expects_form.then(logout_form);
    assert_form(expected.clone(), collector.get_logout_form());
    assert_eq!(b"POST", matcher.get_context().method().as_bytes());

    LateDataCollectorInterface::late_collect(&mut collector);
    assert_form(expected, unserialized(&collector).get_logout_form());
}

#[test]
fn testCollectLogoutFormStripsTheBaseUrl() {
    let routes = logout_routes(route("/logout", &["POST"]));
    let mut context = RequestContext::default();
    context.set_base_url("/index.php");

    let collector = collect_logout("app_logout", &routes, &context);

    assert_eq!(
        Value::from("/index.php/logout"),
        logout_form_item(&collector, "action")
    );
}

/// The logout URL is a link, without a form.
fn assert_only_link(url: &str, collector: &SecurityDataCollector) {
    assert_eq!(Some(url), collector.get_logout_url().as_deref());
    assert_form(None, collector.get_logout_form());
}

#[test]
fn testCollectNoLogoutFormWithoutUrlMatcher() {
    let collector = collect_logout_with(
        "app_logout",
        &logout_routes(route("/logout", &["POST"])),
        &RequestContext::default(),
        None,
        php_array!["data-controller" => "csrf-protection"],
    );

    assert_only_link("/logout?_csrf_token=T0K3N", &collector);
}

#[test]
fn testCollectNoLogoutFormWhenNoRouteMatchesTheLogoutPath() {
    let collector = collect_logout(
        "/logout",
        &RouteCollection::default(),
        &RequestContext::default(),
    );

    assert_only_link("/logout?_csrf_token=T0K3N", &collector);
}

#[test]
fn testCollectLogoutFormWhenOnlyAPostRequestMatchesTheConditionOfTheLogoutRoute() {
    let mut route = route("/logout", &[]);
    route.set_condition("request.isMethod('POST')");

    let collector = collect_logout(
        "app_logout",
        &logout_routes(route),
        &RequestContext::default(),
    );

    assert_eq!(
        Value::from("/logout"),
        logout_form_item(&collector, "action")
    );
}

/// `/logout` of `auth.example.com` for one method, and of
/// `app.example.com` for another one.
fn routes_of_two_hosts(auth_method: &str, app_method: &str) -> RouteCollection {
    let mut auth = route("/logout", &[auth_method]);
    auth.set_host("auth.example.com").expect("a host");
    let mut app = route("/logout", &[app_method]);
    app.set_host("app.example.com").expect("a host");
    let mut routes = logout_routes(auth);
    routes.add("app_other", app, 0);
    routes
}

#[test]
fn testCollectNoLogoutFormWhenTheGetOnlyLogoutRouteIsOnAnotherHost() {
    let collector = collect_logout(
        "app_logout",
        &routes_of_two_hosts("GET", "POST"),
        &app_context(),
    );

    assert_only_link("//auth.example.com/logout?_csrf_token=T0K3N", &collector);
}

#[test]
fn testCollectLogoutFormWhenThePostOnlyLogoutRouteIsOnAnotherHost() {
    let collector = collect_logout(
        "app_logout",
        &routes_of_two_hosts("POST", "GET"),
        &app_context(),
    );

    assert_eq!(
        Value::from("//auth.example.com/logout"),
        logout_form_item(&collector, "action")
    );
}

#[test]
fn testCollectLogoutFormWhenThePostOnlyLogoutRouteRequiresAnotherScheme() {
    let mut route = route("/logout", &["POST"]);
    route.set_schemes(["https"]);

    let collector = collect_logout("app_logout", &logout_routes(route), &app_context());

    assert_eq!(
        Value::from("https://app.example.com/logout"),
        logout_form_item(&collector, "action")
    );
}

#[test]
fn testCollectNoLogoutFormWhenTheLogoutPathIsNotUnderTheBaseUrl() {
    let mut context = RequestContext::default();
    context.set_base_url("/app");

    let collector = collect_logout(
        "/abc/logout",
        &logout_routes(route("/logout", &["POST"])),
        &context,
    );

    assert_only_link("/abc/logout?_csrf_token=T0K3N", &collector);
}

#[test]
fn testCollectLogoutFormWithCustomCsrfFieldAttributes() {
    let routes = logout_routes(route("/logout", &["POST"]));
    let context = RequestContext::default();

    let collector = collect_logout_with(
        "app_logout",
        &routes,
        &context,
        Some(Matcher::new(&routes, &context)),
        php_array!["data-csrf" => "on"],
    );

    assert_identical(
        php_array!["data-csrf" => "on"],
        &logout_form_item(&collector, "csrf_field_attr"),
    );
}

#[test]
fn testCollectLogoutFormWithoutCsrfProtection() {
    let routes = logout_routes(route("/logout", &["POST"]));
    let context = RequestContext::default();
    let token = UsernamePasswordToken::new(
        user("hhamon", &["ROLE_USER"]),
        "main",
        strings(&["ROLE_USER"]),
    )
    .unwrap()
    .into_ref();
    let token_storage = token_storage(Some(token));
    let logout_url_generator = LogoutUrlGenerator::new(
        None,
        Some(routes::generator(&routes, &context)),
        Some(Arc::clone(&token_storage)),
    );
    logout_url_generator.register_listener("main", "app_logout", None, None, None, None);

    let mut collector = SecurityDataCollector::new(
        Some(token_storage),
        None,
        Some(Arc::new(logout_url_generator)),
        None,
        None,
        None,
    )
    .with_url_matcher(
        Some(Matcher::new(&routes, &context)),
        php_array!["data-controller" => "csrf-protection"],
    );
    collector.collect(&request(), &Response::default(), None);

    assert_form(
        Some(php_array![
            "action" => "/logout",
            "fields" => PhpArray::new(),
            "csrf_field" => Value::Null,
            "csrf_field_attr" => PhpArray::new(),
        ]),
        collector.get_logout_form(),
    );
}

/// A matcher whose `match()` throws; it keeps the contexts that it gets.
#[derive(Default)]
struct FailingMatcher {
    calls: Mutex<Vec<String>>,
}

impl LinkMatcher for FailingMatcher {
    fn get_context(&self) -> RequestContext {
        RequestContext::default()
    }

    fn set_context(&self, context: RequestContext) {
        self.calls.lock().unwrap().push(format!(
            "{} {}",
            context.method().to_string_lossy(),
            context.path_info().to_string_lossy()
        ));
    }

    fn match_path(&self, _: &[u8]) -> Result<bool, symfony_http_kernel::exception::Throwable> {
        Err(PhpException::new(PhpClass::RuntimeException, "Condition failed.").throwable())
    }
}

#[test]
fn testCollectRestoresTheRequestContextWhenTheUrlMatcherFails() {
    let url_matcher = Arc::new(FailingMatcher::default());

    let collector = collect_logout_with(
        "app_logout",
        &logout_routes(route("/logout", &["POST"])),
        &RequestContext::default(),
        Some(Arc::clone(&url_matcher) as Arc<dyn LinkMatcher>),
        php_array!["data-controller" => "csrf-protection"],
    );

    // the second one is the original context
    assert_eq!(
        vec!["GET /logout".to_owned(), "GET /".to_owned()],
        *url_matcher.calls.lock().unwrap()
    );
    assert_only_link("/logout?_csrf_token=T0K3N", &collector);
}

#[test]
fn testGetLogoutFormFromAProfileWithoutIt() {
    let collector = SecurityDataCollector::unserialized(&php_array!["data" => PhpArray::new()]);

    assert_form(None, collector.get_logout_form());
    assert_form(None, collector.get_impersonation_exit_form());
}

#[rstest]
#[case::get_only(&["GET"], false)]
#[case::post_only(&["POST"], true)]
#[case::any_method(&[], false)]
#[case::get_and_post(&["GET", "POST"], false)]
#[case::delete_only(&["DELETE"], false)]
fn testCollectImpersonationExitFormOnlyWhenTheSwitchUserRouteRejectsGet(
    #[case] methods: &[&str],
    #[case] expects_form: bool,
) {
    let mut routes = RouteCollection::default();
    routes.add("app_switch_user", route("/switch-user", methods), 0);

    let collector = collect_impersonation("app_switch_user", Some(&routes));

    assert_eq!(
        Some("/switch-user?_switch_user=_exit&_csrf_token=T0K3N&_target_path=%2Fprofile"),
        collector.get_impersonation_exit_path().as_deref()
    );
    assert_form(
        expects_form.then(|| {
            php_array![
                "action" => "/switch-user",
                "fields" => php_array![
                    "_switch_user" => "_exit",
                    "_csrf_token" => "T0K3N",
                    "_target_path" => "/profile",
                ],
                "csrf_field" => "_csrf_token",
                "csrf_field_attr" => php_array!["data-controller" => "csrf-protection"],
            ]
        }),
        collector.get_impersonation_exit_form(),
    );
}

#[test]
fn testLateCollectReportsTheDecisionsMadeBeforeCollect() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let traceable = |voter: Arc<dyn VoterInterface>| -> Box<dyn VoterInterface> {
        Box::new(TraceableVoter::new(voter, dispatcher.clone()))
    };
    let access_decision_manager = Arc::new(TraceableAccessDecisionManager::new(Arc::new(
        AccessDecisionManager::new(
            vec![
                traceable(Arc::new(RoleVoter::new("ROLE_"))),
                traceable(Arc::new(AuthenticatedVoter::new(Box::new(
                    AuthenticationTrustResolver::default(),
                )))),
            ],
            None,
        ),
    )));
    dispatcher
        .add_subscriber(Arc::new(VoteListener::new(Arc::clone(
            &access_decision_manager,
        ))))
        .unwrap();
    let token = jane();

    access_decision_manager
        .decide(&token, &[Value::from("ROLE_USER")], &Value::Null, None)
        .unwrap();

    let mut data_collector = collector(
        None,
        None,
        Some(Arc::clone(&access_decision_manager) as Arc<dyn TraceableAccessDecisions>),
        None,
        None,
    );
    data_collector.collect(&request(), &Response::default(), None);

    access_decision_manager
        .decide(
            &token,
            &[Value::from("IS_AUTHENTICATED")],
            &Value::Null,
            None,
        )
        .unwrap();

    LateDataCollectorInterface::late_collect(&mut data_collector);

    let role_voter =
        php_array!["Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleVoter"];
    let decision_log = data_value(&data_collector.get_access_decision_log(), true);
    let Value::Array(decision_log) = decision_log else {
        panic!("{decision_log:?}");
    };
    assert_eq!(1, decision_log.len());
    let decision = decision_log.values().next().unwrap().as_array().unwrap();
    assert_identical(php_array!["ROLE_USER"], &item(decision, "attributes"));
    let details = item(decision, "voter_details");
    let classes = PhpArray::list(
        details
            .as_array()
            .unwrap()
            .values()
            .map(|detail| item(detail.as_array().unwrap(), "class")),
    );
    assert_identical(role_voter.clone(), &Value::Array(classes));
    assert_identical(role_voter, &data_value(&data_collector.get_voters(), true));
}

#[test]
fn testLateCollectAfterUnserialize() {
    let token = UsernamePasswordToken::new(
        user("jane", &["ROLE_ADMIN"]),
        "main",
        strings(&["ROLE_ADMIN"]),
    )
    .unwrap()
    .into_ref();
    let mut collector = collector(
        Some(token_storage(Some(token))),
        Some(role_hierarchy()),
        None,
        None,
        None,
    );
    collector.collect(&request(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);

    let mut collector = unserialized(&collector);
    LateDataCollectorInterface::late_collect(&mut collector);

    assert!(
        data_value(&collector.get_token_class(), false)
            .identical(&Value::from(USERNAME_PASSWORD_TOKEN))
    );
    let diagram = collector.get_roles_diagram().unwrap();
    assert!(diagram.contains("ROLE_ADMIN"), "{diagram}");
}
