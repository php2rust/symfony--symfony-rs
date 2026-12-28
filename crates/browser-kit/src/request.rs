//! Port of Symfony\Component\BrowserKit\Request.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Request.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// `Request`: what a browser sends, before a client turns it into its own
/// request type.
#[derive(Debug, Clone)]
pub struct Request {
    uri: String,
    method: String,
    parameters: PhpArray,
    files: PhpArray,
    cookies: PhpArray,
    server: PhpArray,
    content: Option<PhpString>,
}

impl Request {
    /// `new Request($uri, $method, $parameters, $files, $cookies, $server,
    /// $content)`: each scalar of `parameters`, at any depth, becomes a
    /// string.
    #[must_use]
    pub fn new(
        uri: &str,
        method: &str,
        parameters: PhpArray,
        files: PhpArray,
        cookies: PhpArray,
        server: PhpArray,
        content: Option<PhpString>,
    ) -> Self {
        Self {
            uri: uri.to_owned(),
            method: method.to_owned(),
            parameters: strings(parameters),
            files,
            cookies,
            server,
            content,
        }
    }

    /// `new Request($uri, $method)`.
    #[must_use]
    pub fn get(uri: &str, method: &str) -> Self {
        Self::new(
            uri,
            method,
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
            None,
        )
    }

    /// `getUri()`.
    #[must_use]
    pub fn get_uri(&self) -> &str {
        &self.uri
    }

    /// `getMethod()`.
    #[must_use]
    pub fn get_method(&self) -> &str {
        &self.method
    }

    /// `getParameters()`.
    #[must_use]
    pub fn get_parameters(&self) -> &PhpArray {
        &self.parameters
    }

    /// `getFiles()`.
    #[must_use]
    pub fn get_files(&self) -> &PhpArray {
        &self.files
    }

    /// `getCookies()`.
    #[must_use]
    pub fn get_cookies(&self) -> &PhpArray {
        &self.cookies
    }

    /// `getServer()`.
    #[must_use]
    pub fn get_server(&self) -> &PhpArray {
        &self.server
    }

    /// `getContent()`.
    #[must_use]
    pub fn get_content(&self) -> Option<&PhpString> {
        self.content.as_ref()
    }

    /// `serialize($request)`, as far as two requests compare: the same
    /// bytes for requests PHP serializes the same.
    #[must_use]
    pub fn serialize(&self) -> PhpString {
        let mut fields = PhpArray::new();
        fields.insert("uri", Value::String(self.uri.as_str().into()));
        fields.insert("method", Value::String(self.method.as_str().into()));
        fields.insert("parameters", Value::Array(self.parameters.clone()));
        fields.insert("files", Value::Array(self.files.clone()));
        fields.insert("cookies", Value::Array(self.cookies.clone()));
        fields.insert("server", Value::Array(self.server.clone()));
        fields.insert(
            "content",
            self.content.clone().map_or(Value::Null, Value::String),
        );
        php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(fields))
    }
}

/// `array_walk_recursive($parameters, fn (&$value) => $value = (string) $value)`.
fn strings(mut parameters: PhpArray) -> PhpArray {
    let keys: Vec<Key> = parameters.keys().cloned().collect();
    for key in keys {
        if let Some(value) = parameters.get_mut(&key) {
            *value = match std::mem::take(value) {
                Value::Array(nested) => Value::Array(strings(nested)),
                other => Value::String(
                    php2rs_compatibility_tools::value::ops::to_string(&other).unwrap_or_default(),
                ),
            };
        }
    }
    parameters
}
