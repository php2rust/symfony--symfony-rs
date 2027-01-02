//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod async_decorator_trait_test;
mod async_response_test;
mod cache_policy_test;
mod caching_http_client_test;
mod component_http_client_test_case;
mod configuration_test;
mod curl_caster_test;
mod curl_client_state_test;
mod curl_http_client_test;
mod curl_response_test;
mod dechunker_test;
mod default_redactor_test;
mod dns_resolving_http_client_test;
mod event_source_http_client_test;
mod filter_ip_test;
mod generic_retry_strategy_test;
mod guzzle_http_handler_test;
mod har_file_response_factory_test;
mod har_file_test;
mod http_client_bundle_test;
mod http_client_data_collector_test;
mod http_client_kernel_test;
mod http_client_pass_test;
mod http_client_test_case;
mod http_client_trait_test;
mod http_exception_trait_test;
mod http_options_test;
mod httplug_client_test;
mod httplug_promise_test;
mod json_mock_response_test;
mod keep_alive_server;
mod mock_http_client_test;
mod mock_response_test;
mod native_http_client_test;
mod native_wrapper_test;
mod no_private_network_http_client_test;
mod php;
mod ping_webhook_message_handler_test;
mod plain_fopen_test;
mod psr18_client_test;
mod recorder;
mod recorder_http_client_test;
mod respond_and_close;
mod retryable_http_client_test;
mod scoping_http_client_test;
mod server_sent_event_test;
mod shutdown_clients;
mod stream_wrapper_test;
mod test_logger;
mod test_proxy_server;
mod test_socket_server;
mod throttling_http_client_test;
mod tls_trust_test;
mod traceable_http_client_test;
mod transport_response_trait_test;
mod unknown_size_stream;
mod uri_template_http_client_test;
mod user_stream_test;
