//! Port of Symfony\Component\Routing\Tests\Attribute\RouteTest.php.
//!
//! `newInstance()` of the `#[Route]` attributes of `FooController`'s
//! methods, as PHP's reflection recorded them (`attribute_fixtures.rs`).
//!
//! Upstream: symfony/routing Tests/Attribute/RouteTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_routing::attribute::{Route, RouteAlias, RoutePath};

use crate::attribute_fixtures::{FIXTURES, classes};
use crate::common::{list, strings};

fn attribute(method: &str) -> Route {
    let class = classes()
        .class(&format!("{FIXTURES}FooController"))
        .unwrap();
    let method = class.declared_method(method).unwrap();
    let attribute = method
        .attributes
        .iter()
        .find(|a| a.class == Route::CLASS)
        .unwrap();
    Route::from_arguments(&attribute.arguments).unwrap()
}

fn values(items: &[Value]) -> PhpArray {
    PhpArray::list(items.iter().cloned())
}

#[test]
fn testLoadFromAttribute() {
    assert_eq!(
        RoutePath::Path(PhpString::from("/Blog")),
        attribute("simplePath").path
    );
    assert_eq!(
        RoutePath::Localized(strings(&[("nl", "/hier"), ("en", "/here")])),
        attribute("localized").path
    );
    assert_eq!(
        strings(&[("locale", "en")]),
        attribute("requirements").requirements
    );
    assert_eq!(
        strings(&[("compiler_class", "RouteCompiler")]),
        attribute("options").options
    );
    assert_eq!(Some(PhpString::from("blog_index")), attribute("name").name);
    assert_eq!(
        strings(&[("_controller", "MyBlogBundle:Blog:index")]),
        attribute("defaults").defaults
    );
    assert_eq!(list(&["https"]), values(&attribute("schemes").schemes));
    assert_eq!(
        list(&["GET", "POST"]),
        values(&attribute("methods").methods)
    );
    assert_eq!(
        Some(PhpString::from("{locale}.example.com")),
        attribute("host").host
    );
    assert_eq!(
        Some(PhpString::from("context.getMethod() == 'GET'")),
        attribute("condition").condition
    );
    assert_eq!(
        vec![
            RouteAlias::Name(PhpString::from("alias")),
            RouteAlias::Name(PhpString::from("completely_different_name")),
        ],
        attribute("alias").aliases
    );
    assert_eq!(
        strings(&[("_firewall", "api")]),
        attribute("firewall").defaults
    );
}
