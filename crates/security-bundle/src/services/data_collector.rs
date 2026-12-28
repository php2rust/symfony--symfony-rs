//! The constructor of the `data_collector.security` service
//! (`SecurityDataCollector`), and the collector's class for the profiler
//! storages, which read it back from a profile.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::callable_of;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::profiler::services::{
    LATE_COLLECTOR, collector_of, collector_value, register_collector_class,
};
use symfony_http_kernel::services::argument;
use symfony_security_core::authorization::TraceableAccessDecisionManager;
use symfony_security_http::impersonate::ImpersonateUrlGenerator;
use symfony_security_http::logout::LogoutUrlGenerator;

use super::expression::role_hierarchy_of;
use super::object::ServiceObject;
use super::{add, router, subscriber, token_storage_of, type_error};
use crate::data_collector::event_listener::SecurityDataCollectorListener;
use crate::data_collector::security_data_collector::{
    LinkMatcher, SecurityDataCollector, TraceableAccessDecisions,
};
use crate::debug::TraceableFirewallListener;
use crate::event_listener::firewall_listener::Map;
use crate::security::firewall_map::FirewallMap;

const CLASS: &str = SecurityDataCollector::CLASS;

/// The traceable firewall listener a value holds.
fn traceable_firewall_listener_of(value: &Value) -> Option<Arc<TraceableFirewallListener>> {
    let object = callable_of(value)?;
    let any: Arc<dyn std::any::Any + Send + Sync> = object;
    any.downcast::<TraceableFirewallListener>().ok()
}

/// `new SecurityDataCollector($tokenStorage, $roleHierarchy,
/// $logoutUrlGenerator, $accessDecisionManager, $firewallMap,
/// $firewall, $impersonateUrlGenerator, $mermaidDumper, $urlMatcher,
/// $csrfFieldAttr)`: an argument this port cannot read as its type is taken
/// as `null` (a manager that is not traceable is what the collector
/// reads as none).
fn security_data_collector(arguments: &PhpArray) -> SecurityDataCollector {
    let manager: Option<Arc<dyn TraceableAccessDecisions>> =
        ServiceObject::<TraceableAccessDecisionManager>::of(&argument(
            arguments,
            3,
            "accessDecisionManager",
        ))
        .map(|manager| manager as Arc<dyn TraceableAccessDecisions>);
    SecurityDataCollector::new(
        token_storage_of(&argument(arguments, 0, "tokenStorage")),
        role_hierarchy_of(&argument(arguments, 1, "roleHierarchy")),
        ServiceObject::<LogoutUrlGenerator>::of(&argument(arguments, 2, "logoutUrlGenerator")),
        manager,
        ServiceObject::<FirewallMap>::of(&argument(arguments, 4, "firewallMap")).map(Map::Bundle),
        traceable_firewall_listener_of(&argument(arguments, 5, "firewall")),
    )
    .with_impersonate_url_generator(ServiceObject::<ImpersonateUrlGenerator>::of(&argument(
        arguments,
        6,
        "impersonateUrlGenerator",
    )))
    .with_url_matcher(
        router(arguments, 8, "urlMatcher").map(|matcher| matcher as Arc<dyn LinkMatcher>),
        argument(arguments, 9, "csrfFieldAttr")
            .as_array()
            .cloned()
            .unwrap_or_default(),
    )
}

/// Registers the constructor, and the class for the profiler storages.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    register_collector_class(
        CLASS,
        Arc::new(|data| Box::new(SecurityDataCollector::unserialized(data))),
    );
    add(registry, CLASS, |arguments| {
        let collector: Box<dyn ProfiledCollector> = Box::new(security_data_collector(arguments));
        Ok(collector_value(
            CLASS,
            Arc::new(Mutex::new(collector)),
            LATE_COLLECTOR,
            Vec::new(),
            None,
        ))
    });
    add(
        registry,
        SecurityDataCollectorListener::CLASS,
        |arguments| {
            let value = argument(arguments, 0, "dataCollector");
            let collector = collector_of(&value).ok_or_else(|| {
                type_error(
                    SecurityDataCollectorListener::CLASS,
                    0,
                    "dataCollector",
                    CLASS,
                    &value,
                )
            })?;
            Ok(subscriber(
                Arc::new(SecurityDataCollectorListener::new(collector)),
                &[],
            ))
        },
    );
}
