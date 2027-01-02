//! Port of ImportMap/Resolver/JsDelivrEsmResolverTest.php.
//!
//! The data providers are recorded from PHP (tests/data/providers.json).
//! Upstream's response callbacks assert each request as it is sent; here
//! they record it and the test compares the record afterwards.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/Resolver/JsDelivrEsmResolverTest.php

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_asset_mapper::import_map::resolver::{
    IMPORT_REGEX, JsDelivrEsmResolver, PackageResolverInterface,
};
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapEntry, ImportMapType, PackageRequireOptions,
};
use php2rs_rustfony_asset_mapper::{Class, Error};
use rstest::rstest;
use symfony_http_client::{FactoryItem, MockHttpClient, MockResponse, ResponseFactory, Returned};

use crate::common::{TestResult, bytes, opt_bytes, provider, s};

type Requests = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// A public property of a recorded object.
fn prop(object: &Value, name: &str) -> Value {
    let Value::Object(object) = object else {
        panic!("not an object: {object:?}");
    };
    object
        .properties()
        .get(&Key::from_bytes(name.as_bytes()))
        .cloned()
        .unwrap_or(Value::Null)
}

fn get(array: &Value, key: &str) -> Value {
    match array {
        Value::Array(array) => array
            .get(&Key::from_bytes(key.as_bytes()))
            .cloned()
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn values(array: &Value) -> Vec<Value> {
    match array {
        Value::Array(array) => array.values().cloned().collect(),
        other => panic!("not an array: {other:?}"),
    }
}

fn pairs(array: &Value) -> Vec<(Vec<u8>, Value)> {
    match array {
        Value::Array(array) => array
            .iter()
            .map(|(key, value)| {
                let key = match key {
                    Key::Int(n) => n.to_string().into_bytes(),
                    Key::Str(name) => name.as_bytes().to_vec(),
                };
                (key, value.clone())
            })
            .collect(),
        other => panic!("not an array: {other:?}"),
    }
}

/// A recorded `PackageRequireOptions`.
fn require_options(object: &Value) -> PackageRequireOptions {
    PackageRequireOptions::new(
        bytes(&prop(object, "packageModuleSpecifier")),
        opt_bytes(&prop(object, "versionConstraint")).as_deref(),
        opt_bytes(&prop(object, "importName")).as_deref(),
        opt_bytes(&prop(object, "path")).as_deref(),
        prop(object, "entrypoint").is_truthy(),
    )
    .with_use_esm(prop(object, "useEsm").is_truthy())
}

/// A recorded `ImportMapEntry`.
fn entry(object: &Value) -> ImportMapEntry {
    let r#type = ImportMapType::try_from_value(&bytes(&prop(&prop(object, "type"), "value")))
        .unwrap_or_else(|| panic!("no type: {object:?}"));
    ImportMapEntry::create_remote(
        bytes(&prop(object, "importName")),
        r#type,
        bytes(&prop(object, "path")),
        bytes(&prop(object, "version")),
        bytes(&prop(object, "packageModuleSpecifier")),
        prop(object, "isEntrypoint").is_truthy(),
    )
    .with_use_esm(prop(object, "useEsm").is_truthy())
}

/// A `MockHttpClient` whose responses are callbacks that record the
/// request and answer the bodies in order.
fn mock_client(bodies: Vec<Vec<u8>>, requests: &Requests) -> Arc<MockHttpClient> {
    let items: Vec<FactoryItem> = bodies
        .into_iter()
        .map(|body| {
            let requests = Arc::clone(requests);
            FactoryItem::Callback(Arc::new(move |method: &str, url: &[u8], _: &PhpArray| {
                requests
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((method.to_owned(), url.to_vec()));
                Ok(Returned::from(MockResponse::new(
                    body.clone(),
                    PhpArray::new(),
                )))
            }))
        })
        .collect();
    Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(items),
        Some("https://example.com"),
    ))
}

/// Each request is a GET whose URL ends with the expected one.
fn assert_requests(name: &str, requests: &Requests, expected_urls: &[Vec<u8>]) {
    let requests = requests.lock().unwrap_or_else(PoisonError::into_inner);
    for ((method, url), expected) in requests.iter().zip(expected_urls) {
        assert_eq!(method, "GET", "{name}");
        assert!(
            url.ends_with(expected),
            "{name}: {} does not end with {}",
            s(url),
            s(expected)
        );
    }
}

/// PHP's `trim()`.
fn trim(text: &[u8]) -> &[u8] {
    let is_space = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0B');
    let start = text.iter().position(|c| !is_space(c)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|c| !is_space(c))
        .map_or(start, |n| n + 1);
    &text[start..end.max(start)]
}

#[test]
fn testResolvePackages() -> TestResult {
    for (name, args) in provider("JsDelivrEsmResolverTest", "testResolvePackages") {
        let packages: Vec<PackageRequireOptions> =
            values(&args[0]).iter().map(require_options).collect();
        let expected_requests = values(&args[1]);
        let expected_resolved_packages = pairs(&args[2]);

        let mut bodies = Vec::new();
        let mut urls = Vec::new();
        for expected_request in &expected_requests {
            urls.push(bytes(&get(expected_request, "url")));
            let body = get(&get(expected_request, "response"), "body");
            bodies.push(match body {
                Value::Null => b"any body".to_vec(),
                Value::Array(_) => php2rs_compatibility_tools::value::json::encode(&body, 0, 512)
                    .ok()
                    .and_then(|encoded| encoded.json)
                    .unwrap_or_else(|| panic!("{name}: json_encode() failed"))
                    .into_bytes(),
                other => bytes(&other),
            });
        }
        let requests = Requests::default();
        let http_client = mock_client(bodies, &requests);

        let provider = JsDelivrEsmResolver::new(Some(Arc::clone(&http_client) as _))?;
        let actual_resolved_packages = provider.resolve_packages(&packages)?;
        assert_requests(&name, &requests, &urls);
        assert_eq!(
            actual_resolved_packages.len(),
            expected_resolved_packages.len(),
            "{name}"
        );
        for package in &actual_resolved_packages {
            let import_name = &package.require_options.import_name;
            let expected = expected_resolved_packages
                .iter()
                .find(|(key, _)| key == import_name)
                .unwrap_or_else(|| panic!("{name}: unexpected package {}", s(import_name)));
            assert_eq!(
                package.version,
                bytes(&get(&expected.1, "version")),
                "{name}"
            );
        }

        assert_eq!(
            usize::try_from(http_client.get_requests_count())?,
            expected_requests.len(),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn testResolveRawPackageWithoutFilePath() -> TestResult {
    let http_client = MockHttpClient::new(ResponseFactory::None, None);
    let resolver = JsDelivrEsmResolver::new(Some(Arc::new(http_client)))?;

    let error = resolver
        .resolve_packages(&[PackageRequireOptions::package("fullcalendar").with_use_esm(false)])
        .expect_err("no path");
    assert!(error.class().is_runtime());
    assert_eq!(
        "The package \"fullcalendar\" must be required with the path to the file to download, e.g. \"fullcalendar/dist/index.js\", when the jsDelivr ESM build is not used.",
        error.message_lossy()
    );
    Ok(())
}

#[test]
fn testDownloadPackages() -> TestResult {
    for (name, args) in provider("JsDelivrEsmResolverTest", "testDownloadPackages") {
        let import_map_entries: Vec<(Vec<u8>, ImportMapEntry)> = pairs(&args[0])
            .iter()
            .map(|(key, object)| (key.clone(), entry(object)))
            .collect();
        let expected_requests = values(&args[1]);
        let expected_return = pairs(&args[2]);

        let urls: Vec<Vec<u8>> = expected_requests
            .iter()
            .map(|r| bytes(&get(r, "url")))
            .collect();
        let bodies = expected_requests
            .iter()
            .map(|r| bytes(&get(r, "body")))
            .collect();
        let requests = Requests::default();
        let http_client = mock_client(bodies, &requests);

        let provider = JsDelivrEsmResolver::new(Some(Arc::clone(&http_client) as _))?;
        let actual_return = provider.download_packages(&import_map_entries, None)?;
        assert_requests(&name, &requests, &urls);

        assert_eq!(actual_return.len(), expected_return.len(), "{name}");
        for ((key, data), (expected_key, expected)) in actual_return.iter().zip(&expected_return) {
            assert_eq!(s(key), s(expected_key), "{name}");
            assert_eq!(
                s(trim(&data.content)),
                s(&bytes(&get(expected, "content"))),
                "{name}"
            );
            let dependencies: Vec<String> = values(&get(expected, "dependencies"))
                .iter()
                .map(|d| s(&bytes(d)))
                .collect();
            assert_eq!(
                data.dependencies.iter().map(|d| s(d)).collect::<Vec<_>>(),
                dependencies,
                "{name}"
            );
            let extra_files: Vec<(String, String)> = pairs(&get(expected, "extraFiles"))
                .iter()
                .map(|(file, content)| (s(file), s(&bytes(content))))
                .collect();
            assert_eq!(
                data.extra_files
                    .iter()
                    .map(|(file, content)| (s(file), s(content)))
                    .collect::<Vec<_>>(),
                extra_files,
                "{name}"
            );
        }
        assert_eq!(
            usize::try_from(http_client.get_requests_count())?,
            expected_requests.len(),
            "{name}"
        );
    }
    Ok(())
}

fn remote_css(import_name: &str, version: &str) -> (Vec<u8>, ImportMapEntry) {
    (
        import_name.as_bytes().to_vec(),
        ImportMapEntry::create_remote(
            import_name,
            ImportMapType::Css,
            "does not matter",
            version,
            import_name,
            false,
        ),
    )
}

/// `downloadPackages()` of the CSS file of bootstrap-icons.
fn download_css(
    expected_requests: &[(&str, &str)],
) -> Result<Vec<(String, String)>, Box<dyn std::error::Error + Send + Sync>> {
    let import_name = "bootstrap-icons/font/bootstrap-icons.min.css";
    download_css_of(import_name, "1.1.1", expected_requests)
}

/// Runs `downloadPackages()` of one CSS entry against the requests and
/// answers the extra files.
fn download_css_of(
    import_name: &str,
    version: &str,
    expected_requests: &[(&str, &str)],
) -> Result<Vec<(String, String)>, Box<dyn std::error::Error + Send + Sync>> {
    let urls: Vec<Vec<u8>> = expected_requests
        .iter()
        .map(|(url, _)| url.as_bytes().to_vec())
        .collect();
    let bodies = expected_requests
        .iter()
        .map(|(_, body)| body.as_bytes().to_vec())
        .collect();
    let requests = Requests::default();
    let http_client = mock_client(bodies, &requests);

    let provider = JsDelivrEsmResolver::new(Some(Arc::clone(&http_client) as _))?;
    let actual_return = provider.download_packages(&[remote_css(import_name, version)], None)?;
    assert_requests("css", &requests, &urls);
    assert_eq!(
        usize::try_from(http_client.get_requests_count())?,
        expected_requests.len()
    );

    let (_, package_data) = actual_return
        .iter()
        .find(|(key, _)| key == import_name.as_bytes())
        .ok_or("no package data")?;
    Ok(package_data
        .extra_files
        .iter()
        .map(|(file, content)| (s(file), s(content)))
        .collect())
}

fn pairs_of(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

#[test]
fn testDownloadCssFileWithUrlReferences() -> TestResult {
    let extra_files = download_css(&[
        (
            "/npm/bootstrap-icons@1.1.1/font/bootstrap-icons.min.css",
            "@font-face{font-display:block;font-family:bootstrap-icons;src:\n    url(\"fonts/bootstrap-icons.woff2?2820a3852bdb9a5832199cc61cec4e65\") format(\"woff2\"),\n    url(\"fonts/bootstrap-icons.woff?2820a3852bdb9a5832199cc61cec4e65\") format(\"woff\")},\n    url(\"./fonts/bootstrap-icons.woff-fake-dot-slash\") format(\"woff-fake-dot-slash\"),\n    url(\"../fonts/bootstrap-icons.woff-fake-dot-dot-slash\") format(\"woff-fake-dot-dot-slash\"),\n    url(\"data:will-be-ignored\") format(\"woff-fake-data-format\"),\n    url(\"data:https://example.com/will-be-ignored\") format(\"woff-fake-absolute-url\"),\n    .bi::before,[class*=\" bi-\"]::before,[class^=bi-]::before{display:inline-block;font-family:bootstrap-icons!important;font-style:normal;font-weight:400!important;font-variant:normal;text-transform:none;",
        ),
        (
            "/npm/bootstrap-icons@1.1.1/font/fonts/bootstrap-icons.woff2",
            "woff2 font contents",
        ),
        (
            "/npm/bootstrap-icons@1.1.1/font/fonts/bootstrap-icons.woff",
            "woff font contents",
        ),
        (
            "/npm/bootstrap-icons@1.1.1/font/fonts/bootstrap-icons.woff-fake-dot-slash",
            "woff font fake dot slash contents",
        ),
        (
            "/npm/bootstrap-icons@1.1.1/fonts/bootstrap-icons.woff-fake-dot-dot-slash",
            "woff font fake dot dot slash contents",
        ),
    ])?;

    assert_eq!(extra_files.len(), 4);
    assert_eq!(
        extra_files,
        pairs_of(&[
            ("/font/fonts/bootstrap-icons.woff2", "woff2 font contents"),
            ("/font/fonts/bootstrap-icons.woff", "woff font contents"),
            (
                "/font/fonts/bootstrap-icons.woff-fake-dot-slash",
                "woff font fake dot slash contents"
            ),
            (
                "/fonts/bootstrap-icons.woff-fake-dot-dot-slash",
                "woff font fake dot dot slash contents"
            ),
        ])
    );
    Ok(())
}

#[test]
fn testDownloadCssRecursivelyDownloadsUrlCss() -> TestResult {
    let font_face = "@font-face{font-display:block;font-family:bootstrap-icons;src:url(\"fonts/bootstrap-icons.woff2?2820a3852bdb9a5832199cc61cec4e65\") format(\"woff2\"),";
    let extra_files = download_css(&[
        (
            "/npm/bootstrap-icons@1.1.1/font/bootstrap-icons.min.css",
            "@import url(\"../other.css\");",
        ),
        ("/npm/bootstrap-icons@1.1.1/other.css", font_face),
        (
            "/npm/bootstrap-icons@1.1.1/fonts/bootstrap-icons.woff2",
            "woff2 font contents",
        ),
    ])?;

    assert_eq!(extra_files.len(), 2);
    assert_eq!(
        extra_files,
        pairs_of(&[
            ("/other.css", font_face),
            ("/fonts/bootstrap-icons.woff2", "woff2 font contents"),
        ])
    );
    Ok(())
}

#[test]
fn testImportRegex() -> TestResult {
    let pattern = Pcre::new(IMPORT_REGEX.as_bytes())?;
    for (name, args) in provider("JsDelivrEsmResolverTest", "testImportRegex") {
        let subject = bytes(&args[0]);
        let expected_packages = values(&args[1]);

        // preg_match_all()
        let mut matches = Vec::new();
        let mut offset = 0;
        while let Some(groups) = pattern.captures_from(&subject, offset)? {
            let Some(Some((start, end))) = groups.first().copied() else {
                break;
            };
            offset = if end > start { end } else { end + 1 };
            matches.push(groups);
        }
        let part = |groups: &php2rs_compatibility_tools::regex::Groups, n: usize| {
            groups
                .get(n)
                .copied()
                .flatten()
                .map_or_default(|(start, end)| s(&subject[start..end]))
        };

        assert_eq!(matches.len(), expected_packages.len(), "{name}");
        let expected_names: Vec<String> = expected_packages
            .iter()
            .map(|p| s(&bytes(&values(p)[0])))
            .collect();
        let expected_versions: Vec<String> = expected_packages
            .iter()
            .map(|p| s(&bytes(&values(p)[1])))
            .collect();
        let actual_names: Vec<String> = matches.iter().map(|g| part(g, 2) + &part(g, 4)).collect();
        let actual_versions: Vec<String> = matches.iter().map(|g| part(g, 3)).collect();

        assert_eq!(actual_names, expected_names, "{name}");
        assert_eq!(actual_versions, expected_versions, "{name}");
    }
    Ok(())
}

#[test]
fn testDownloadCssFileAtPackageRootWithUrlReferences() -> TestResult {
    let extra_files = download_css_of(
        "some-css-package",
        "1.0.0",
        &[
            (
                "/npm/some-css-package@1.0.0",
                r#"@font-face{src:url("fonts/a.woff2") format("woff2"),url("../b.woff2") format("woff2")}"#,
            ),
            (
                "/npm/some-css-package@1.0.0/fonts/a.woff2",
                "a font contents",
            ),
            ("/npm/some-css-package@1.0.0/b.woff2", "b font contents"),
        ],
    )?;

    assert_eq!(
        pairs_of(&[
            ("/fonts/a.woff2", "a font contents"),
            ("/b.woff2", "b font contents"),
        ]),
        extra_files
    );
    Ok(())
}

const DOT_SEGMENTS: &[u8] = br#"import "/npm/foo@1.0.0/../../bar@1.0.0/bar.js/+esm";"#;

fn assert_rejects_dot_segments(error: &Error) {
    assert_eq!(Class::Runtime, error.class());
    assert_eq!(
        "Invalid import \"foo/../../bar@1.0.0/bar.js\": \".\" and \"..\" path segments are not allowed.",
        error.message_lossy()
    );
}

#[test]
fn testResolvePackagesRejectsDotSegmentsInImports() -> TestResult {
    let factory = |_: &str, url: &[u8], _: &PhpArray| {
        let url = s(url);
        let body: &[u8] = if url.contains("/resolved") {
            br#"{"version":"1.0.0"}"#
        } else if url.contains("/entrypoints") {
            br#"{"entrypoints":[]}"#
        } else {
            DOT_SEGMENTS
        };
        Ok(Returned::from(MockResponse::new(
            body.to_vec(),
            PhpArray::new(),
        )))
    };
    let http_client = MockHttpClient::new(ResponseFactory::callback(factory), None);
    let provider = JsDelivrEsmResolver::new(Some(Arc::new(http_client)))?;

    let foo = PackageRequireOptions::new("foo", None, None, None, false);
    let error = provider.resolve_packages(&[foo]).expect_err("no exception");

    assert_rejects_dot_segments(&error);
    Ok(())
}

#[test]
fn testDownloadPackagesRejectsDotSegmentsInImports() -> TestResult {
    let http_client = mock_client(vec![DOT_SEGMENTS.to_vec()], &Requests::default());
    let provider = JsDelivrEsmResolver::new(Some(http_client))?;

    let foo = ImportMapEntry::create_remote(
        "foo",
        ImportMapType::Js,
        "does not matter",
        "1.0.0",
        "foo",
        false,
    );
    let error = provider
        .download_packages(&[(b"foo".to_vec(), foo)], None)
        .map(|_| ())
        .expect_err("no exception");

    assert_rejects_dot_segments(&error);
    Ok(())
}

const MISSING: &str = "Couldn't find the requested file.";

/// A client that answers `respond($url)`: the status and the body.
fn responding_client(
    respond: impl Fn(&str) -> (i64, String) + Send + Sync + 'static,
) -> Arc<MockHttpClient> {
    Arc::new(MockHttpClient::new(
        ResponseFactory::callback(move |_, url, _| {
            let (status, body) = respond(&s(url));
            let mut info = PhpArray::new();
            info.insert("http_code", Value::Int(status));
            Ok(MockResponse::new(body.into_bytes(), info).into())
        }),
        Some("https://example.com"),
    ))
}

/// The answers about versions and entrypoints that the tests of lazy
/// imports share; `None` for another URL.
fn metadata(url: &str) -> Option<(i64, String)> {
    if url.contains("/resolved") {
        Some((200, r#"{"version":"1.0.0"}"#.to_owned()))
    } else if url.contains("/entrypoints") {
        Some((200, r#"{"entrypoints":[]}"#.to_owned()))
    } else {
        None
    }
}

fn raw_editor() -> Vec<(Vec<u8>, ImportMapEntry)> {
    vec![(
        b"editor".to_vec(),
        ImportMapEntry::create_remote(
            b"editor".to_vec(),
            ImportMapType::Js,
            b"/any/path".to_vec(),
            b"1.0.0".to_vec(),
            b"editor/index.js".to_vec(),
            false,
        )
        .with_use_esm(false),
    )]
}

fn specifiers(client: Arc<MockHttpClient>, package: &str) -> Result<Vec<String>, Error> {
    let packages = JsDelivrEsmResolver::new(Some(client))?
        .resolve_packages(&[PackageRequireOptions::new(package, None, None, None, false)])?;
    Ok(packages
        .iter()
        .map(|package| s(&package.require_options.package_module_specifier))
        .collect())
}

fn assert_runtime_error(error: &Error, message: &str) {
    assert_eq!(Class::Runtime, error.class());
    assert!(
        error.message_lossy().contains(message),
        "{}",
        error.message_lossy()
    );
}

#[test]
fn testDownloadRawPackageSkipsTheLazyFilesThatAreMissing() -> TestResult {
    let client = responding_client(|url| {
        if url.ends_with("/editor@1.0.0/index.js") {
            (200, r#"import "./core.js"; const css = () => import("./css.js"), node = () => import("./node.js");"#.to_owned())
        } else if url.ends_with("/editor@1.0.0/core.js") {
            (200, "core".to_owned())
        } else if url.ends_with("/editor@1.0.0/css.js") {
            (200, "css".to_owned())
        } else {
            (404, MISSING.to_owned())
        }
    });

    let packages =
        JsDelivrEsmResolver::new(Some(client))?.download_packages(&raw_editor(), None)?;

    assert_eq!(
        vec![
            (b"/core.js".to_vec(), b"core".to_vec()),
            (b"/css.js".to_vec(), b"css".to_vec())
        ],
        packages[0].1.extra_files
    );
    Ok(())
}

/// The error when `/index.js` has `content` and each other file answers
/// `status`.
fn raw_package_error(
    content: &'static str,
    status: i64,
    body: &'static str,
) -> Result<Option<Error>, Error> {
    let client = responding_client(move |url| {
        if url.ends_with("/editor@1.0.0/index.js") {
            (200, content.to_owned())
        } else {
            (status, body.to_owned())
        }
    });
    Ok(JsDelivrEsmResolver::new(Some(client))?
        .download_packages(&raw_editor(), None)
        .err())
}

#[test]
fn testDownloadRawPackageFailsWhenALazyFileCannotBeDownloaded() -> TestResult {
    assert_runtime_error(
        &raw_package_error(
            r#"const css = () => import("./css.js");"#,
            503,
            "Service unavailable",
        )?
        .ok_or("no exception")?,
        "Error 503 downloading extra imported files from jsDelivr for \"editor\".",
    );
    Ok(())
}

#[test]
fn testDownloadRawPackageFailsWhenAnImportedFileIsMissing() -> TestResult {
    assert_runtime_error(
        &raw_package_error(
            r#"const lazy = () => import("./core.js"); import "./core.js";"#,
            404,
            MISSING,
        )?
        .ok_or("no exception")?,
        "Error 404 downloading extra imported files from jsDelivr for \"editor\".",
    );
    Ok(())
}

#[test]
fn testResolvePackagesSkipsTheLazyImportsThatFail() -> TestResult {
    let client = responding_client(|url| {
        if url.contains("/unknown/resolved") {
            return (404, "Not found".to_owned());
        }
        metadata(url).unwrap_or_else(|| {
            let (status, body) = if url.ends_with("/editor@1.0.0/+esm") {
                (200, r#"const l=[()=>import("/npm/editor@1.0.0/css.js/+esm"),()=>import("/npm/editor@1.0.0/php.js/+esm"),()=>import("/npm/unknown/+esm"),()=>import("/npm/huge@1.0.0/+esm"),()=>import("/npm/sharp@1.0.0/+esm")]"#)
            } else if url.ends_with("/huge@1.0.0/+esm") {
                (403, "Package size exceeded the configured limit of 150 MB.")
            } else if url.ends_with("/sharp@1.0.0/+esm") {
                (500, "Failed to bundle sharp@1.0.0 as ESM.")
            } else if url.ends_with("/editor@1.0.0/css.js/+esm") {
                (200, r#"import"/npm/css-parser@1.0.0/+esm""#)
            } else {
                (404, MISSING)
            };
            (status, body.to_owned())
        })
    });

    assert_eq!(
        vec!["editor", "editor/css.js"],
        specifiers(client, "editor")?
    );
    Ok(())
}

#[rstest]
#[case::version(
    "/highlighter/resolved",
    "Error 503 finding version from jsDelivr for the following packages: \"highlighter\"."
)]
#[case::content(
    "/highlighter@1.0.0/+esm",
    "Error 503 requiring packages from jsDelivr for \"highlighter\"."
)]
fn testResolvePackagesFailsWhenALazyImportFailsWithAnotherError(
    #[case] failing_url: &'static str,
    #[case] expected_message: &str,
) {
    let client = responding_client(move |url| {
        if url.contains(failing_url) {
            return (503, "Service unavailable".to_owned());
        }
        metadata(url).unwrap_or_else(|| {
            (
                200,
                r#"const l=()=>import("/npm/highlighter/+esm")"#.to_owned(),
            )
        })
    });

    let error = specifiers(client, "editor").expect_err("no exception");
    assert_runtime_error(&error, expected_message);
}

#[test]
fn testResolvePackagesRequestsAModuleImportedSeveralTimesOnce() -> TestResult {
    let urls = Arc::new(Mutex::new(Vec::new()));
    let requested = Arc::clone(&urls);
    let client = responding_client(move |url| {
        requested
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url.to_owned());
        metadata(url).unwrap_or_else(|| {
            let body = if url.ends_with("/charts@1.0.0/+esm") {
                r#"import"/npm/colors@1.0.0/+esm";const l=[()=>import("/npm/bar@1.0.0/+esm"),()=>import("/npm/pie@1.0.0/+esm")]"#
            } else if url.ends_with("/shapes@1.0.0/+esm") {
                "shapes"
            } else {
                r#"import"/npm/shapes@1.0.0/+esm""#
            };
            (200, body.to_owned())
        })
    });

    assert_eq!(
        vec!["charts", "colors", "bar", "pie", "shapes"],
        specifiers(client, "charts")?
    );
    let urls = urls.lock().unwrap_or_else(PoisonError::into_inner);
    let unique: HashSet<&String> = urls.iter().collect();
    assert_eq!(unique.len(), urls.len(), "{urls:?}");
    Ok(())
}

#[rstest]
#[case::first(
    r#"import"/npm/css-parser@1.0.0/+esm";const l=()=>import("/npm/css-parser@1.0.0/+esm")"#
)]
#[case::last(
    r#"const l=()=>import("/npm/css-parser@1.0.0/+esm");import"/npm/css-parser@1.0.0/+esm""#
)]
fn testResolvePackagesFailsWhenAnImportThatIsNotLazyFails(#[case] content: &'static str) {
    let client = responding_client(move |url| {
        metadata(url).unwrap_or_else(|| {
            if url.ends_with("/editor@1.0.0/+esm") {
                (200, content.to_owned())
            } else {
                (404, MISSING.to_owned())
            }
        })
    });

    let error = specifiers(client, "editor").expect_err("no exception");
    assert_runtime_error(
        &error,
        "Error 404 requiring packages from jsDelivr for \"css-parser\".",
    );
}
