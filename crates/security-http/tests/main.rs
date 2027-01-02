//! Tests of symfony-security-http: the upstream tests, ported. One binary;
//! each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod abstract_authenticator_test;
mod abstract_login_form_authenticator_test;
mod access_listener_test;
mod access_map_test;
mod access_token_authenticator_test;
mod application_authenticator_recorded;
mod application_authenticator_test;
mod application_objects_test;
mod authentication_method_badge_test;
mod authentication_proofs_listener_test;
mod authentication_utils_test;
mod authenticator_manager_test;
mod bearer_token_type_test;
mod cas2_handler_test;
mod chained_access_token_extractors_test;
mod channel_listener_test;
mod check_credentials_listener_test;
mod check_remember_me_conditions_listener_test;
mod clear_site_data_logout_listener_test;
mod client_secret_basic_test;
mod client_secret_jwt_test;
mod client_secret_post_test;
mod closure_voter_test;
mod common;
mod context_listener_test;
mod cookie_clearing_logout_listener_test;
mod csrf_protection_listener_test;
mod csrf_token_clearing_logout_listener_test;
mod default_authentication_failure_handler_test;
mod default_authentication_success_handler_test;
mod dpop_proof_factory_test;
mod dpop_sender_constraint_test;
mod dpop_token_type_test;
mod event_object_recorded;
mod exception_listener_test;
mod firewall_test;
mod fixtures;
mod form_encoded_body_access_token_authenticator_test;
mod form_login_authenticator_test;
mod header_access_token_authenticator_test;
mod http_basic_authenticator_test;
mod http_utils_test;
mod insufficient_scope_access_denied_handler_test;
mod is_csrf_token_valid_attribute_listener_test;
mod is_csrf_token_valid_test;
mod is_granted_attribute_listener_test;
mod is_granted_attribute_with_closure_listener_test;
mod is_granted_test;
mod json_login_authenticator_test;
mod jwe_test;
mod jws_test;
mod login_link_authenticator_test;
mod login_link_handler_test;
mod login_link_notification_test;
mod login_throttling_listener_test;
mod logout_listener_test;
mod logout_url_generator_test;
#[path = "../../http-foundation/tests/native_session/mod.rs"]
mod native_session;
mod no_client_authentication_test;
mod o_auth2_token_handler_test;
mod oauth2_scope_voter_test;
mod oidc_back_channel_logout_listener_test;
mod oidc_back_channel_logout_test;
mod oidc_client_test;
mod oidc_discovery_test;
mod oidc_end_session_listener_test;
mod oidc_ended_sessions_test;
mod oidc_id_token_test;
mod oidc_jwks_test;
mod oidc_login_authenticator_test;
mod oidc_logout_token_test;
mod oidc_signature_verifier_test;
mod oidc_support;
mod oidc_token_generate_command_test;
mod oidc_token_generator_test;
mod oidc_token_handler_test;
mod oidc_token_refresh_listener_test;
mod oidc_token_refresher_test;
mod oidc_user_info_token_handler_test;
mod parameter_bag_utils_test;
mod password_migrating_listener_test;
mod persistent_remember_me_handler_test;
mod php_test;
mod private_key_jwt_test;
mod query_access_token_authenticator_test;
mod redirect_authentication_entry_point_test;
mod refreshed_user_checker_listener_test;
mod remember_me_authenticator_test;
mod remember_me_details_test;
mod remember_me_listener_test;
mod remote_user_authenticator_test;
mod response_listener_test;
mod security_token_value_resolver_test;
mod self_signed_tls_client_auth_test;
mod session_authentication_strategy_test;
mod session_logout_listener_test;
mod session_strategy_listener_test;
mod session_usage_test;
mod signature_remember_me_handler_test;
mod switch_user_listener_test;
mod target_path_trait_test;
mod tls_client_auth_test;
mod traceable_authenticator_test;
mod unsupported_reasons_test;
mod user_badge_test;
mod user_checker_listener_test;
mod user_not_found_password_check_listener_test;
mod user_provider_listener_test;
mod user_value_resolver_test;
mod x509_authenticator_test;
