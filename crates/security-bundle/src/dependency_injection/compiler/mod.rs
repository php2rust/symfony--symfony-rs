//! `SecurityBundle`'s compiler passes (`DependencyInjection/Compiler/`).
//!
//! Upstream: none

mod add_expression_language_providers_pass;
mod add_security_voters_pass;
mod add_session_domain_constraint_pass;
mod make_firewalls_event_dispatcher_traceable_pass;
mod register_csrf_features_pass;
mod register_debug_role_hierarchy_pass;
mod register_entry_point_pass;
mod register_global_security_event_listeners_pass;
mod register_ldap_locator_pass;
mod register_token_usage_tracking_pass;
mod remove_security_data_collector_listener_pass;
mod remove_unused_channel_listener_pass;
mod replace_decorated_remember_me_handler_pass;
mod sort_firewall_listeners_pass;

pub use add_expression_language_providers_pass::AddExpressionLanguageProvidersPass;
pub use add_security_voters_pass::AddSecurityVotersPass;
pub use add_session_domain_constraint_pass::AddSessionDomainConstraintPass;
pub use make_firewalls_event_dispatcher_traceable_pass::MakeFirewallsEventDispatcherTraceablePass;
pub use register_csrf_features_pass::RegisterCsrfFeaturesPass;
pub use register_debug_role_hierarchy_pass::RegisterDebugRoleHierarchyPass;
pub use register_entry_point_pass::RegisterEntryPointPass;
pub use register_global_security_event_listeners_pass::RegisterGlobalSecurityEventListenersPass;
pub use register_ldap_locator_pass::RegisterLdapLocatorPass;
pub use register_token_usage_tracking_pass::RegisterTokenUsageTrackingPass;
pub use remove_security_data_collector_listener_pass::RemoveSecurityDataCollectorListenerPass;
pub use remove_unused_channel_listener_pass::RemoveUnusedChannelListenerPass;
pub use replace_decorated_remember_me_handler_pass::ReplaceDecoratedRememberMeHandlerPass;
pub use sort_firewall_listeners_pass::SortFirewallListenersPass;

/// Declares a compiler pass with no state: the struct, `CLASS` and `new()`.
macro_rules! pass {
    ($(#[$meta:meta])* $name:ident, $class:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl $name {
            #[doc = concat!("`", stringify!($name), "::class`.")]
            pub const CLASS: &'static str = $class;

            #[doc = concat!("`new ", stringify!($name), "()`.")]
            pub const fn new() -> Self {
                Self
            }
        }
    };
}
pub(crate) use pass;

/// `$container->getParameter($name)` as a list of strings (the values of
/// an array parameter such as `security.firewalls`).
pub(crate) fn string_list(
    container: &symfony_dependency_injection::ContainerBuilder,
    name: &str,
) -> symfony_dependency_injection::Result<Vec<String>> {
    Ok(container
        .get_parameter(name)?
        .as_array()
        .map_or_else(Vec::new, |a| {
            a.values().map(super::security_extension::string).collect()
        }))
}
