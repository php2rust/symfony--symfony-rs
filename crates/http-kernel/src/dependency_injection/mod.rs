//! The `DependencyInjection` namespace of `HttpKernel`: its extensions and
//! compiler passes.
//!
//! Upstream: none

pub mod configurable_extension;
pub mod controller_argument_value_resolver_pass;
pub mod controller_attributes_listener_pass;
pub mod extension;
pub mod fragment_renderer_pass;
pub mod logger_pass;
pub mod merge_extension_configuration_pass;
pub mod register_compiled_expression_languages_pass;
pub mod register_controller_argument_locators_pass;
pub mod register_locale_aware_services_pass;
pub mod remove_empty_controller_argument_locators_pass;
pub mod resettable_service_pass;
pub mod services_resetter;

pub use configurable_extension::{ConfigurableExtension, ConfigurableExtensionSubclass};
pub use controller_argument_value_resolver_pass::ControllerArgumentValueResolverPass;
pub use controller_attributes_listener_pass::ControllerAttributesListenerPass;
pub use extension::Extension;
pub use fragment_renderer_pass::FragmentRendererPass;
pub use logger_pass::LoggerPass;
pub use merge_extension_configuration_pass::MergeExtensionConfigurationPass;
pub use register_compiled_expression_languages_pass::RegisterCompiledExpressionLanguagesPass;
pub use register_controller_argument_locators_pass::RegisterControllerArgumentLocatorsPass;
pub use register_locale_aware_services_pass::RegisterLocaleAwareServicesPass;
pub use remove_empty_controller_argument_locators_pass::RemoveEmptyControllerArgumentLocatorsPass;
