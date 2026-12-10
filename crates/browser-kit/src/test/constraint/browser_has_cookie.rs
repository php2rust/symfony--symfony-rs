//! Port of Symfony\Component\BrowserKit\Test\Constraint\BrowserHasCookie.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Test/Constraint/BrowserHasCookie.php

use super::{Browser, Constraint, cookie_description};

/// `BrowserHasCookie`.
#[derive(Debug, Clone)]
pub struct BrowserHasCookie {
    name: String,
    path: String,
    domain: Option<String>,
}

impl BrowserHasCookie {
    /// `new BrowserHasCookie($name, $path, $domain)`.
    #[must_use]
    pub fn new(name: &str, path: &str, domain: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            path: path.to_owned(),
            domain: domain.map(str::to_owned),
        }
    }
}

impl Constraint for BrowserHasCookie {
    fn to_string(&self) -> String {
        cookie_description(&self.name, &self.path, self.domain.as_deref())
    }

    fn matches(&self, browser: &mut dyn Browser) -> bool {
        browser
            .cookie_jar()
            .get(&self.name, &self.path, self.domain.as_deref())
            .is_some()
    }

    fn failure_description(&self) -> String {
        format!("the Browser {}", self.to_string())
    }
}
