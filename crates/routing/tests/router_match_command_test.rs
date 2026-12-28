//! Port of Symfony\Component\Routing\Tests\Command\RouterMatchCommandTest.php.
//! The router stub is an object whose `getRouteCollection()` and
//! `getContext()` return the collection and the context objects.
//! `RouterDebugCommandStub` is a command with a closure.
//!
//! Upstream: symfony/routing Tests/Command/RouterMatchCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_routing::request_context::RequestContext;
use php2rs_rustfony_routing::request_context_object::RequestContextObject;
use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use php2rs_rustfony_routing::router_match_command::RouterMatchCommand;
use symfony_console::application::Application;
use symfony_console::command::command::{Code, Command};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::service_object::ServiceObject;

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

/// `RouterDebugCommandStub`.
fn router_debug_command_stub() -> Command {
    let mut command = Command::new(Some("debug:router"), None).unwrap();
    command
        .add_argument(
            "name",
            Some(OPTIONAL),
            "",
            Value::Null,
            SuggestedValues::default(),
        )
        .unwrap()
        .set_code(Code::closure(|input, output| {
            let name = input.get_argument("name")?;
            let name = name.to_php_string().unwrap_or_default();
            output.writeln(&format!(
                "debug:router called with \"{}\"",
                name.to_string_lossy()
            ))?;
            Ok(0)
        }));
    command
}

/// `createCommandTester()`.
fn create_command_tester() -> CommandTester {
    let mut application = Application::default();
    application
        .add_command(RouterMatchCommand::command(get_router(), PhpArray::new().into()).unwrap())
        .unwrap();
    application
        .add_command(router_debug_command_stub())
        .unwrap();

    CommandTester::new(application.find("router:match").unwrap())
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

#[test]
fn testWithMatchPath() {
    let mut tester = create_command_tester();
    let ret = tester
        .execute(php_array!["path_info" => "/foo", 0 => "foo"], undecorated())
        .unwrap();

    assert_eq!(0, ret, "Returns 0 in case of success");
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Route \"foo\" matches"), "{display}");
    assert!(
        display.contains("debug:router called with \"foo\""),
        "{display}"
    );
}

#[test]
fn testWithNotMatchPath() {
    let mut tester = create_command_tester();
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
}
