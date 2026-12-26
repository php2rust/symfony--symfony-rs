//! The test fixtures (`Tests/Fixtures`).
//!
//! Upstream: none

pub mod array_choice_loader;
pub mod array_collection;
pub mod as_form_type;
pub mod author;
pub mod choice_sub_type;
pub mod choice_type_extensions;
pub mod classes;
pub mod collection_types;
pub mod custom_array_object;
pub mod debug;
pub mod dummy_form_renderer_engine;
pub mod enums;
pub mod extension_types;
pub mod fake_metadata_factory;
pub mod fixed_data_transformer;
pub mod fixed_filter_listener;
pub mod flow;
pub mod map;
pub mod organization;
pub mod types;
pub mod user;

/// An options resolver error, as a form error.
fn resolver_error(
    error: &symfony_options_resolver::exception::Error,
) -> symfony_form::exception::Error {
    symfony_form::exception::Error::php(php_value::Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}
