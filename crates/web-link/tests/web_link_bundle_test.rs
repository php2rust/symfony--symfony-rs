//! Port of WebLinkBundleTest.php.
//!
//! Upstream: symfony/web-link Tests/WebLinkBundleTest.php

use std::sync::Arc;

use php2rs_rustfony_web_link::bundle::{WebLinkBundle, services};
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};

#[test]
fn testLinkHeaderListenerIsRegistered() {
    let kernel = TestKernel::new(
        "Symfony\\Component\\WebLink\\Tests\\TestWebLinkKernel",
        &registry(services::register_classes),
        || [Arc::new(WebLinkBundle::bundle()) as _],
    )
    .with_configuration(|container| {
        public_aliases(
            container,
            &[
                (
                    "test.web_link.add_link_header_listener",
                    "web_link.add_link_header_listener",
                ),
                (
                    "test.web_link.http_header_serializer",
                    "web_link.http_header_serializer",
                ),
            ],
        )
    })
    .boot();

    assert_instance_of(
        "Symfony\\Component\\WebLink\\EventListener\\AddLinkHeaderListener",
        &get(&kernel, "test.web_link.add_link_header_listener"),
    );
    assert_instance_of(
        "Symfony\\Component\\WebLink\\HttpHeaderSerializer",
        &get(&kernel, "test.web_link.http_header_serializer"),
    );
}
