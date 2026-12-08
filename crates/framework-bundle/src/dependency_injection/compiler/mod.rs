//! symfony/framework-bundle's `DependencyInjection\Compiler` namespace:
//! the compiler passes the bundle adds.
//!
//! Upstream: none

pub mod add_debug_log_processor_pass;
pub mod assets_context_pass;
pub mod container_builder_debug_dump_pass;
pub mod deprecate_json_streamer_value_transformer_tag_pass;
pub mod error_logger_compiler_pass;
pub mod json_path_pass;
pub mod php_config_reference_dump_pass;
pub mod profiler_pass;
pub mod remove_unused_session_marshalling_handler_pass;
pub mod test_service_container_real_ref_pass;
pub mod test_service_container_weak_ref_pass;
pub mod translation_lint_command_pass;
pub mod translation_update_command_pass;
pub mod unused_tags_pass;

pub use add_debug_log_processor_pass::AddDebugLogProcessorPass;
pub use assets_context_pass::AssetsContextPass;
pub use container_builder_debug_dump_pass::ContainerBuilderDebugDumpPass;
pub use deprecate_json_streamer_value_transformer_tag_pass::DeprecateJsonStreamerValueTransformerTagPass;
pub use error_logger_compiler_pass::ErrorLoggerCompilerPass;
pub use json_path_pass::JsonPathPass;
pub use php_config_reference_dump_pass::PhpConfigReferenceDumpPass;
pub use profiler_pass::{ProfilerPass, TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE};
pub use remove_unused_session_marshalling_handler_pass::RemoveUnusedSessionMarshallingHandlerPass;
pub use test_service_container_real_ref_pass::TestServiceContainerRealRefPass;
pub use test_service_container_weak_ref_pass::TestServiceContainerWeakRefPass;
pub use translation_lint_command_pass::TranslationLintCommandPass;
pub use translation_update_command_pass::TranslationUpdateCommandPass;
pub use unused_tags_pass::UnusedTagsPass;
