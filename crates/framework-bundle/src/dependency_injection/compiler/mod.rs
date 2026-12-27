//! symfony/framework-bundle's `DependencyInjection\Compiler` namespace:
//! the compiler passes the bundle adds.
//!
//! Upstream: none

pub mod add_debug_log_processor_pass;
pub mod container_builder_debug_dump_pass;
pub mod default_cache_pools_pass;
pub mod default_message_bus_pass;
pub mod error_logger_compiler_pass;
pub mod find_command_bundles_pass;
pub mod json_path_pass;
pub mod profiler_pass;
pub mod remove_secrets_loader_without_vault_pass;
pub mod remove_unused_session_marshalling_handler_pass;
pub mod report_missing_dependencies_pass;
pub mod test_service_container_real_ref_pass;
pub mod test_service_container_weak_ref_pass;
pub mod test_state_pass;
pub mod unused_tags_pass;

pub use add_debug_log_processor_pass::AddDebugLogProcessorPass;
pub use container_builder_debug_dump_pass::ContainerBuilderDebugDumpPass;
pub use default_cache_pools_pass::DefaultCachePoolsPass;
pub use default_message_bus_pass::DefaultMessageBusPass;
pub use error_logger_compiler_pass::ErrorLoggerCompilerPass;
pub use find_command_bundles_pass::FindCommandBundlesPass;
pub use json_path_pass::JsonPathPass;
pub use profiler_pass::{ProfilerPass, TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE};
pub use remove_secrets_loader_without_vault_pass::RemoveSecretsLoaderWithoutVaultPass;
pub use remove_unused_session_marshalling_handler_pass::RemoveUnusedSessionMarshallingHandlerPass;
pub use report_missing_dependencies_pass::ReportMissingDependenciesPass;
pub use symfony_asset::bundle::AssetsContextPass;
pub use symfony_translation::dependency_injection::{
    TranslationLintCommandPass, TranslationUpdateCommandPass,
};
pub use test_service_container_real_ref_pass::TestServiceContainerRealRefPass;
pub use test_service_container_weak_ref_pass::TestServiceContainerWeakRefPass;
pub use test_state_pass::TestStatePass;
pub use unused_tags_pass::UnusedTagsPass;
