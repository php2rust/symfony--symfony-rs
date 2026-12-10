//! Port of Symfony\Component\HttpClient\ScopingHttpClient.php: default
//! options chosen by the requested URL.
//!
//! PHP's `$defaultOptionsByRegexp` is an ordered array; here it is a list
//! of `(regexp, options)` pairs in that order. A regexp is matched as PHP
//! does, wrapped in `{...}A` (anchored at the start).
//!
//! Upstream: symfony/http-client ScopingHttpClient.php

use php_pcre::Pcre;
use php_value::{Key, PhpArray, Value};

use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};
use crate::http_client_trait::{self, HttpClientTrait, UrlParts};

const CLASS: &str = "Symfony\\Component\\HttpClient\\ScopingHttpClient";

/// `ScopingHttpClient`.
#[derive(Debug, Clone)]
pub struct ScopingHttpClient<C> {
    client: C,
    default_options_by_regexp: Vec<(String, PhpArray)>,
    default_regexp: Option<String>,
    trait_: HttpClientTrait,
}

impl<C: HttpClientInterface> ScopingHttpClient<C> {
    /// `new ScopingHttpClient($client, $defaultOptionsByRegexp,
    /// $defaultRegexp)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when no options are mapped to
    /// `default_regexp`.
    pub fn new(
        client: C,
        default_options_by_regexp: Vec<(String, PhpArray)>,
        default_regexp: Option<String>,
    ) -> Result<Self> {
        if let Some(regexp) = &default_regexp
            && !default_options_by_regexp.iter().any(|(r, _)| r == regexp)
        {
            return Err(Exception::invalid_argument(format!(
                "No options are mapped to the provided \"{regexp}\" default regexp."
            )));
        }
        Ok(Self {
            client,
            default_options_by_regexp,
            default_regexp,
            trait_: HttpClientTrait::new(CLASS),
        })
    }

    /// `ScopingHttpClient::forBaseUri($client, $baseUri, $defaultOptions,
    /// $regexp)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a base URI that does not parse or
    /// resolve.
    pub fn for_base_uri(
        client: C,
        base_uri: &str,
        mut default_options: PhpArray,
        regexp: Option<String>,
    ) -> Result<Self> {
        let regexp = if let Some(regexp) = regexp {
            regexp
        } else {
            let none = PhpArray::new();
            let dot = http_client_trait::parse_url(b".", &none, None)?;
            let base = http_client_trait::parse_url(base_uri.as_bytes(), &none, None)?;
            let resolved = http_client_trait::resolve_url(dot, Some(&base), &none)?;
            String::from_utf8_lossy(&php_pcre::preg_quote(&resolved.implode(), None)).into_owned()
        };

        default_options.insert("base_uri", Value::from(base_uri));

        Self::new(
            client,
            vec![(regexp.clone(), default_options)],
            Some(regexp),
        )
    }

    /// The wrapped client; `reset()` resets it when it has a `reset()`.
    pub const fn client(&self) -> &C {
        &self.client
    }

    fn default_options(&self, regexp: &str) -> PhpArray {
        self.default_options_by_regexp
            .iter()
            .find(|(r, _)| r == regexp)
            .map_or_else(PhpArray::new, |(_, options)| options.clone())
    }
}

fn get<'a>(options: &'a PhpArray, name: &str) -> Option<&'a Value> {
    options.get(&Key::from(name))
}

fn query_of(options: &PhpArray) -> PhpArray {
    match get(options, "query") {
        Some(Value::Array(query)) => query.clone(),
        _ => PhpArray::new(),
    }
}

/// `if (is_string($options['base_uri'] ?? null)) { $options['base_uri'] =
/// self::parseUrl($options['base_uri']); }`: the parsed base URI, when it
/// was a string.
fn parse_base_uri(options: &PhpArray) -> Result<Option<UrlParts>> {
    match get(options, "base_uri") {
        Some(Value::String(base)) => Ok(Some(http_client_trait::parse_url(
            base.as_bytes(),
            &PhpArray::new(),
            None,
        )?)),
        _ => Ok(None),
    }
}

/// `$options['base_uri'] ?? null` once parsed: a string parsed now, or the
/// parts array a caller gave.
fn base_of(options: &PhpArray, parsed: Option<&UrlParts>) -> Option<UrlParts> {
    parsed.cloned().or_else(|| match get(options, "base_uri") {
        Some(Value::Array(parts)) => Some(UrlParts::from_array(parts)),
        _ => None,
    })
}

impl<C: HttpClientInterface> HttpClientInterface for ScopingHttpClient<C> {
    fn reset(&self) {
        self.client.reset();
    }

    fn request(&self, method: &str, url: &[u8], mut options: PhpArray) -> Result<Response> {
        let mut caught = false;
        let parsed_url = http_client_trait::parse_url(url, &query_of(&options), None)?;

        let mut base = parse_base_uri(&options)?;
        let mut resolved = base.is_some();

        let url = match http_client_trait::resolve_url(
            parsed_url.clone(),
            base_of(&options, base.as_ref()).as_ref(),
            &PhpArray::new(),
        ) {
            Ok(url) => url.implode(),
            Err(e) => {
                let Some(default_regexp) = &self.default_regexp else {
                    return Err(e);
                };
                if !e.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException") {
                    return Err(e);
                }
                caught = true;

                let default_options = self.default_options(default_regexp);
                options = self
                    .trait_
                    .merge_default_options(options, &default_options, true)?;
                if let Some(parsed) = parse_base_uri(&options)? {
                    base = Some(parsed);
                    resolved = true;
                }
                http_client_trait::resolve_url(
                    parsed_url,
                    base_of(&options, base.as_ref()).as_ref(),
                    &query_of(&default_options),
                )?
                .implode()
            }
        };

        if resolved {
            options.remove(&Key::from("base_uri"));
        }

        for (regexp, default_options) in &self.default_options_by_regexp {
            let pattern = format!("{{{regexp}}}A");
            let matched = Pcre::new(pattern.as_bytes())
                .ok()
                .and_then(|re| re.is_match(&url).ok())
                .unwrap_or(false);
            if matched {
                if !caught || Some(regexp) != self.default_regexp.as_ref() {
                    options = self
                        .trait_
                        .merge_default_options(options, default_options, true)?;
                }
                break;
            }
        }

        self.client.request(method, &url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.client.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            client: self.client.with_options(options)?,
            default_options_by_regexp: self.default_options_by_regexp.clone(),
            default_regexp: self.default_regexp.clone(),
            trait_: self.trait_.clone(),
        })
    }
}
