//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

// Other crates' tests share files of this directory: they name this crate
// by its dependency key.
extern crate php2rs_rustfony_http_foundation as symfony_http_foundation;

mod common;
mod files;
mod native_session;
mod session_handlers;

mod abstract_proxy_test;
mod abstract_session_handler_test;
mod accept_header_item_test;
mod accept_header_recorded;
mod accept_header_test;
mod attribute_bag_test;
mod attributes_request_matcher_test;
mod auto_expire_flash_bag_test;
mod bags_recorded;
mod binary_file_recorded;
mod binary_file_response_test;
mod cookie_recorded;
mod cookie_test;
mod event_stream_recorded;
mod event_stream_response_test;
mod expression_request_matcher_test;
mod file_bag_test;
mod file_test;
mod files_recorded;
mod flash_bag_test;
mod functional;
mod header_bag_test;
mod header_bags_recorded;
mod header_request_matcher_test;
mod header_utils_recorded;
mod header_utils_test;
mod host_request_matcher_test;
mod identity_marshaller_test;
mod input_bag_test;
mod ip_utils_recorded;
mod ip_utils_test;
mod ips_request_matcher_test;
mod is_json_request_matcher_test;
mod json_redirect_recorded;
mod json_response_test;
mod marshalling_session_handler_test;
mod metadata_bag_test;
mod method_request_matcher_test;
mod migrating_session_handler_test;
mod mock_array_session_storage_test;
mod mock_file_session_storage_test;
mod mongo_db_session_handler_test;
mod native_file_session_handler_test;
mod native_session_recorded;
mod native_session_storage_factory_test;
mod native_session_storage_test;
mod null_session_handler_test;
mod parameter_bag_test;
mod path_request_matcher_test;
mod pdo_session_handler_test;
mod php_bridge_session_storage_factory_test;
mod php_bridge_session_storage_test;
mod port_request_matcher_test;
mod query_parameter_request_matcher_test;
mod rate_limiter_abstract_request_rate_limiter_test;
mod redirect_response_test;
mod request_attribute_value_same_test;
mod request_matchers_recorded;
mod request_object_recorded;
mod request_object_test;
mod request_recorded;
mod request_session_recorded;
mod request_settings_test;
mod request_stack_test;
mod request_test;
mod request_vars;
mod response_cookie_value_same_test;
mod response_format_same_test;
mod response_has_cookie_test;
mod response_has_header_test;
mod response_header_bag_test;
mod response_header_location_same_test;
mod response_header_same_test;
mod response_is_redirected_test;
mod response_is_successful_test;
mod response_is_unprocessable_test;
mod response_object_recorded;
mod response_recorded;
mod response_status_code_same_test;
mod response_test;
mod sapi_recorded;
mod scheme_request_matcher_test;
mod server_bag_recorded;
mod server_bag_test;
mod session_factory_test;
mod session_handler_factory_test;
mod session_handler_proxy_test;
mod session_handlers_recorded;
mod session_has_flash_message_test;
mod session_id_interface_test;
mod session_recorded;
mod session_test;
mod streamed_json_recorded;
mod streamed_json_response_test;
mod streamed_response_recorded;
mod streamed_response_test;
mod strict_session_handler_test;
mod targeted_cache_control_test;
mod uploaded_file_test;
mod uri_signer_test;
