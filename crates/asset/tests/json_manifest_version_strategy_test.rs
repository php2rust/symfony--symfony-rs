//! Port of VersionStrategy/JsonManifestVersionStrategyTest.php.
//!
//! Each provider gives two strategies: a remote manifest read through a
//! `MockHttpClient` that serves tests/Fixtures (404 for a missing file),
//! and the local file. `expectExceptionMessageMatches()` is checked
//! with the pattern's fixed parts around its `(.*)` directory.
//!
//! Upstream: symfony/asset Tests/VersionStrategy/JsonManifestVersionStrategyTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_asset::version_strategy::{
    JsonManifestVersionStrategy, VersionStrategyInterface,
};
use php2rs_rustfony_asset::{Class, Result};
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory, Returned};

use crate::common::{TestResult, s};

fn fixtures() -> String {
    format!("{}/tests/Fixtures/", env!("CARGO_MANIFEST_DIR"))
}

fn info(key: &str, value: Value) -> PhpArray {
    let mut info = PhpArray::new();
    info.insert(Key::from_bytes(key.as_bytes()), value);
    info
}

/// `provideStrategies($manifestPath, $strictMode)`.
fn provide_strategies(
    manifest_path: &str,
    strict_mode: bool,
) -> Result<Vec<JsonManifestVersionStrategy>> {
    let http_client = MockHttpClient::new(
        ResponseFactory::callback(|_method, url, _options| {
            let url = String::from_utf8_lossy(url);
            let basename = url.rsplit('/').next().unwrap_or_default();
            let filename = format!("{}{basename}", fixtures());

            if let Ok(content) = std::fs::read(&filename) {
                let mut headers = PhpArray::new();
                headers.insert(
                    Key::from_bytes(b"content-type"),
                    Value::from(PhpString::from(b"application/json".to_vec())),
                );
                return Ok(Returned::from(MockResponse::new(
                    content,
                    info("http_headers", Value::Array(headers)),
                )));
            }

            Ok(Returned::from(MockResponse::new(
                "{}",
                info("http_code", Value::Int(404)),
            )))
        }),
        None,
    );

    Ok(vec![
        JsonManifestVersionStrategy::new(
            format!("https://cdn.example.com/{manifest_path}"),
            Some(Arc::new(http_client)),
            strict_mode,
        )?,
        JsonManifestVersionStrategy::new(
            format!("{}{manifest_path}", fixtures()),
            None,
            strict_mode,
        )?,
    ])
}

/// `provideValidStrategies()`.
fn provide_valid_strategies() -> Result<Vec<JsonManifestVersionStrategy>> {
    provide_strategies("manifest-valid.json", false)
}

#[test]
fn testGetVersion() -> TestResult {
    for strategy in provide_valid_strategies()? {
        assert_eq!(s(&strategy.get_version(b"main.js")?), "main.123abc.js");
    }
    Ok(())
}

#[test]
fn testApplyVersion() -> TestResult {
    for strategy in provide_valid_strategies()? {
        assert_eq!(
            s(&strategy.apply_version(b"css/styles.css")?),
            "css/styles.555def.css"
        );
    }
    Ok(())
}

fn assert_versions(
    strategies: &[JsonManifestVersionStrategy],
    versions: &[(&str, &str)],
) -> TestResult {
    for strategy in strategies {
        for (path, expected) in versions {
            assert_eq!(s(&strategy.apply_version(path.as_bytes())?), *expected);
        }
    }
    Ok(())
}

/// `provideValidStrictStrategies()`.
fn provide_valid_strict_strategies() -> Result<Vec<JsonManifestVersionStrategy>> {
    provide_strategies("manifest-valid.json", true)
}

#[test]
fn testApplyVersionKeepsTheFragment() -> TestResult {
    assert_versions(
        &provide_valid_strategies()?,
        &[
            ("css/styles.css#icon", "css/styles.555def.css#icon"),
            ("css/other.css#icon", "css/other.css#icon"),
        ],
    )
}

#[test]
fn testApplyVersionKeepsTheFragmentInStrictMode() -> TestResult {
    assert_versions(
        &provide_valid_strict_strategies()?,
        &[("css/styles.css#icon", "css/styles.555def.css#icon")],
    )
}

#[test]
fn testApplyVersionPrefersAManifestKeyContainingAHash() -> TestResult {
    assert_versions(
        &provide_valid_strict_strategies()?,
        &[("sprites/a#1.svg", "sprites/a%231.abc.svg")],
    )
}

#[test]
fn testApplyVersionKeepsTheQueryString() -> TestResult {
    assert_versions(
        &provide_valid_strategies()?,
        &[
            ("css/styles.css?x=1", "css/styles.555def.css?x=1"),
            ("css/styles.css?x=1#icon", "css/styles.555def.css?x=1#icon"),
            ("css/styles.css#icon?x", "css/styles.555def.css#icon?x"),
            ("app.js?debug=1", "app.js?id=123abc&debug=1"),
            ("css/other.css?x=1", "css/other.css?x=1"),
        ],
    )
}

#[test]
fn testApplyVersionWithFragmentInManifest() -> TestResult {
    assert_versions(
        &provide_valid_strategies()?,
        &[
            ("icons.svg?dark=1", "icons.abc.svg?dark=1#home"),
            ("map.svg?lang=en", "map.svg?v=3&lang=en#start"),
            ("icons.svg#other", "icons.abc.svg#other"),
            ("map.svg?lang=en#other", "map.svg?v=3&lang=en#other"),
            ("sprites/a#1.svg?x=1", "sprites/a%231.abc.svg?x=1"),
            (
                "sprites/a#1.svg?x=1#other",
                "sprites/a%231.abc.svg?x=1#other",
            ),
        ],
    )
}

#[test]
fn testApplyVersionKeepsTheQueryStringInStrictMode() -> TestResult {
    assert_versions(
        &provide_valid_strict_strategies()?,
        &[("css/styles.css?x=1", "css/styles.555def.css?x=1")],
    )
}

#[test]
fn testApplyVersionPrefersAManifestKeyContainingAQueryString() -> TestResult {
    assert_versions(
        &provide_valid_strict_strategies()?,
        &[
            ("img.php?id=1", "img.1.abc.php"),
            ("img.php?id=1#icon", "img.1.abc.php#icon"),
        ],
    )
}

#[test]
fn testApplyVersionWhenKeyDoesNotExistInManifest() -> TestResult {
    for strategy in provide_valid_strategies()? {
        assert_eq!(
            s(&strategy.apply_version(b"css/other.css")?),
            "css/other.css"
        );
    }
    Ok(())
}

#[test]
fn testStrictExceptionWhenKeyDoesNotExistInManifest() -> TestResult {
    let manifest = format!("{}manifest-valid.json", fixtures());
    // provideStrictStrategies(): (path, the message pattern's parts)
    let cases: [(&str, &str, &str); 2] = [
        (
            "css/styles.555def.css",
            r#"Asset "css/styles.555def.css" not found in manifest ""#,
            r#"/manifest-valid.json". Did you mean one of these? "css/styles.css", "css/style.css"."#,
        ),
        (
            "img/avatar.png",
            r#"Asset "img/avatar.png" not found in manifest ""#,
            r#"/manifest-valid.json"."#,
        ),
    ];
    for (path, prefix, suffix) in cases {
        let strategy = JsonManifestVersionStrategy::new(manifest.clone(), None, true)?;
        let error = strategy.get_version(path.as_bytes()).err();
        let Some(error) = error else {
            panic!("{path}: no exception");
        };
        assert_eq!(error.class(), Class::AssetNotFound);
        let message = s(error.get_message());
        assert!(
            message.starts_with(prefix) && message.ends_with(suffix),
            "{message}"
        );
    }
    Ok(())
}

#[test]
fn testMissingManifestFileThrowsException() -> TestResult {
    for strategy in provide_strategies("non-existent-file.json", true)? {
        let error = strategy.get_version(b"main.js").err();
        assert!(error.is_some_and(|e| e.class().is_runtime()));
    }
    Ok(())
}

#[test]
fn testMissingManifestFileReturnsOriginalPathInNonStrictMode() -> TestResult {
    for strategy in provide_strategies("non-existent-file.json", false)? {
        assert_eq!(s(&strategy.apply_version(b"main.js")?), "main.js");
    }
    Ok(())
}

#[test]
fn testManifestFileWithBadJSONThrowsException() -> TestResult {
    for strategy in provide_strategies("manifest-invalid.json", false)? {
        let error = strategy.get_version(b"main.js").err();
        assert!(
            error.as_ref().is_some_and(
                |e| e.class().is_runtime() && s(e.get_message()).contains("Error parsing JSON")
            ),
            "{error:?}"
        );
    }
    Ok(())
}

#[test]
fn testRemoteManifestFileWithoutHttpClient() {
    let error =
        JsonManifestVersionStrategy::new("https://cdn.example.com/manifest.json", None, false)
            .err();
    assert!(
        error.as_ref().is_some_and(|e| e.class().is_logic()
            && s(e.get_message()).contains(
                r#"The "Symfony\Component\Asset\VersionStrategy\JsonManifestVersionStrategy" class needs an HTTP client to use a remote manifest. Try running "composer require symfony/http-client"."#
            )),
        "{error:?}"
    );
}
