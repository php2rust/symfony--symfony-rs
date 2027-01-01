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

mod add_default_stamps_middleware_test;
mod batch_dispatcher_test;
mod bundle;
mod causation_stamp_test;
mod chain_integration_test;
mod chain_middleware_test;
mod chain_stamp_test;
mod claim_check_serializer_test;
mod consume_messages_command_test;
mod cooldown_status_test;
mod correlation_stamp_test;
mod debug_command_test;
mod decode_failed_message_middleware_test;
mod deduplicate_middleware_test;
mod deferred_batch_message_queue_test;
mod dispatch_after_current_bus_middleware_test;
mod dispatch_on_failure_integration_test;
mod dispatch_on_failure_listener_test;
mod dispatch_on_failure_middleware_test;
mod dispatch_on_failure_stamp_test;
mod dispatch_pcntl_signal_listener_test;
mod dispatch_task_test;
mod dummy_receiver;
mod envelope_test;
mod error_details_stamp_test;
mod failed_message_filter_test;
mod failed_message_processing_middleware_test;
mod failed_message_repository_test;
mod failed_message_stamp_test;
mod failed_messages_remove_command_test;
mod failed_messages_retry_command_test;
mod failed_messages_show_command_test;
mod failure_integration_test;
mod flatten_exception_normalizer_test;
mod flow_context_middleware_test;
mod handle_message_middleware_test;
mod handle_trait_test;
mod handler_failed_exception_test;
mod handler_test;
mod handler_transport_integration_test;
mod harness;
mod identity_stamp_header_mapper_test;
mod in_memory_transport_factory_test;
mod in_memory_transport_test;
mod inbox_middleware_test;
mod interop_serializer_integration_test;
mod interop_serializer_test;
mod logging_middleware_test;
mod message_bus_test;
mod message_id_stamp_test;
mod message_stamp_normalizer_test;
mod messenger_data_collector_test;
mod messenger_pass_test;
mod multiplier_cooldown_strategy_test;
mod normalizer_services_test;
mod objects_by_name;
mod outbox_integration_test;
mod outbox_sender_test;
mod parallel_app;
mod parallel_execution_failure_sanitizer_test;
mod php_serializer_test;
mod redispatch_message_handler_test;
mod redispatch_message_test;
mod release_deduplication_lock_on_failure_listener_test;
mod reset_services_listener_test;
mod retry_decider_test;
mod retry_test;
mod routable_message_bus_test;
mod router_context_middleware_test;
mod run_command_failed_exception_test;
mod run_command_message_handler_test;
mod send_failed_message_for_retry_listener_test;
mod send_failed_message_to_failure_transport_listener_test;
mod send_message_middleware_test;
mod senders_locator_test;
mod serializer_stamp_test;
mod serializer_test;
mod setup_transports_command_test;
mod show_messages_command_test;
mod signing_serializer_test;
mod simple_middleware_test;
mod single_message_receiver_test;
mod stamp_test;
mod stats_command_test;
mod stop_worker_listeners_test;
mod stop_worker_on_restart_signal_listener_test;
mod stop_workers_command_test;
mod support;
mod symfony_caster_test;
mod sync_message_execution_strategy_test;
mod sync_transport_factory_test;
mod sync_transport_test;
mod traceable_message_bus_test;
mod traceable_middleware_test;
mod transport_factory_test;
mod trust_stamp_test;
mod validation_middleware_test;
mod worker_metadata_test;
mod worker_restarter_test;
mod worker_test;
