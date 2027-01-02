//! `PhpDumperTest`'s containers, compiled to Rust at build time by
//! `symfony-di-emitter` (`build.rs`): the Rust counterpart of the
//! container classes `PhpDumper` writes and the tests `eval()`.
//!
//! Upstream: none

pub mod classes;
#[path = "../../../crates/dependency-injection/tests/support/containers.rs"]
mod containers;
pub mod scenarios;

/// One module per scenario of [`scenarios::SCENARIOS`], with the
/// emitter's `container(registry)`.
macro_rules! compiled {
    ($($name:ident),* $(,)?) => {
        $(
            #[allow(
                clippy::all,
                clippy::pedantic,
                unreachable_code,
                unused_variables,
                reason = "generated code: its lints are the emitter's"
            )]
            pub mod $name {
                include!(concat!(env!("OUT_DIR"), "/", stringify!($name), ".rs"));
            }
        )*
    };
}

compiled!(
    container9,
    non_shared_lazy,
    non_shared_lazy_as_files,
    lazy_autowire_attribute_already_lazy,
    dedup_lazy_proxy_interfaces,
    lazy_autowire_attribute_with_missing_nullable_service,
    lazy_autowire_attribute_with_nullable_intersection,
    lazy_autowire_attribute,
    callable_adapter_consumer,
    lazy_closure_in_circular_reference,
    lazy_closure_in_constructor_circular_reference,
    lazy_closure_static_method,
    lazy_closure_static_in_nullable_or_union,
    lazy_closure_never_return_type,
    lazy_closure,
    closure_proxy,
    frozen_no_aliases,
    parameter_with_mixed_case,
    dot_prefixed,
    base64_parameters,
    csv_parameters,
    default_parameters,
    json_parameters,
    query_string_parameters,
    url_parameters,
    rot13_parameters,
    circular_dynamic_env,
    scalar_service,
    private_with_ignore_on_invalid_reference,
    synthetic_null_on_invalid,
    public_alias,
    literal_class_with_root_namespace,
    object_class_name,
    directly_accessing_deprecated_public_service,
    referencing_deprecated_public_service,
    deprecated_alias_with_unsupported_characters,
    properties_before_method_calls,
    deep_graph,
    evict_circular,
    evict_private,
    evict_configurator,
    evict_method_call,
    evict_property_type_error,
    evict_wither,
    percent_spans_with_whitespace,
    circular_wither_backslashes,
    closure_of_static_method_string,
    current_factory_inlining,
    tagged_iterator_factory,
    env_expression_function,
    expression_in_factory,
    expression_self_reference,
    lazy_constructor_self_reference,
    inlined_service_referencing_its_consumer,
    env_closure_percent_sign,
    autowire_callable_with_service_locator,
    autowire_closure,
    inline_adapter_consumer,
    lazy_wither,
    lazy_wither_non_shared,
    wither_attribute,
    enumeration,
    almost_circular_public,
    almost_circular_private,
    cloning_lazy_ghost_with_dependency,
    cloning_proxy_with_dependency,
    wither_static_return_type,
    uninitialized_synthetic_reference,
    uninitialized_reference,
    service_locator_argument,
    reentrant_service,
    env_parameters,
    circular_integer_like_ids,
    env_export,
    lazy_argument_provide_generator,
    tagged_class_map,
    lazy_proxy_argument,
    lazy_proxy_argument_with_interface,
    lazy_proxy_argument_in_service_locator,
    autowire_callables,
);
