//! Port of MapperAwareAssetPackageTest.php.
//!
//! The `PackageInterface` mocks are [`MockPackage`], which records its
//! calls; the asset mapper stubs are [`FnAssetMapper`]s; the requests are
//! real ones built from upstream's server parameters.
//!
//! Upstream: symfony/asset-mapper Tests/MapperAwareAssetPackageTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value};
use php2rs_rustfony_asset_mapper::MapperAwareAssetPackage;
use symfony_asset::context::RequestStackContext;
use symfony_asset::version_strategy::{EmptyVersionStrategy, StaticVersionStrategy};
use symfony_asset::{PackageInterface, PathPackage, UrlPackage};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;

use crate::common::{FnAssetMapper, TestResult};

/// A `createMock(PackageInterface::class)`: `getVersion()` answers
/// `version`, `getUrl()` answers `'/'.$path`; both record their paths.
#[derive(Default)]
struct MockPackage {
    version: Vec<u8>,
    version_calls: Mutex<Vec<Vec<u8>>>,
    url_calls: Mutex<Vec<Vec<u8>>>,
}

impl MockPackage {
    fn version_calls(&self) -> Vec<Vec<u8>> {
        self.version_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn url_calls(&self) -> Vec<Vec<u8>> {
        self.url_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PackageInterface for MockPackage {
    fn get_version(&self, path: &[u8]) -> symfony_asset::Result<Vec<u8>> {
        self.version_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(path.to_vec());
        Ok(self.version.clone())
    }

    fn get_url(&self, path: &[u8]) -> symfony_asset::Result<Vec<u8>> {
        self.url_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(path.to_vec());
        Ok([b"/".as_slice(), path].concat())
    }
}

/// `createAssetMapper()`: only `images/foo.png` has a public path.
fn create_asset_mapper() -> Arc<FnAssetMapper> {
    Arc::new(FnAssetMapper::default().on_public_path(|path| {
        (path == b"images/foo.png").then(|| b"/assets/images/foo.123456.png".to_vec())
    }))
}

/// `createRequestStack($requestUri, $scriptName)`.
fn create_request_stack(
    request_uri: &str,
    script_name: &str,
) -> Result<RequestStack, symfony_http_foundation::exception::Error> {
    let mut server = PhpArray::new();
    for (key, value) in [
        ("SCRIPT_FILENAME", "/var/www/public/index.php"),
        ("SCRIPT_NAME", script_name),
        ("REQUEST_URI", request_uri),
    ] {
        server.insert(
            Key::from_bytes(key.as_bytes()),
            Value::from(PhpString::from(value.as_bytes().to_vec())),
        );
    }
    let request = Request::new(Parameters {
        server,
        ..Parameters::default()
    })?;
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(request));
    Ok(request_stack)
}

/// `createInnerPackage($requestStack)`.
fn create_inner_package(request_stack: &RequestStack) -> Arc<dyn PackageInterface> {
    path_package(b"", Arc::new(EmptyVersionStrategy), Some(request_stack))
}

fn path_package(
    base_path: &[u8],
    version_strategy: Arc<dyn symfony_asset::version_strategy::VersionStrategyInterface>,
    request_stack: Option<&RequestStack>,
) -> Arc<dyn PackageInterface> {
    Arc::new(PathPackage::new(
        base_path,
        version_strategy,
        request_stack.map(|stack| {
            Arc::new(RequestStackContext::new(stack.clone(), "", false))
                as Arc<dyn symfony_asset::context::ContextInterface>
        }),
    ))
}

fn static_v1() -> Arc<StaticVersionStrategy> {
    Arc::new(StaticVersionStrategy::new("v1", None))
}

#[test]
fn testGetVersion() -> TestResult {
    let inner = Arc::new(MockPackage {
        version: b"2.0".to_vec(),
        ..MockPackage::default()
    });

    let asset_mapper_package = MapperAwareAssetPackage::new(
        Arc::clone(&inner) as Arc<dyn PackageInterface>,
        Arc::new(FnAssetMapper::default()),
        None,
        None,
        None,
        None,
    );

    assert_eq!(asset_mapper_package.get_version(b"foo")?, b"2.0");
    assert_eq!(inner.version_calls(), [b"foo".to_vec()]);
    Ok(())
}

#[test]
fn testGetUrl() -> TestResult {
    // getUrlTests()
    for (name, path, expected_path_sent_to_inner) in [
        (
            "path_is_found_in_asset_mapper",
            "images/foo.png",
            "assets/images/foo.123456.png",
        ),
        ("path_not_found_in_asset_mapper", "styles.css", "styles.css"),
    ] {
        let inner = Arc::new(MockPackage::default());
        let asset_mapper = Arc::new(FnAssetMapper::default().on_public_path(|path| match path {
            b"images/foo.png" => Some(b"/assets/images/foo.123456.png".to_vec()),
            b"more-styles.css" => Some(b"/assets/more-styles.abcd123.css".to_vec()),
            _ => None,
        }));

        let asset_mapper_package = MapperAwareAssetPackage::new(
            Arc::clone(&inner) as Arc<dyn PackageInterface>,
            asset_mapper,
            None,
            None,
            None,
            None,
        );
        assert_eq!(
            asset_mapper_package.get_url(path.as_bytes())?,
            format!("/{expected_path_sent_to_inner}").as_bytes(),
            "{name}"
        );
        assert_eq!(
            inner.url_calls(),
            [expected_path_sent_to_inner.as_bytes().to_vec()],
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn testGetUrlWithDevServer() -> TestResult {
    // getDevServerUrlTests()
    for (name, request_uri, script_name, path, expected_url) in [
        (
            "front controller at the document root",
            "/index.php/blog",
            "/index.php",
            "images/foo.png",
            "/index.php/assets/images/foo.123456.png",
        ),
        (
            "front controller below a base path",
            "/public/index.php/blog",
            "/public/index.php",
            "images/foo.png",
            "/public/index.php/assets/images/foo.123456.png",
        ),
        // the import map renders paths that the asset mapper already resolved
        (
            "already resolved public path",
            "/index.php/blog",
            "/index.php",
            "assets/app.123456.js",
            "/index.php/assets/app.123456.js",
        ),
        (
            "remote path",
            "/index.php/blog",
            "/index.php",
            "https://cdn.example.com/assets/app.123456.js",
            "https://cdn.example.com/assets/app.123456.js",
        ),
        (
            "asset outside of the public prefix",
            "/index.php/blog",
            "/index.php",
            "favicon.ico",
            "/favicon.ico",
        ),
        (
            "no front controller in the url",
            "/blog",
            "/index.php",
            "images/foo.png",
            "/assets/images/foo.123456.png",
        ),
    ] {
        let request_stack = create_request_stack(request_uri, script_name)?;
        let asset_mapper_package = MapperAwareAssetPackage::new(
            create_inner_package(&request_stack),
            create_asset_mapper(),
            Some(request_stack),
            Some(b"/assets/"),
            None,
            None,
        );

        assert_eq!(
            asset_mapper_package.get_url(path.as_bytes())?,
            expected_url.as_bytes(),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn testGetUrlWithoutDevServer() -> TestResult {
    let request_stack = create_request_stack("/index.php/blog", "/index.php")?;
    let asset_mapper_package = MapperAwareAssetPackage::new(
        create_inner_package(&request_stack),
        create_asset_mapper(),
        Some(request_stack),
        None,
        None,
        None,
    );

    assert_eq!(
        asset_mapper_package.get_url(b"images/foo.png")?,
        b"/assets/images/foo.123456.png"
    );
    Ok(())
}

#[test]
fn testGetUrlWithoutRequest() -> TestResult {
    let request_stack = RequestStack::default();
    let asset_mapper_package = MapperAwareAssetPackage::new(
        create_inner_package(&request_stack),
        create_asset_mapper(),
        Some(request_stack),
        Some(b"/assets/"),
        None,
        None,
    );

    assert_eq!(
        asset_mapper_package.get_url(b"images/foo.png")?,
        b"/assets/images/foo.123456.png"
    );
    Ok(())
}

#[test]
fn testGetUrlSkipsTheVersionOfAssetsResolvedByTheMapper() -> TestResult {
    let asset_mapper_package = MapperAwareAssetPackage::new(
        path_package(b"/", static_v1(), None),
        create_asset_mapper(),
        None,
        None,
        Some(path_package(b"/", Arc::new(EmptyVersionStrategy), None)),
        Some(b"/assets/"),
    );

    // the content hash is the version, a second one would point at a file that does not exist
    assert_eq!(
        asset_mapper_package.get_url(b"images/foo.png")?,
        b"/assets/images/foo.123456.png"
    );
    // assets the mapper knows nothing about keep the configured version
    assert_eq!(
        asset_mapper_package.get_url(b"legacy.css")?,
        b"/legacy.css?v1"
    );
    Ok(())
}

#[test]
fn testGetUrlKeepsTheBaseUrlOfAssetsResolvedByTheMapper() -> TestResult {
    let asset_mapper_package = MapperAwareAssetPackage::new(
        Arc::new(UrlPackage::new(
            &[b"https://cdn.example.com"],
            static_v1(),
            None,
        )?),
        create_asset_mapper(),
        None,
        None,
        Some(Arc::new(UrlPackage::new(
            &[b"https://cdn.example.com"],
            Arc::new(EmptyVersionStrategy),
            None,
        )?)),
        Some(b"/assets/"),
    );

    assert_eq!(
        asset_mapper_package.get_url(b"images/foo.png")?,
        b"https://cdn.example.com/assets/images/foo.123456.png"
    );
    Ok(())
}

#[test]
fn testGetUrlSkipsTheVersionOfAPublicPathTheMapperDoesNotResolve() -> TestResult {
    // the import map renders the keys of its entries, which are public paths without a digest
    let asset_mapper_package = MapperAwareAssetPackage::new(
        path_package(b"/", static_v1(), None),
        create_asset_mapper(),
        None,
        None,
        Some(path_package(b"/", Arc::new(EmptyVersionStrategy), None)),
        Some(b"/assets/"),
    );

    assert_eq!(
        asset_mapper_package.get_url(b"assets/app.js")?,
        b"/assets/app.js"
    );
    assert_eq!(
        asset_mapper_package.get_url(b"legacy.css")?,
        b"/legacy.css?v1"
    );
    Ok(())
}

#[test]
fn testGetUrlResolvesALogicalPathStartingWithThePublicPrefix() -> TestResult {
    let asset_mapper = FnAssetMapper::default().on_public_path(|path| {
        (path == b"assets/images/logo.svg")
            .then(|| b"/assets/assets/images/logo-123456.svg".to_vec())
    });
    let asset_mapper_package = MapperAwareAssetPackage::new(
        path_package(b"/", static_v1(), None),
        Arc::new(asset_mapper),
        None,
        None,
        Some(path_package(b"/", Arc::new(EmptyVersionStrategy), None)),
        Some(b"/assets/"),
    );

    assert_eq!(
        asset_mapper_package.get_url(b"assets/images/logo.svg")?,
        b"/assets/assets/images/logo-123456.svg"
    );
    assert_eq!(
        asset_mapper_package.get_url(b"assets/app.123456.js")?,
        b"/assets/app.123456.js"
    );
    Ok(())
}

#[test]
fn testGetUrlSkipsTheVersionWithACustomPublicPrefix() -> TestResult {
    let asset_mapper_package = MapperAwareAssetPackage::new(
        path_package(b"/", static_v1(), None),
        create_asset_mapper(),
        None,
        None,
        Some(path_package(b"/", Arc::new(EmptyVersionStrategy), None)),
        Some(b"/static/"),
    );

    assert_eq!(
        asset_mapper_package.get_url(b"static/app.js")?,
        b"/static/app.js"
    );
    // the default prefix has nothing special about it, it is versioned like any other path
    assert_eq!(
        asset_mapper_package.get_url(b"assets/app.js")?,
        b"/assets/app.js?v1"
    );
    Ok(())
}

#[test]
fn testGetUrlSkipsTheVersionWithTheDevServer() -> TestResult {
    let request_stack = create_request_stack("/index.php/blog", "/index.php")?;
    let asset_mapper_package = MapperAwareAssetPackage::new(
        path_package(b"", static_v1(), Some(&request_stack)),
        create_asset_mapper(),
        Some(request_stack.clone()),
        Some(b"/assets/"),
        Some(path_package(
            b"",
            Arc::new(EmptyVersionStrategy),
            Some(&request_stack),
        )),
        Some(b"/assets/"),
    );

    // the front controller is still added, and the version is still skipped
    assert_eq!(
        asset_mapper_package.get_url(b"images/foo.png")?,
        b"/index.php/assets/images/foo.123456.png"
    );
    assert_eq!(
        asset_mapper_package.get_url(b"assets/app.123456.js")?,
        b"/index.php/assets/app.123456.js"
    );
    Ok(())
}
