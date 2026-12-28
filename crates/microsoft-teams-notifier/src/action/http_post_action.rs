//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Action\HttpPostAction.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/HttpPostAction.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::action::element::Header;
use crate::action::{ActionCardCompatibleActionInterface, ActionInterface};
use crate::append;

/// `final class HttpPostAction implements ActionCardCompatibleActionInterface`.
#[derive(Debug, Clone)]
pub struct HttpPostAction {
    options: PhpArray,
}

impl Default for HttpPostAction {
    fn default() -> Self {
        Self {
            options: PhpArray::from_iter([("@type", Value::from("HttpPOST"))]),
        }
    }
}

impl HttpPostAction {
    /// `new HttpPostAction()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `name($name)`.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.options.insert("name", Value::from(name));
        self
    }

    /// `target($url)`.
    #[must_use]
    pub fn target(mut self, url: &str) -> Self {
        self.options.insert("target", Value::from(url));
        self
    }

    /// `header($header)`.
    #[must_use]
    pub fn header(mut self, header: &Header) -> Self {
        append(
            &mut self.options,
            "headers",
            Value::Array(header.to_array()),
        );
        self
    }

    /// `body($body)`.
    #[must_use]
    pub fn body(mut self, body: &str) -> Self {
        self.options.insert("body", Value::from(body));
        self
    }

    /// `bodyContentType($contentType)`.
    #[must_use]
    pub fn body_content_type(mut self, content_type: &str) -> Self {
        self.options
            .insert("bodyContentType", Value::from(content_type));
        self
    }
}

impl ActionInterface for HttpPostAction {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}

impl ActionCardCompatibleActionInterface for HttpPostAction {}
