//! The constructors of the ESI, SSI and hinclude services and of
//! `AddRequestFormatsListener`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::fragment::FragmentRendererObject;
use php2rs_rustfony_http_kernel::services::{
    ESI_FRAGMENT_RENDERER, HINCLUDE_FRAGMENT_RENDERER, SSI_FRAGMENT_RENDERER, register_classes,
};
use php2rs_rustfony_http_kernel::{add_request_formats_listener, surrogate_listener};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::callable_of;

fn construct(class: &str, arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
    constructor.call(arguments)
}

#[test]
fn the_fragment_renderers_have_the_names_of_their_strategies() {
    let hinclude = construct(HINCLUDE_FRAGMENT_RENDERER, &PhpArray::new()).unwrap();
    assert_eq!(
        FragmentRendererObject::of(&hinclude).unwrap().get_name(),
        "hinclude"
    );
    for (class, name) in [
        (ESI_FRAGMENT_RENDERER, "esi"),
        (SSI_FRAGMENT_RENDERER, "ssi"),
    ] {
        let renderer = construct(class, &php_array![Value::Null, hinclude.clone()]).unwrap();
        assert_eq!(
            FragmentRendererObject::of(&renderer).unwrap().get_name(),
            name
        );
    }
}

#[test]
fn a_surrogate_renderer_needs_its_inline_strategy() {
    let error = construct(ESI_FRAGMENT_RENDERER, &php_array![Value::Null, "inline"]).unwrap_err();
    assert_eq!(error.class(), "TypeError");
}

#[test]
fn the_listeners_are_subscribers() {
    let formats = php_array!["jsonp" => php_array!["application/javascript"]];
    let listener = construct(
        add_request_formats_listener::CLASS,
        &php_array![Value::Array(formats)],
    )
    .unwrap();
    assert!(callable_of(&listener).is_some());
    let listener = construct(surrogate_listener::CLASS, &PhpArray::new()).unwrap();
    assert!(callable_of(&listener).is_some());
}

#[test]
fn a_surrogate_of_another_type_is_refused() {
    let error = construct(surrogate_listener::CLASS, &php_array!["esi"]).unwrap_err();
    assert_eq!(error.class(), "TypeError");
}
