//! Port of Symfony\Bundle\TwigBundle\Tests\Functional\TemplateRouteTest.php,
//! on the kernel of `functional.rs`, with what PHP gave
//! (`data/functional.json`).
//!
//! Upstream: symfony/twig-bundle Tests/Functional/TemplateRouteTest.php

use php_value::{Value, php_array};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_routing::loader::PhpFile;
use symfony_routing::loader::configurator::traits::{AddTrait as _, RouteTrait as _};

use crate::functional::{DATA, Test, call, service, with_kernel};

/// `Resources/config/template_fluent_routing.php`.
pub fn fluent_routing() -> PhpFile {
    PhpFile::callable(|routes| {
        routes
            .add("faq", "/faq.html")?
            .template("pages/faq.html.twig")?
            .defaults(&php_array![
                "maxAge" => 300,
                "context" => php_array!["lastUpdate" => "2026-10-20"],
            ])?;
        Ok(())
    })
}

/// `assertFaqTemplateIsRendered(new TemplateRouteKernel($file))`.
fn assert_faq_template_is_rendered(file: &'static str) {
    let expected = &DATA["tests"]["TemplateRouteTest"][file];
    with_kernel(Test::TemplateRoute(file), file, |kernel| {
        let request = RequestHandle::new(Request::create("/faq.html").expect("the request"));
        let response = kernel
            .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
            .expect("handle");
        response.with(|response| {
            assert_eq!(200, response.get_status_code());
            assert_eq!(
                b"FAQ updated on 2026-10-20\n".as_slice(),
                response.get_content().expect("getContent").as_bytes()
            );
            assert_eq!(Some(300), response.get_max_age().expect("getMaxAge"));
        });
        assert_eq!(expected["status"], 200);
        assert_eq!(expected["content"], "FAQ updated on 2026-10-20\n");
        assert_eq!(expected["max_age"], 300);

        let router = service(kernel, "router");
        let collection = call(&router, "getRouteCollection", &[]).expect("getRouteCollection");
        let route = call(&collection, "get", &[Value::from("faq")]).expect("get");
        let default = |name: &str| {
            call(&route, "getDefault", &[Value::from(name)])
                .expect("getDefault")
                .to_php_string()
                .expect("a string")
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(
            expected["defaults"]["_controller"],
            default("_controller").as_str()
        );
        assert_eq!(
            expected["defaults"]["template"],
            default("template").as_str()
        );
        assert_eq!("pages/faq.html.twig", default("template"));
        assert_eq!(
            Value::Bool(false),
            call(&route, "hasDefault", &[Value::from("_template")]).expect("hasDefault")
        );
    });
}

#[test]
fn testTemplateDefaultRendersTheTemplate() {
    assert_faq_template_is_rendered("template_default_routing.yml");
}

#[test]
fn testTemplateKeyRendersTheTemplate() {
    assert_faq_template_is_rendered("template_routing.yml");
}

#[test]
fn testFluentTemplateRendersTheTemplate() {
    assert_faq_template_is_rendered("template_fluent_routing.php");
}
