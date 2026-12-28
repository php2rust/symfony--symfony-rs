//! Port of Symfony\Component\Routing\Tests\Matcher\Dumper\CompiledUrlMatcherDumperTest.php.
//! `testDump` and `testGenerateDumperMatcherWithObject` test `dump()`,
//! the PHP file, which is not ported; the collections of `testDump` are
//! compared as data in `compiled_url_matcher_recorded.rs`.
//! `generateDumpedMatcher()` builds the matcher from the compiled routes
//! instead of the file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Tests/Matcher/Dumper/CompiledUrlMatcherDumperTest.php

use std::cell::RefCell;

use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use php2rs_rustfony_routing::compiled_url_matcher::CompiledUrlMatcher;
use php2rs_rustfony_routing::compiled_url_matcher_dumper::CompiledUrlMatcherDumper;
use php2rs_rustfony_routing::exception::Error;
use php2rs_rustfony_routing::redirectable_url_matcher::RedirectableUrlMatcherInterface;
use php2rs_rustfony_routing::request_context::RequestContext;
use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::route_collection::RouteCollection;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `TestCompiledUrlMatcher` with `redirect()` mocked: the calls it gets.
#[derive(Debug, Default)]
struct Calls(RefCell<Vec<Call>>);

/// `redirect($path, $route, $scheme)`'s arguments.
type Call = (Vec<u8>, Vec<u8>, Option<Vec<u8>>);

impl RedirectableUrlMatcherInterface for Calls {
    fn redirect(
        &self,
        path: &[u8],
        route: &PhpString,
        scheme: Option<&[u8]>,
    ) -> Result<PhpArray, Error> {
        self.0.borrow_mut().push((
            path.to_vec(),
            route.as_bytes().to_vec(),
            scheme.map(<[u8]>::to_vec),
        ));
        Ok(PhpArray::new())
    }
}

/// `generateDumpedMatcher($collection)`.
fn generate_dumped_matcher(
    collection: RouteCollection,
) -> Result<CompiledUrlMatcher<Calls>, Error> {
    let dumper = CompiledUrlMatcherDumper::new(collection);
    let compiled_routes = dumper.get_compiled_routes()?;
    Ok(CompiledUrlMatcher::redirectable(
        compiled_routes,
        RequestContext::default(),
        Calls::default(),
    ))
}

#[test]
fn testRedirectPreservesUrlEncoding() -> TestResult {
    let mut collection = RouteCollection::new();
    collection.add("foo", Route::new("/foo:bar/")?, 0);

    let matcher = generate_dumped_matcher(collection)?;

    matcher.match_path(b"/foo%3Abar")?;

    let calls = matcher.redirector().ok_or("redirector")?.0.borrow();
    assert_eq!(1, calls.len(), "redirect() expected once");
    assert_eq!(b"/foo%3Abar/".as_slice(), calls[0].0.as_slice());
    assert_eq!(b"foo".as_slice(), calls[0].1.as_slice());
    Ok(())
}
