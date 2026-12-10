//! Port of Symfony\Component\BrowserKit\Test\Constraint\BrowserCookieValueSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Test/Constraint/BrowserCookieValueSame.php

use super::{Browser, Constraint, cookie_description};

/// `BrowserCookieValueSame`.
#[derive(Debug, Clone)]
pub struct BrowserCookieValueSame {
    name: String,
    value: String,
    raw: bool,
    path: String,
    domain: Option<String>,
}

impl BrowserCookieValueSame {
    /// `new BrowserCookieValueSame($name, $value, $raw, $path, $domain)`.
    #[must_use]
    pub fn new(name: &str, value: &str, raw: bool, path: &str, domain: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            value: value.to_owned(),
            raw,
            path: path.to_owned(),
            domain: domain.map(str::to_owned),
        }
    }
}

impl Constraint for BrowserCookieValueSame {
    fn to_string(&self) -> String {
        format!(
            "{} with {}value \"{}\"",
            cookie_description(&self.name, &self.path, self.domain.as_deref()),
            if self.raw { "raw " } else { "" },
            self.value
        )
    }

    fn matches(&self, browser: &mut dyn Browser) -> bool {
        let Some(cookie) = browser
            .cookie_jar()
            .get(&self.name, &self.path, self.domain.as_deref())
        else {
            return false;
        };
        if self.raw {
            self.value == cookie.get_raw_value()
        } else {
            *cookie.get_value() == self.value.as_str()
        }
    }

    fn failure_description(&self) -> String {
        format!("the Browser {}", self.to_string())
    }
}
