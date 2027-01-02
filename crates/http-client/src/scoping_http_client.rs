//! Port of Symfony\Component\HttpClient\ScopingHttpClient.php: default
//! options chosen by the requested URL.
//!
//! PHP's `$defaultOptionsByRegexp` is an ordered array; here it is a list
//! of `(regexp, options)` pairs in that order. A regexp is matched as PHP
//! does, wrapped in `{...}A` (anchored at the start).
//!
//! Upstream: symfony/http-client ScopingHttpClient.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};
use crate::http_client_trait::{self, HttpClientTrait, UrlParts, merge_default_query, query_of};

const CLASS: &str = "Symfony\\Component\\HttpClient\\ScopingHttpClient";

/// `ScopingHttpClient`.
#[derive(Debug, Clone)]
pub struct ScopingHttpClient<C> {
    client: C,
    configured_options: PhpArray,
    default_options_by_regexp: Vec<(String, PhpArray)>,
    default_regexp: Option<String>,
    /// The base URIs of `for_base_uris()`.
    base_uris: Vec<String>,
    trait_: HttpClientTrait,
}

impl<C: HttpClientInterface> ScopingHttpClient<C> {
    /// `new ScopingHttpClient($client, $defaultOptionsByRegexp,
    /// $defaultRegexp)`. A regexp should end with a `/`, for example
    /// `https://api\.github\.com/`, so that it doesn't match other hosts.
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
            configured_options: PhpArray::new(),
            default_options_by_regexp,
            default_regexp,
            base_uris: Vec::new(),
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
            base_uri_regexp(base_uri)?
        };

        default_options.insert("base_uri", Value::from(base_uri));

        Self::new(
            client,
            vec![(regexp.clone(), default_options)],
            Some(regexp),
        )
    }

    /// `ScopingHttpClient::forBaseUris($client, $baseUris, $defaultOptions,
    /// $regexp)`: a client scoped to several base URIs, the first one being
    /// the default. The scope matches all of them, so the options keep
    /// applying whichever one a request is resolved against, for instance
    /// when `RetryableHttpClient` rotates them.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for no base URI, or for one that does
    /// not parse or resolve.
    pub fn for_base_uris(
        client: C,
        base_uris: &[&str],
        mut default_options: PhpArray,
        regexp: Option<String>,
    ) -> Result<Self> {
        let Some(base_uri) = base_uris.first() else {
            return Err(Exception::invalid_argument(
                "At least one base URI must be provided.",
            ));
        };

        let regexp = match regexp {
            Some(regexp) => regexp,
            None => base_uris
                .iter()
                .map(|base_uri| base_uri_regexp(base_uri))
                .collect::<Result<Vec<_>>>()?
                .join("|"),
        };

        default_options.insert("base_uri", Value::from(*base_uri));

        let mut client = Self::new(
            client,
            vec![(regexp.clone(), default_options)],
            Some(regexp),
        )?;
        client.base_uris = base_uris.iter().map(|&uri| uri.to_owned()).collect();

        Ok(client)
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

/// `preg_quote(self::removeUserinfo(implode('',
/// self::resolveUrl(self::parseUrl('.'), self::parseUrl($baseUri)))))`.
fn base_uri_regexp(base_uri: &str) -> Result<String> {
    let none = PhpArray::new();
    let dot = http_client_trait::parse_url(b".", &none, None)?;
    let base = http_client_trait::parse_url(base_uri.as_bytes(), &none, None)?;
    let resolved = http_client_trait::resolve_url(dot, Some(&base), &none)?;
    Ok(
        String::from_utf8_lossy(&php2rs_compatibility_tools::regex::preg_quote(
            &remove_userinfo(&resolved.implode()),
            None,
        ))
        .into_owned(),
    )
}

fn get<'a>(options: &'a PhpArray, name: &str) -> Option<&'a Value> {
    options.get(&Key::from(name))
}

/// The parts of a URL that say which server it is on.
fn origin(url: &UrlParts) -> Vec<u8> {
    [
        url.scheme.as_deref().unwrap_or_default(),
        url.authority.as_deref().unwrap_or_default(),
    ]
    .concat()
}

/// `removeUserinfo($url)`: `preg_replace('{^([^:/?#]++://)[^/?#]*@}', '$1',
/// $url)`.
fn remove_userinfo(url: &[u8]) -> Vec<u8> {
    let Some(scheme) = url
        .iter()
        .position(|b| b":/?#".contains(b))
        .filter(|&i| 0 < i && url[i..].starts_with(b"://"))
    else {
        return url.to_vec();
    };
    let (scheme, rest) = url.split_at(scheme + 3);
    let end = rest
        .iter()
        .position(|b| b"/?#".contains(b))
        .unwrap_or(rest.len());
    match rest[..end].iter().rposition(|&b| b == b'@') {
        Some(at) => [scheme, &rest[at + 1..]].concat(),
        None => url.to_vec(),
    }
}

/// `$options['headers'] += array_filter($options['normalized_headers'],
/// static fn ($h) => !$h)`: headers given as empty keep removing the ones
/// they stand for.
fn keep_removed_headers(options: &mut PhpArray) {
    let Some(Value::Array(normalized)) = get(options, "normalized_headers") else {
        return;
    };
    let removed: PhpArray = normalized
        .iter()
        .filter(|(_, lines)| !lines.is_truthy())
        .map(|(name, lines)| (name.clone(), lines.clone()))
        .collect();
    if let Some(Value::Array(headers)) = options.get_mut(&Key::from("headers")) {
        headers.union(&removed);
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
    fn class_name(&self) -> &str {
        CLASS
    }

    fn reset(&self) {
        self.client.reset();
    }

    fn shutdown(&self) {
        self.client.shutdown();
    }

    fn request(&self, method: &str, url: &[u8], mut options: PhpArray) -> Result<Response> {
        if !self.configured_options.is_empty() {
            // The options given to withOptions() are defaults too, but they take precedence over the ones of the scopes
            options = self
                .trait_
                .merge_default_options(options, &self.configured_options, true)?;
            keep_removed_headers(&mut options);
        }
        let configured_query = query_of(&self.configured_options);

        let scope_base_uri = get(&options, "base_uri")
            .filter(|base| {
                self.base_uris
                    .iter()
                    .any(|uri| base.identical(&Value::from(uri.as_str())))
            })
            .cloned();
        if scope_base_uri.is_some() {
            // like the default base URI, the other ones of the scope come with its query and its options
            options.remove(&Key::from("base_uri"));
        }

        let mut caught = false;
        let parsed_url = http_client_trait::parse_url(url, &query_of(&options), None)?;

        let mut base = parse_base_uri(&options)?;
        let mut resolved = base.is_some();

        let url = match http_client_trait::resolve_url(
            parsed_url.clone(),
            base_of(&options, base.as_ref()).as_ref(),
            &configured_query,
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

                let request_options = options.clone();
                let mut default_options = self.default_options(default_regexp);
                if let Some(base_uri) = scope_base_uri {
                    default_options.insert("base_uri", base_uri);
                }
                options = self
                    .trait_
                    .merge_default_options(options, &default_options, true)?;
                if let Some(parsed) = parse_base_uri(&options)? {
                    base = Some(parsed);
                    resolved = true;
                }
                let base = base_of(&options, base.as_ref());
                let url = http_client_trait::resolve_url(
                    parsed_url,
                    base.as_ref(),
                    &merge_default_query(&configured_query, &query_of(&default_options))?,
                )?
                .implode();

                // A network-path reference can point outside of the base URI's authority: the options of the default scope must not follow it
                let resolved_url = http_client_trait::parse_url(&url, &PhpArray::new(), None)?;
                if origin(&resolved_url) != base.map_or_default(|base| origin(&base)) {
                    options = request_options;
                    caught = false;
                }
                url
            }
        };

        if resolved {
            options.remove(&Key::from("base_uri"));
        }

        for (regexp, default_options) in &self.default_options_by_regexp {
            let pattern = format!("{{{regexp}}}A");
            let matched = Pcre::new(pattern.as_bytes())
                .ok()
                .and_then(|re| re.is_match(&remove_userinfo(&url)).ok())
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

    fn with_options(&self, mut options: PhpArray) -> Result<Self> {
        let client = self.client.with_options(options.clone())?;
        let mut configured_options = self.configured_options.clone();

        // A base URI that is not a string replaces the previous one, but only the decorated client can use it, e.g. RetryableHttpClient
        let base_uri = Key::from("base_uri");
        if options
            .get(&base_uri)
            .is_some_and(|base| !matches!(base, Value::String(_)))
        {
            options.remove(&base_uri);
            configured_options.remove(&base_uri);
        }

        if !options.is_empty() {
            // The options of the scopes are passed as options of the requests, so they would take precedence over these ones in the decorated client
            options = self
                .trait_
                .with_options(options, &configured_options, true)?;
            keep_removed_headers(&mut options);
            options.remove(&Key::from("normalized_headers"));
            configured_options = options;
        }

        Ok(Self {
            client,
            configured_options,
            default_options_by_regexp: self.default_options_by_regexp.clone(),
            default_regexp: self.default_regexp.clone(),
            base_uris: self.base_uris.clone(),
            trait_: self.trait_.clone(),
        })
    }
}
