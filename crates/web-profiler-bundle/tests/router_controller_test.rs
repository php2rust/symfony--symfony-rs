//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Controller\RouterControllerTest.php:
//! on `WebProfilerBundleKernel`, with the router's collection given a
//! route before the first request. The response is also compared with
//! PHP's (`data/functional.json`).
//!
//! Upstream: symfony/web-profiler-bundle Tests/Controller/RouterControllerTest.php

use php2rs_compatibility_tools::value::Value;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods as _;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollectionObject;

use super::profiler_controller_kernel_test::{client, request, response};
use super::web_profiler_bundle_kernel::DATA;

#[test]
fn testFalseNegativeTrace() {
    let test = "testFalseNegativeTrace";
    let path = "/foo/bar:123/baz";

    let mut client = client();
    client.disable_reboot();
    client.get_kernel().boot().expect("boot");

    let router = client
        .get_container()
        .expect("getContainer")
        .get("router")
        .expect("router");
    let Value::Object(router) = router else {
        panic!("the router is not an object");
    };
    let collection = router
        .call_method("getRouteCollection", &[])
        .expect("getRouteCollection()")
        .expect("the route collection");
    RouteCollectionObject::of(&collection)
        .expect("a RouteCollection")
        .lock()
        .add("route1", Route::new(path).expect("a route"), 0);

    request(&mut client, path);

    let crawler = request(&mut client, "/_profiler/latest?panel=router&type=request");
    response(&client, test);

    let matched_route_cell = crawler
        .filter("#router-logs .status-success td")
        .expect("filter")
        .reduce(|td, _| td.text(None, true).is_ok_and(|text| text == path));

    assert_eq!(
        DATA["tests"][test]["cells"].as_u64(),
        u64::try_from(matched_route_cell.count()).ok()
    );
    assert_eq!(1, matched_route_cell.count());
}
