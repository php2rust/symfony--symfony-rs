//! The URL and the parameters of the logout and impersonation links, which
//! `LogoutUrlGenerator` and `ImpersonateUrlGenerator` build alike.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::url::{http_build_query, urldecode};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// The array `getLogoutForm()`, `generateImpersonationForm()` and
/// `generateExitForm()` give: the action and the hidden fields of a form.
#[derive(Debug, Clone, PartialEq)]
pub struct UrlForm {
    /// `action`.
    pub action: PhpString,
    /// `fields`: the hidden fields.
    pub fields: PhpArray,
    /// `csrf_field`: the name of the field that contains the CSRF token. A
    /// template can use it to mark this field for client-side scripts.
    pub csrf_field: Option<PhpString>,
}

impl UrlForm {
    /// The PHP array.
    pub fn to_array(&self) -> PhpArray {
        let mut form = PhpArray::new();
        form.insert("action", Value::String(self.action.clone()));
        form.insert("fields", Value::Array(self.fields.clone()));
        form.insert(
            "csrf_field",
            self.csrf_field.clone().map_or(Value::Null, Value::String),
        );
        form
    }
}

/// What `buildParts()` gives.
#[derive(Default)]
pub(crate) struct UrlParts {
    pub(crate) url: PhpString,
    pub(crate) parameters: PhpArray,
    pub(crate) csrf_parameter: Option<PhpString>,
}

impl UrlParts {
    /// `[...self::splitQuery($url), $csrfParameter]`.
    pub(crate) fn split(url: &PhpString, csrf_parameter: Option<PhpString>) -> Self {
        let (url, query) = split_once(url.as_bytes(), b'?');
        let mut parameters = PhpArray::new();
        // parse_str() cannot be used here as it turns dots and spaces in
        // parameter names into underscores
        if !query.is_empty() {
            for pair in query.split(|&b| b == b'&') {
                let (name, value) = split_once(pair, b'=');
                parameters.insert(
                    Key::from_bytes(&urldecode(name)),
                    Value::string(urldecode(value)),
                );
            }
        }

        Self {
            url: PhpString::from(url),
            parameters,
            csrf_parameter,
        }
    }

    /// The URL with the parameters as its query.
    pub(crate) fn into_url(self) -> PhpString {
        if self.parameters.is_empty() {
            return self.url;
        }

        let mut url = self.url.as_bytes().to_vec();
        url.push(if url.contains(&b'?') { b'&' } else { b'?' });
        url.extend(http_build_query(&self.parameters, b"&").unwrap_or_default());
        PhpString::from(url)
    }

    /// The form with the parameters as its fields.
    pub(crate) fn into_form(self) -> UrlForm {
        let csrf_field = self.csrf_parameter.filter(|name| {
            self.parameters
                .get(&Key::from_bytes(name.as_bytes()))
                .is_some()
        });
        UrlForm {
            action: self.url,
            fields: self.parameters,
            csrf_field,
        }
    }
}

/// `explode($separator, $text, 2) + ['', '']`.
fn split_once(text: &[u8], separator: u8) -> (&[u8], &[u8]) {
    text.iter()
        .position(|&b| b == separator)
        .map_or((text, &[]), |i| (&text[..i], &text[i + 1..]))
}
