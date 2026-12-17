//! `Test\AbstractRequestParserTestCase`, for the tests of request parsers
//! (the mailer and notifier bridges): the request it parses and the
//! fixtures it reads.
//!
//! Upstream: symfony/webhook Test/AbstractRequestParserTestCase.php

use std::path::{Path, PathBuf};

use php_value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::{Create, Request};

use crate::client::{Parsed, RequestParserInterface};
use crate::exception::Result;

/// `abstract class AbstractRequestParserTestCase`.
pub trait AbstractRequestParserTestCase {
    /// `createRequestParser()`.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface>;

    /// `getSecret()`.
    fn get_secret(&self) -> String {
        String::new()
    }

    /// `createRequest($payload)`: a JSON `POST` to `/`.
    ///
    /// # Errors
    ///
    /// What `Request::create()` throws.
    fn create_request(&self, payload: &str) -> Result<Request> {
        default_request(payload)
    }

    /// `getFixtureExtension()`.
    fn get_fixture_extension(&self) -> &'static str {
        "json"
    }

    /// `testParse($payload, $expected)`'s parse: what the parser gives for
    /// the payload.
    ///
    /// # Errors
    ///
    /// What the parser throws.
    fn parse(&self, payload: &str) -> Result<Option<Parsed>> {
        let mut request = self.create_request(payload)?;
        self.create_request_parser()
            .parse(&mut request, &self.get_secret())
    }
}

/// `AbstractRequestParserTestCase::createRequest()`.
///
/// # Errors
///
/// What `Request::create()` throws.
pub fn default_request(payload: &str) -> Result<Request> {
    let mut server = PhpArray::new();
    server.insert("CONTENT_TYPE", Value::from("application/json"));
    Ok(Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server,
            content: payload.into(),
            ..Create::default()
        },
    )?)
}

/// `getPayloads()`'s files: the fixtures under `dir` with the extension,
/// by their path from `dir`, sorted.
///
/// # Errors
///
/// What reading the directory gives.
pub fn fixtures(dir: &Path, extension: &str) -> std::io::Result<Vec<(String, PathBuf)>> {
    fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(&path, files)?;
            } else {
                files.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(dir, &mut files)?;
    let mut fixtures: Vec<(String, PathBuf)> = files
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .filter_map(|path| {
            let name = path.strip_prefix(dir).ok()?.to_string_lossy().into_owned();
            Some((name, path))
        })
        .collect();
    fixtures.sort();
    Ok(fixtures)
}
