//! `SecurityBundle`'s functional tests (`Tests/Functional`), on upstream's
//! functional `AppKernel` (`app.rs`) and test bundles (`bundles.rs`).
//!
//! Upstream: none

mod access_token_bundle;
mod access_token_scope_test;
mod access_token_test;
pub mod app;
mod authentication_commencing_test;
mod authenticator_bundle;
mod authenticator_test;
mod autowiring_types_test;
mod bundles;
mod csrf_form_login_bundle;
mod csrf_form_login_test;
mod decorating_handlers;
mod event_alias_test;
mod expression_language_provider_test;
mod firewall_entry_point_test;
mod form_login_bundle;
mod form_login_test;
mod is_granted_test;
mod json_login_bundle;
mod json_login_ldap_bundle;
mod json_login_ldap_test;
mod json_login_test;
mod localized_routes_as_path_test;
mod login_link_authentication_test;
mod login_link_bundle;
mod logout_test;
mod missing_user_provider_test;
mod oidc_back_channel_logout_test;
mod oidc_bundle;
mod oidc_login_route_loader_test;
mod pre_authenticated_test;
mod remember_me_bundle;
mod remember_me_cookie_test;
mod remember_me_test;
mod scenario;
mod security_routing_integration_test;
mod security_test;
mod security_test_bundle;
mod steps;
mod switch_user_test;
mod tokens;
