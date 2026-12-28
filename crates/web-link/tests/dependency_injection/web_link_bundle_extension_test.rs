//! Port of WebLinkBundleExtensionTest.php and its two fixtures.
//!
//! Upstream: symfony/web-link Tests/DependencyInjection/WebLinkBundleExtensionTest.php Tests/DependencyInjection/Fixtures/web_link.php Tests/DependencyInjection/Fixtures/web_link_disabled.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_web_link::bundle::{WebLinkBundle, services};
use symfony_bundle_test::{Passes, container, container_from, registry};
use symfony_dependency_injection::loader::lock;
use symfony_dependency_injection::{ContainerBuilder, Reference};

fn create_container(config: Option<PhpArray>) -> ContainerBuilder {
    let builder = container(
        &registry(services::register_classes),
        &php_array!["kernel.debug" => false],
    )
    .unwrap();
    container_from(
        &[&WebLinkBundle::bundle()],
        builder,
        Passes::None,
        move |file| {
            lock(&file.container)
                .load_from_extension("web_link", config.clone())
                .map(|_| ())
        },
    )
    .unwrap()
}

#[test]
fn testWebLink() {
    let container = create_container(None);

    for id in [
        "web_link.add_link_header_listener",
        "web_link.http_header_serializer",
        "web_link.http_header_parser",
        "web_link.link_template_header_serializer",
        "web_link.link_template_header_parser",
        "web_link.json_linkset_serializer",
        "web_link.json_linkset_parser",
    ] {
        assert!(container.has_definition(id), "{id}");
    }

    let listener = container
        .get_definition("web_link.add_link_header_listener")
        .unwrap();
    let reference = |i: i64| {
        let argument: Value = listener.argument(i).unwrap();
        Reference::from_value(&argument).unwrap().id().to_owned()
    };
    assert_eq!("web_link.http_header_serializer", reference(0));
    assert_eq!("web_link.link_template_header_serializer", reference(1));
    assert!(
        listener
            .tags()
            .contains_key(&Key::from("kernel.event_subscriber"))
    );
}

#[test]
fn testWebLinkDisabled() {
    let container = create_container(Some(php_array!["enabled" => false]));

    assert!(!container.has_definition("web_link.add_link_header_listener"));
    assert!(!container.has_definition("web_link.http_header_serializer"));
}
