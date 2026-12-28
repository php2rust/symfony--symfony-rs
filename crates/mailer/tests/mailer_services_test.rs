//! Booted kernels whose container creates the services of `MailerBundle`:
//! the transport factories and the request parsers of the bridges.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_mailer::bundle::MailerBundle;
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};

use crate::mailer_bundle_test::classes;

const TRANSPORT_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Mailer\\Transport\\TransportFactoryInterface";
const REQUEST_PARSER_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Client\\RequestParserInterface";

const FACTORIES: [&str; 11] = [
    "ahasend", "mailgun", "mailomat", "native", "null", "resend", "scaleway", "sendgrid",
    "sendmail", "smtp", "sweego",
];
const PARSERS: [&str; 7] = [
    "ahasend", "mailgun", "mailomat", "resend", "scaleway", "sendgrid", "sweego",
];

#[test]
fn test_the_container_creates_the_services_of_the_bridges() {
    let kernel = TestKernel::new("App\\Kernel", &registry(classes), || {
        [Arc::new(MailerBundle::bundle()) as _]
    })
    .with_configuration(|container| {
        container.extension("mailer", php_array!["dsn" => "null://null"], false)?;
        for name in FACTORIES {
            let id = format!("mailer.transport_factory.{name}");
            public_aliases(container, &[(&format!("test.{id}"), &id)])?;
        }
        for name in PARSERS {
            let id = format!("mailer.webhook.request_parser.{name}");
            public_aliases(container, &[(&format!("test.{id}"), &id)])?;
        }
        Ok(())
    })
    .boot();

    for name in FACTORIES {
        let factory = get(&kernel, &format!("test.mailer.transport_factory.{name}"));
        assert_instance_of(TRANSPORT_FACTORY_INTERFACE, &factory);
    }
    for name in PARSERS {
        let parser = get(
            &kernel,
            &format!("test.mailer.webhook.request_parser.{name}"),
        );
        assert_instance_of(REQUEST_PARSER_INTERFACE, &parser);
    }
}
