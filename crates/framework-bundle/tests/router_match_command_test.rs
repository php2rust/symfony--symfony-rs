//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\RouterMatchCommandTest.php.
//! The router stub is an object whose `getRouteCollection()` and
//! `getContext()` return the collection and the context objects.
//!
//! Upstream: symfony/framework-bundle Tests/Command/RouterMatchCommandTest.php

use php_value::{Value, php_array};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_framework_bundle::command::router_debug_command::RouterDebugCommand;
use symfony_framework_bundle::command::router_match_command::RouterMatchCommand;
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;
use symfony_routing::route::Route;
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};

use crate::command_mocks::MockKernel;

/// `getRouter()`.
fn get_router() -> Value {
    let mut route_collection = RouteCollection::new();
    route_collection.add("foo", Route::new("foo").unwrap(), 0);
    let route_collection = RouteCollectionObject::new(route_collection).to_value();
    let request_context = RequestContextObject::value(RequestContext::default());
    ServiceObject::new("MockObject_RouterInterface")
        .implements("Symfony\\Component\\Routing\\RouterInterface")
        .method("getRouteCollection", move |_, _| {
            Ok(route_collection.clone())
        })
        .method("getContext", move |_, _| Ok(request_context.clone()))
        .into_value()
}

/// `createCommandTester()`: the tester and the kernel mock.
fn create_command_tester() -> (CommandTester, std::sync::Arc<MockKernel>) {
    let kernel = MockKernel::new();
    let mut application = kernel.application();
    application
        .add_command(RouterMatchCommand::command(get_router()).unwrap())
        .unwrap();
    application
        .add_command(RouterDebugCommand::command(get_router(), None).unwrap())
        .unwrap();

    (
        CommandTester::new(application.find("router:match").unwrap()),
        kernel,
    )
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

#[test]
fn testWithMatchPath() {
    let (mut tester, kernel) = create_command_tester();
    let ret = tester
        .execute(php_array!["path_info" => "/foo", 0 => "foo"], undecorated())
        .unwrap();

    assert_eq!(0, ret, "Returns 0 in case of success");
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Route Name   | foo"), "{display}");
    assert_eq!(1, kernel.get_bundles_calls());
}

#[test]
fn testWithNotMatchPath() {
    let (mut tester, kernel) = create_command_tester();
    let ret = tester
        .execute(
            php_array!["path_info" => "/test", 0 => "foo"],
            undecorated(),
        )
        .unwrap();

    assert_eq!(1, ret, "Returns 1 in case of failure");
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("None of the routes match the path \"/test\""),
        "{display}"
    );
    assert_eq!(1, kernel.get_bundles_calls());
}
