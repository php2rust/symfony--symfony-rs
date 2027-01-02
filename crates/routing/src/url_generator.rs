//! Port of Symfony\Component\Routing\Generator\UrlGenerator.php, with
//! UrlGeneratorInterface.php and ConfigurableRequirementsInterface.php:
//! URLs and paths for the routes of a [`RouteCollection`], from the
//! parameters given, the [`RequestContext`] and the route defaults.
//!
//! Parameters are PHP values ([`PhpArray`]), as upstream takes them: they
//! are compared with defaults by `==` ([`loose_equals`]), cast to strings
//! by PHP's rules, and objects among the query parameters are turned into
//! arrays of their public properties or their `__toString()`. The
//! requirement check anchors the whole requirement
//! (`#^(?:requirement)$#sD`), the fix for GHSA-72xp-p242-47p9, after
//! removing look-around groups.
//!
//! A route is compiled for each call unless it was compiled in the
//! collection beforehand (`RouteCollection::get_mut(..)?.compile()`);
//! requirement patterns are compiled once per generator. The logger
//! receives context values as strings. `$decodedChars` is upstream's
//! fixed table; a subclass changing it is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Generator/UrlGenerator.php Generator/UrlGeneratorInterface.php Generator/ConfigurableRequirementsInterface.php

use std::collections::HashMap;
use std::net::Ipv6Addr;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::numeric::float_to_string;
use php2rs_compatibility_tools::value::url::{QueryEncoding, http_build_query_with, rawurlencode};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_log::{ContextValue, LoggerInterface};

use crate::exception::{Class, Error, concat};
use crate::php::{get, isset, key_bytes, string_argument, truthy};
use crate::request_context::RequestContext;
use crate::route::Route;
use crate::route_collection::RouteCollection;

/// `UrlGeneratorInterface`'s reference types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReferenceType {
    /// `ABSOLUTE_URL` (0): `http://example.com/dir/file`.
    AbsoluteUrl,
    /// `ABSOLUTE_PATH` (1, the default): `/dir/file`.
    #[default]
    AbsolutePath,
    /// `RELATIVE_PATH` (2): `../parent-file`, from the context's path.
    RelativePath,
    /// `NETWORK_PATH` (3): `//example.com/dir/file`.
    NetworkPath,
}

impl ReferenceType {
    /// The interface constant's value.
    pub const fn value(self) -> i64 {
        match self {
            Self::AbsoluteUrl => 0,
            Self::AbsolutePath => 1,
            Self::RelativePath => 2,
            Self::NetworkPath => 3,
        }
    }
}

/// `UrlGeneratorInterface`.
pub trait UrlGeneratorInterface {
    /// `generate($name, $parameters, $referenceType)`. Parameters that
    /// are not route variables become the query string; `_fragment` is the
    /// fragment and `_query` an array of query parameters.
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, Error>;

    /// `setContext()`.
    fn set_context(&mut self, context: RequestContext);

    /// `getContext()`.
    fn context(&self) -> &RequestContext;
}

/// `ConfigurableRequirementsInterface`: `Some(true)` throws for a
/// parameter that does not match its requirement, `Some(false)` logs it
/// and generates `''`, `None` does not check requirements.
pub trait ConfigurableRequirementsInterface {
    /// `setStrictRequirements()`.
    fn set_strict_requirements(&mut self, enabled: Option<bool>);

    /// `isStrictRequirements()`.
    fn is_strict_requirements(&self) -> Option<bool>;
}

/// `UrlGenerator::QUERY_FRAGMENT_DECODED`.
const QUERY_FRAGMENT_DECODED: [(&[u8], &[u8]); 9] = [
    // RFC 3986 explicitly allows those in the query/fragment to reference other URIs unencoded
    (b"%2F", b"/"),
    (b"%252F", b"%2F"),
    (b"%3F", b"?"),
    // reserved chars that have no special meaning for HTTP URIs in a query or fragment
    // this excludes esp. "&", "=" and also "+" because PHP would treat it as a space (form-encoded)
    (b"%40", b"@"),
    (b"%3A", b":"),
    (b"%21", b"!"),
    (b"%3B", b";"),
    (b"%2C", b","),
    (b"%2A", b"*"),
];

/// `UrlGenerator::$decodedChars`: the characters (besides alphanumeric
/// ones) left unencoded in the path.
const DECODED_CHARS: [(&[u8], &[u8]); 11] = [
    // the slash can be used to designate a hierarchical structure
    (b"%2F", b"/"),
    (b"%252F", b"%2F"),
    // general delimiters with special meaning in the authority component only
    (b"%40", b"@"),
    (b"%3A", b":"),
    // sub-delimiters without predefined meaning
    (b"%3B", b";"),
    (b"%2C", b","),
    (b"%3D", b"="),
    (b"%2B", b"+"),
    (b"%21", b"!"),
    (b"%2A", b"*"),
    (b"%7C", b"|"),
];

const DOT_SEGMENTS_MESSAGE: &[u8] = b"Parameter \"{parameter}\" for route \"{route}\" must not add \".\" or \"..\" segments to the path (\"{given}\" given) to generate a corresponding URL.";
const HOST_MESSAGE: &[u8] = b"Parameter \"{parameter}\" for route \"{route}\" must not contain characters that are forbidden in a host (\"{given}\" given) to generate a corresponding URL.";
const MESSAGE: &[u8] = b"Parameter \"{parameter}\" for route \"{route}\" must match \"{expected}\" (\"{given}\" given) to generate a corresponding URL.";

const NOT_A_STRING_MESSAGE: &[u8] = b"Parameter \"{parameter}\" for route \"{route}\" must be a string (\"{given}\" given) to generate a corresponding URL.";

type Compiled = Result<Arc<Pcre>, PcreError>;

/// `UrlGenerator`.
pub struct UrlGenerator {
    routes: RouteCollection,
    context: RequestContext,
    logger: Option<Arc<dyn LoggerInterface>>,
    default_locale: Option<PhpString>,
    strict_requirements: Option<bool>,
    decoded_chars: &'static [(&'static [u8], &'static [u8])],
    patterns: Mutex<HashMap<Vec<u8>, Compiled>>,
}

impl std::fmt::Debug for UrlGenerator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UrlGenerator")
            .field("routes", &self.routes)
            .field("context", &self.context)
            .field("default_locale", &self.default_locale)
            .field("strict_requirements", &self.strict_requirements)
            .finish_non_exhaustive()
    }
}

/// A token's `$token[$i]`.
fn item(token: &Value, i: i64) -> Option<&Value> {
    token.as_array().and_then(|t| t.get(&Key::Int(i)))
}

/// `$token[$i]` as a string, `''` for null (as concatenation reads it).
fn item_bytes(token: &Value, i: i64) -> Result<PhpString, Error> {
    cast(item(token, i).unwrap_or(&Value::Null))
}

/// `(string) $value`: an array is `"Array"` (PHP warns), an object
/// without `__toString()` an `\Error`.
pub(crate) fn cast(value: &Value) -> Result<PhpString, Error> {
    match value {
        Value::Array(_) => Ok(PhpString::from("Array")),
        Value::Object(o) => o.to_php_string().ok_or_else(|| {
            Error::new(
                Class::PhpError,
                format!(
                    "Object of class {} could not be converted to string",
                    o.class()
                ),
            )
        }),
        Value::Float(f) => Ok(PhpString::from(float_to_string(*f))),
        other => Ok(other.to_php_string().unwrap_or_default()),
    }
}

/// A `string` argument of a PHP function: null is `''` (PHP deprecates
/// it), arrays and objects without `__toString()` a `\TypeError`.
fn argument(
    value: &Value,
    function: &str,
    position: usize,
    name: &str,
) -> Result<PhpString, Error> {
    match value {
        Value::Null => Ok(PhpString::default()),
        other => string_argument(other, function, position, name),
    }
}

/// `strtr($subject, $pairs)`: at each position the longest key that
/// matches is replaced, and replacements are not scanned again.
fn strtr(subject: &[u8], pairs: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        let found = pairs
            .iter()
            .filter(|(from, _)| subject[i..].starts_with(from))
            .max_by_key(|(from, _)| from.len());
        if let Some((from, to)) = found {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// The end of a look-around group's body starting at `i`:
/// `(?:[^()\\]+|\\.|\((?1)\))*`, whose alternatives start with different
/// bytes, so it reads without backtracking.
fn group_body(s: &[u8], mut i: usize) -> usize {
    loop {
        match s.get(i) {
            Some(b'(') => match nested_group(s, i) {
                Some(end) => i = end,
                None => return i,
            },
            Some(b')') | None => return i,
            Some(b'\\') => match s.get(i + 1) {
                Some(&c) if c != b'\n' => i += 2,
                _ => return i,
            },
            Some(_) => i += 1,
        }
    }
}

/// `\((?1)\)` at `i`: the end after its `)`.
fn nested_group(s: &[u8], i: usize) -> Option<usize> {
    let end = group_body(s, i + 1);
    (s.get(end) == Some(&b')')).then_some(end + 1)
}

/// `preg_replace('/\(\?(?:=|<=|!|<!)((?:[^()\\\\]+|\\\\.|\((?1)\))*)\)/', '',
/// $requirement)`: removes look-ahead and look-behind groups.
///
/// An application's own generator that extends this one needs it too: the
/// pattern above is recursive, and the `preg_replace()` of the ports refuses
/// a recursion.
pub fn remove_look_arounds(requirement: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(requirement.len());
    let mut i = 0;
    while i < requirement.len() {
        let rest = &requirement[i..];
        let opener = [&b"(?="[..], b"(?<=", b"(?!", b"(?<!"]
            .into_iter()
            .find(|o| rest.starts_with(o));
        if let Some(opener) = opener {
            let end = group_body(requirement, i + opener.len());
            if requirement.get(end) == Some(&b')') {
                i = end + 1;
                continue;
            }
        }
        out.push(requirement[i]);
        i += 1;
    }
    out
}

/// `strstr($locale, '_', true)`.
fn before_underscore(locale: &[u8]) -> Option<&[u8]> {
    locale.iter().position(|&c| c == b'_').map(|i| &locale[..i])
}

/// `$prefix.$value.$suffix` for a URL being built from the end.
fn prepend(url: &mut Vec<u8>, parts: &[&[u8]]) {
    let mut start = parts.concat();
    start.append(url);
    *url = start;
}

impl UrlGenerator {
    /// `new UrlGenerator($routes, $context, $logger, $defaultLocale)`.
    pub fn new(
        routes: RouteCollection,
        context: RequestContext,
        logger: Option<Arc<dyn LoggerInterface>>,
        default_locale: Option<PhpString>,
    ) -> Self {
        Self {
            routes,
            context,
            logger,
            default_locale,
            strict_requirements: Some(true),
            decoded_chars: &DECODED_CHARS,
            patterns: Mutex::new(HashMap::new()),
        }
    }

    /// `$this->defaultLocale`.
    pub fn default_locale(&self) -> Option<&PhpString> {
        self.default_locale.as_ref()
    }

    /// `$this->decodedChars` of a subclass: the encoded characters that the
    /// path of a URL keeps, and what they become.
    pub fn set_decoded_chars(&mut self, decoded_chars: &'static [(&'static [u8], &'static [u8])]) {
        self.decoded_chars = decoded_chars;
    }

    /// The routes (upstream's protected `$routes`).
    pub fn routes(&self) -> &RouteCollection {
        &self.routes
    }

    /// The routes, to change or compile them.
    pub fn routes_mut(&mut self) -> &mut RouteCollection {
        &mut self.routes
    }

    /// `getContext()` for changing the context in place.
    pub fn context_mut(&mut self) -> &mut RequestContext {
        &mut self.context
    }

    fn pattern(&self, pattern: &[u8]) -> Compiled {
        let mut cache = match self.patterns.lock() {
            Ok(cache) => cache,
            Err(poisoned) => poisoned.into_inner(),
        };
        cache
            .entry(pattern.to_vec())
            .or_insert_with(|| Pcre::new(pattern).map(Arc::new))
            .clone()
    }

    /// `preg_match('#^(?:'.$stripped.')$#'.$modifiers.($utf8 ? 'u' : ''),
    /// $subject)`
    /// is 1. A pattern PHP cannot compile, or a failed match (`false`),
    /// is not a match, as `!preg_match(...)` reads it.
    fn requirement_matches(
        &self,
        token: &Value,
        subject: &[u8],
        modifiers: &[u8],
    ) -> Result<bool, Error> {
        let requirement = item_bytes(token, 2)?;
        let utf8 = item(token, 4).is_some_and(truthy);
        let pattern = concat(&[
            b"#^(?:",
            &remove_look_arounds(requirement.as_bytes()),
            b")$#",
            modifiers,
            if utf8 { b"u" } else { b"" },
        ]);
        match self.pattern(&pattern) {
            Ok(regex) => Ok(regex.is_match(subject).unwrap_or(false)),
            Err(PcreError::Compile(_)) => Ok(false),
            Err(e @ PcreError::Unsupported(_)) => Err(Error::new(Class::NotPorted, e.to_string())),
        }
    }

    /// What a parameter failing its requirement, or another check, does:
    /// throws when strict, else logs and makes `generate()` return `''`.
    fn invalid(
        &self,
        message: &[u8],
        name: &[u8],
        token: &Value,
        given: &Value,
    ) -> Result<(), Error> {
        let parameter = item_bytes(token, 3)?;
        let expected = item_bytes(token, 2)?;
        let given = cast(given)?;
        if self.strict_requirements == Some(true) {
            let message = strtr(
                message,
                &[
                    (b"{parameter}", parameter.as_bytes()),
                    (b"{route}", name),
                    (b"{expected}", expected.as_bytes()),
                    (b"{given}", given.as_bytes()),
                ],
            );
            return Err(Error::new(Class::InvalidParameter, message));
        }
        if let Some(logger) = &self.logger {
            let text = |b: &[u8]| ContextValue::String(String::from_utf8_lossy(b).into_owned());
            let mut context = vec![
                ("parameter".to_owned(), text(parameter.as_bytes())),
                ("route".to_owned(), text(name)),
            ];
            if message == MESSAGE {
                context.push(("expected".to_owned(), text(expected.as_bytes())));
            }
            context.push(("given".to_owned(), text(given.as_bytes())));
            logger.error(&String::from_utf8_lossy(message), context);
        }
        Ok(())
    }

    /// What a parameter of a placeholder that is no string does: as
    /// [`Self::invalid`].
    fn not_a_string(&self, parameter: &[u8], name: &[u8], value: &Value) -> Result<(), Error> {
        let given = value.debug_type();
        if self.strict_requirements == Some(true) {
            let message = strtr(
                NOT_A_STRING_MESSAGE,
                &[
                    (b"{parameter}", parameter),
                    (b"{route}", name),
                    (b"{given}", given.as_bytes()),
                ],
            );
            return Err(Error::new(Class::InvalidParameter, message));
        }
        if let Some(logger) = &self.logger {
            let text = |b: &[u8]| ContextValue::String(String::from_utf8_lossy(b).into_owned());
            let context = vec![
                ("parameter".to_owned(), text(parameter)),
                ("route".to_owned(), text(name)),
                ("given".to_owned(), text(given.as_bytes())),
            ];
            logger.error(&String::from_utf8_lossy(NOT_A_STRING_MESSAGE), context);
        }
        Ok(())
    }

    /// `doGenerate()`: `Ok('')` when a parameter fails its requirement and
    /// requirements are not strict.
    #[allow(clippy::too_many_arguments)]
    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    pub fn do_generate(
        &self,
        variables: &PhpArray,
        defaults: &PhpArray,
        _requirements: &PhpArray,
        tokens: &PhpArray,
        mut parameters: PhpArray,
        name: &[u8],
        mut reference_type: ReferenceType,
        host_tokens: &PhpArray,
        required_schemes: &PhpArray,
    ) -> Result<PhpString, Error> {
        let default_query = match get(defaults, b"_query") {
            None => PhpArray::new(),
            Some(Value::Array(query)) => query.clone(),
            Some(_) => {
                return Err(Error::new(
                    Class::InvalidParameter,
                    concat(&[
                        b"Default \"_query\" must be an array of query parameters for route \"",
                        name,
                        b"\".",
                    ]),
                ));
            }
        };

        let mut query_parameters = PhpArray::new();
        if isset(&parameters, b"_query") {
            match parameters.remove(&Key::from("_query")) {
                Some(Value::Array(query)) => query_parameters = query,
                _ => {
                    return Err(Error::new(
                        Class::InvalidParameter,
                        "Parameter \"_query\" must be an array of query parameters.",
                    ));
                }
            }
        }

        // array_flip($variables)
        let mut flipped = PhpArray::new();
        for (index, variable) in variables.iter() {
            if let Some(key) = Key::from_value(variable) {
                flipped.insert(key, index.to_value());
            }
        }
        let mut merged = defaults.clone();
        for source in [self.context.parameters(), &parameters] {
            for (key, value) in source.iter() {
                merged.insert(key.clone(), value.clone());
            }
        }

        // all params must be given
        let missing: Vec<Vec<u8>> = flipped
            .keys()
            .filter(|key| !merged.contains_key(key))
            .map(key_bytes)
            .collect();
        if !missing.is_empty() {
            return Err(Error::missing_mandatory_parameters(name, missing));
        }

        for (key, value) in merged.iter().filter(|(key, _)| flipped.contains_key(key)) {
            let is_string = match value {
                Value::Array(_) => false,
                Value::Object(object) => object.is_stringable(),
                _ => true,
            };
            if !is_string {
                self.not_a_string(&key_bytes(key), name, value)?;
                return Ok(PhpString::default());
            }
        }

        let parameter = |token: &Value| -> Result<(Key, Value), Error> {
            let key = Key::from_bytes(item_bytes(token, 3)?.as_bytes());
            let value = merged.get(&key).cloned().unwrap_or_default();
            Ok((key, value))
        };

        let mut url = Vec::new();
        let mut optional = true;
        for token in tokens.values() {
            let kind = item(token, 0).and_then(Value::as_string);
            if kind.is_some_and(|k| k.as_bytes() == b"variable") {
                let (key, value) = parameter(token)?;
                // variable is not important by default
                let important = item(token, 5).is_some_and(truthy);
                let differs = || -> Result<bool, Error> {
                    let Some(default) = defaults.get(&key) else {
                        return Ok(true);
                    };
                    Ok(!value.is_null() && cast(&value)? != cast(default)?)
                };
                if !optional || important || differs()? {
                    // "%2F" is kept as is in the generated path (see DECODED_CHARS) and the matcher decodes it to "/"
                    let decoded = decoded_value(&value, self.strict_requirements.is_some())?;

                    // check requirement (while ignoring look-around patterns)
                    if self.strict_requirements.is_some()
                        && !self.requirement_matches(token, &decoded, b"sD")?
                    {
                        self.invalid(MESSAGE, name, token, &value)?;
                        return Ok(PhpString::default());
                    }

                    // browsers resolve "." and ".." path segments even when they are percent-encoded
                    let separator = item_bytes(token, 1)?;
                    if makes_dot_segment(separator.as_bytes(), &decoded, &url) {
                        self.invalid(DOT_SEGMENTS_MESSAGE, name, token, &value)?;
                        return Ok(PhpString::default());
                    }
                    prepend(&mut url, &[separator.as_bytes(), cast(&value)?.as_bytes()]);
                    optional = false;
                }
            } else {
                // static text
                prepend(&mut url, &[item_bytes(token, 1)?.as_bytes()]);
                optional = false;
            }
        }

        if url.is_empty() {
            url = b"/".to_vec();
        }

        // the contexts base URL is already encoded (see Symfony\Component\HttpFoundation\Request)
        let mut url = strtr(&rawurlencode(&url), self.decoded_chars);

        // the path segments "." and ".." are interpreted as relative reference when resolving a URI
        // so they are encoded, as they are not used for this purpose here
        if url.array_windows().any(|w| w == b"/.") {
            url = url
                .split(|&c| c == b'/')
                .map(|segment| match segment {
                    b"." => &b"%2E"[..],
                    b".." => b"%2E%2E",
                    other => other,
                })
                .collect::<Vec<_>>()
                .join(&b'/');
        }

        let mut scheme_authority = Vec::new();
        let mut host = self.context.host().as_bytes().to_vec();
        let mut scheme = self.context.scheme().as_bytes().to_vec();

        if let Some((_, first)) = required_schemes.first() {
            let current = Value::string(scheme.as_slice());
            if !required_schemes.values().any(|s| s.identical(&current)) {
                reference_type = ReferenceType::AbsoluteUrl;
                scheme = cast(first)?.as_bytes().to_vec();
            }
        }

        if !host_tokens.is_empty() {
            let mut route_host = Vec::new();
            for token in host_tokens.values() {
                if item(token, 0)
                    .and_then(Value::as_string)
                    .is_some_and(|k| k.as_bytes() == b"variable")
                {
                    let (_, value) = parameter(token)?;
                    // check requirement (while ignoring look-around patterns)
                    let subject = argument(&value, "preg_match", 2, "subject")?;
                    if self.strict_requirements.is_some()
                        && !self.requirement_matches(token, subject.as_bytes(), b"i")?
                    {
                        self.invalid(MESSAGE, name, token, &value)?;
                        return Ok(PhpString::default());
                    }

                    // characters that are forbidden in a host, or that IDNA maps to ".", can change which host the URL points to
                    // only IPv6 literals like "[::1]" can contain some of them
                    if changes_host(subject.as_bytes()) && !is_ipv6_literal(subject.as_bytes()) {
                        self.invalid(HOST_MESSAGE, name, token, &value)?;
                        return Ok(PhpString::default());
                    }
                    prepend(
                        &mut route_host,
                        &[item_bytes(token, 1)?.as_bytes(), cast(&value)?.as_bytes()],
                    );
                } else {
                    prepend(&mut route_host, &[item_bytes(token, 1)?.as_bytes()]);
                }
            }

            if route_host != host {
                host = route_host;
                if reference_type != ReferenceType::AbsoluteUrl {
                    reference_type = ReferenceType::NetworkPath;
                }
            }
        }

        if matches!(
            reference_type,
            ReferenceType::AbsoluteUrl | ReferenceType::NetworkPath
        ) && (!host.is_empty() || !matches!(scheme.as_slice(), b"" | b"http" | b"https"))
        {
            let mut port = Vec::new();
            if scheme == b"http" && self.context.http_port() != 80 {
                port = format!(":{}", self.context.http_port()).into_bytes();
            } else if scheme == b"https" && self.context.https_port() != 443 {
                port = format!(":{}", self.context.https_port()).into_bytes();
            }

            scheme_authority = if reference_type == ReferenceType::NetworkPath || scheme.is_empty()
            {
                b"//".to_vec()
            } else {
                concat(&[&scheme, b"://"])
            };
            scheme_authority.extend_from_slice(&host);
            scheme_authority.extend_from_slice(&port);
        }

        let mut url = if reference_type == ReferenceType::RelativePath {
            Self::get_relative_path(self.context.path_info().as_bytes(), &url)
        } else {
            let url = concat(&[&scheme_authority, self.context.base_url().as_bytes(), &url]);
            // without scheme and host, a URL that starts with "//" would point to another host
            match url.strip_prefix(b"//") {
                Some(rest) if scheme_authority.is_empty() => concat(&[b"/%2F", rest]),
                _ => url,
            }
        };

        // add a query string if needed
        let fragment_key = Key::from("_fragment");
        let mut fragment = Value::Null;
        let mut extra = default_query;
        for (key, value) in parameters.iter() {
            if flipped.contains_key(key) {
                continue;
            }
            if let Some(default) = defaults.get(key)
                && is_same_value(value, default)?
            {
                continue;
            }
            if *key == fragment_key {
                fragment = value.clone();
            } else {
                extra.insert(key.clone(), value.clone());
            }
        }
        if fragment.is_null() {
            fragment = defaults.get(&fragment_key).cloned().unwrap_or_default();
        }
        if fragment.is_null() {
            fragment = Value::string("");
        }
        for (key, value) in query_parameters.iter() {
            extra.insert(key.clone(), value.clone());
        }
        let mut seen = Vec::new();
        let extra = cast_objects(&extra, &mut seen, name)?;

        if !extra.is_empty() {
            let query = http_build_query_with(&extra, b"&", QueryEncoding::Rfc3986)
                .ok_or_else(|| Error::new(Class::NotPorted, "an object in the query"))?;
            if !query.is_empty() {
                url.push(b'?');
                url.extend(strtr(&query, &QUERY_FRAGMENT_DECODED));
            }
        }

        // a `\Stringable` object is cast before the comparison with `''`
        let stringable = matches!(&fragment, Value::Object(o) if o.is_stringable());
        if stringable {
            fragment = Value::String(cast(&fragment)?);
        }
        if !fragment.identical(&Value::string("")) {
            let fragment = argument(&fragment, "rawurlencode", 1, "string")?;
            url.push(b'#');
            url.extend(strtr(
                &rawurlencode(fragment.as_bytes()),
                &QUERY_FRAGMENT_DECODED,
            ));
        }

        Ok(PhpString::from(url))
    }

    /// `getRelativePath($basePath, $targetPath)`: the target path as a
    /// reference relative to the base path. Only the paths (starting with
    /// a slash, without relative parts) are given.
    ///
    /// Given a base path of `/a/b/c/d`: `/a/b/c/d` is `''`, `/a/b/c/` is
    /// `./`, `/a/b/` is `../`, `/a/b/c/other` is `other` and `/a/x/y` is
    /// `../../x/y`.
    pub fn get_relative_path(base_path: &[u8], target_path: &[u8]) -> Vec<u8> {
        if base_path == target_path {
            return Vec::new();
        }

        let strip = |p: &'_ [u8]| -> Vec<u8> { p.strip_prefix(b"/").unwrap_or(p).to_vec() };
        let split = |p: Vec<u8>| -> Vec<Option<Vec<u8>>> {
            p.split(|&c| c == b'/').map(|s| Some(s.to_vec())).collect()
        };
        let mut source_dirs = split(strip(base_path));
        let mut target_dirs = split(strip(target_path));
        source_dirs.pop();
        let target_file = target_dirs.pop().flatten().unwrap_or_default();

        for i in 0..source_dirs.len() {
            match (&source_dirs[i], target_dirs.get(i)) {
                (Some(dir), Some(Some(target))) if dir == target => {
                    source_dirs[i] = None;
                    target_dirs[i] = None;
                }
                _ => break,
            }
        }

        let mut targets: Vec<Vec<u8>> = target_dirs.into_iter().flatten().collect();
        targets.push(target_file);
        let ups = source_dirs.iter().flatten().count();
        let mut path = b"../".repeat(ups);
        path.extend(targets.join(&b'/'));

        // A reference to the same base directory or an empty subdirectory must be prefixed with "./".
        // This also applies to a segment with a colon character (e.g., "file:colon") that cannot be used
        // as the first segment of a relative-path reference, as it would be mistaken for a scheme name
        // (see http://tools.ietf.org/html/rfc3986#section-4.2).
        // A leading backslash, space or control character needs the prefix too,
        // since browsers read a backslash as a slash and ignore leading spaces and control characters.
        let colon = path.iter().position(|&c| c == b':');
        let slash = path.iter().position(|&c| c == b'/');
        let colon_first = match (colon, slash) {
            (Some(c), Some(s)) => c < s,
            (Some(_), None) => true,
            (None, _) => false,
        };
        let needs_prefix = path
            .first()
            .is_none_or(|&c| c == b'/' || c == b'\\' || c <= b' ');
        if needs_prefix || colon_first {
            concat(&[b"./", &path])
        } else {
            path
        }
    }

    /// The route `generate()` uses for `$name` and `$locale`, with the name
    /// it has in the collection.
    fn find(&self, name: &[u8], parameters: &PhpArray) -> Result<Option<(&Route, Vec<u8>)>, Error> {
        let locale = requested_locale(&self.context, parameters, self.default_locale.as_ref());
        let mut route = None;
        if let Some(locale) = locale {
            for_each_locale(&locale, |text| {
                let localized = concat(&[name, b".", text]);
                let Some(found) = self.routes.get(&localized)? else {
                    return Ok(false);
                };
                let is = |default: &[u8], value: &[u8]| {
                    found
                        .default_value(default)
                        .is_some_and(|d| d.identical(&Value::string(value)))
                };
                if is(b"_canonical_route", name)
                    || self.routes.alias(&localized).is_some() && is(b"_locale", text)
                {
                    route = Some((found, localized));
                }
                Ok(route.is_some())
            })?;
        }

        match route {
            Some(route) => Ok(Some(route)),
            None => Ok(self.routes.get(name)?.map(|route| (route, name.to_vec()))),
        }
    }
}

/// `$parameters['_locale'] ?? $this->context->getParameter('_locale') ?:
/// $this->defaultLocale`.
pub(crate) fn requested_locale(
    context: &RequestContext,
    parameters: &PhpArray,
    default_locale: Option<&PhpString>,
) -> Option<Value> {
    get(parameters, b"_locale")
        .or_else(|| context.parameter(b"_locale").filter(|v| !v.is_null()))
        .filter(|v| truthy(v))
        .cloned()
        .or_else(|| default_locale.cloned().map(Value::String))
}

/// `do { if ($found($locale)) break; } while (false !== $locale =
/// strstr($locale, '_', true));`: the locale as a string, then each part
/// before its first `_`, until `found` says so. `strstr()` takes a string
/// argument, so an array locale is a `TypeError` after the first try.
pub(crate) fn for_each_locale(
    locale: &Value,
    mut found: impl FnMut(&[u8]) -> Result<bool, Error>,
) -> Result<(), Error> {
    let mut text = cast(locale)?.as_bytes().to_vec();
    let mut first = true;
    loop {
        if found(&text)? {
            return Ok(());
        }
        if first {
            first = false;
            argument(locale, "strstr", 1, "haystack")?;
        }
        match before_underscore(&text) {
            Some(prefix) => text = prefix.to_vec(),
            None => return Ok(()),
        }
    }
}

/// A localized route's `_locale`: dropped from the parameters when the
/// path has no `{_locale}`, else the route's own.
pub(crate) fn localize_parameters(
    defaults: &PhpArray,
    variables: &PhpArray,
    parameters: &mut PhpArray,
) {
    let locale = Value::string("_locale");
    if variables.values().any(|v| v.identical(&locale)) {
        parameters.insert(
            "_locale",
            get(defaults, b"_locale").cloned().unwrap_or_default(),
        );
    } else {
        parameters.remove(&Key::from("_locale"));
    }
}

/// `str_replace('%2F', '/', $mergedParams[$token[3]] ?? '')`, which leaves
/// an array to the function that reads the result: `preg_match()` when
/// requirements are checked, else `strpbrk()`.
fn decoded_value(value: &Value, checked: bool) -> Result<Vec<u8>, Error> {
    if let Value::Object(object) = value
        && object.to_php_string().is_none()
    {
        return Err(Error::new(
            Class::PhpTypeError,
            format!(
                "str_replace(): Argument #3 ($subject) must be of type array|string, {} given",
                object.class()
            ),
        ));
    }
    if let Value::Array(array) = value {
        // each element of an array subject is read as a string
        for element in array.values() {
            if !matches!(element, Value::Array(_)) {
                cast(element)?;
            }
        }
    }
    let value = if checked {
        argument(value, "preg_match", 2, "subject")?
    } else {
        argument(value, "strpbrk", 1, "string")?
    };
    Ok(decode_slashes(value.as_bytes()))
}

/// `isSameValue($a, $b)`.
fn is_same_value(a: &Value, b: &Value) -> Result<bool, Error> {
    if !loose_equals(a, b) {
        return Ok(false);
    }

    if let (Value::Array(a), Value::Array(b)) = (a, b) {
        for (key, value) in a.iter() {
            if !is_same_value(value, b.get(key).unwrap_or(&Value::Null))? {
                return Ok(false);
            }
        }
        return Ok(true);
    }

    let compares_loosely = |value: &Value| match value {
        Value::Bool(_) | Value::Array(_) => true,
        Value::Object(object) => !object.is_stringable(),
        _ => false,
    };
    if compares_loosely(a) || compares_loosely(b) {
        return Ok(true);
    }

    // PHP compares numeric strings as numbers, so "1.10" == "1.1" and "0e1" == "0"
    Ok(cast(a)? == cast(b)?)
}

/// `str_replace('%2F', '/', $value)`.
fn decode_slashes(value: &[u8]) -> Vec<u8> {
    strtr(value, &[(b"%2F", b"/")])
}

/// Whether the parameter makes a `.` or `..` segment, with the separator
/// before it and what follows it up to the next slash:
/// `preg_match('#(?:^|/)\.\.?(?:/|$)#D', ...)`.
fn makes_dot_segment(separator: &[u8], value: &[u8], following: &[u8]) -> bool {
    if !value.iter().any(|b| b"./".contains(b)) {
        return false;
    }
    let following = decode_slashes(following);
    let following = following.split(|&b| b == b'/').next().unwrap_or_default();
    concat(&[separator, value, following])
        .split(|&b| b == b'/')
        .any(|segment| matches!(segment, b"." | b".."))
}

/// `preg_match('/[\x00-\x20#%\/:<>?@\[\\\\\]^|\x7F]|\xE3\x80\x82|\xEF\xBC\x8E|\xEF\xBD\xA1/',
/// $value)`.
fn changes_host(value: &[u8]) -> bool {
    value
        .iter()
        .any(|&b| b <= b' ' || b == 0x7f || b"#%/:<>?@[\\]^|".contains(&b))
        || ["\u{3002}", "\u{ff0e}", "\u{ff61}"]
            .iter()
            .any(|dot| value.array_windows().any(|w: &[u8; 3]| w == dot.as_bytes()))
}

/// An IPv6 address between brackets.
fn is_ipv6_literal(value: &[u8]) -> bool {
    value
        .strip_prefix(b"[")
        .and_then(|v| v.strip_suffix(b"]"))
        .and_then(|v| std::str::from_utf8(v).ok())
        .is_some_and(|v| v.parse::<Ipv6Addr>().is_ok())
}

/// `array_walk_recursive()` with upstream's caster: an object becomes the
/// array of its public properties (cast the same way), else its
/// `__toString()`, else `[]`; an object inside itself is refused.
fn cast_objects(
    array: &PhpArray,
    seen: &mut Vec<*const ()>,
    name: &[u8],
) -> Result<PhpArray, Error> {
    let mut out = PhpArray::new();
    for (key, value) in array.iter() {
        let value = match value {
            Value::Array(nested) => Value::Array(cast_objects(nested, seen, name)?),
            Value::Object(object) => {
                let id = Arc::as_ptr(object).cast::<()>();
                if seen.contains(&id) {
                    return Err(Error::new(
                        Class::InvalidParameter,
                        concat(&[
                            b"Parameters for route \"",
                            name,
                            b"\" cannot contain a circular reference (in object of class \"",
                            value.debug_type().as_bytes(),
                            b"\").",
                        ]),
                    ));
                }
                let vars = object.properties();
                if !vars.is_empty() {
                    seen.push(id);
                    let cast = cast_objects(&vars, seen, name);
                    seen.pop();
                    Value::Array(cast?)
                } else if object.is_stringable() {
                    object
                        .to_php_string()
                        .map_or_else(|| Value::Array(PhpArray::new()), Value::String)
                } else {
                    Value::Array(PhpArray::new())
                }
            }
            other => other.clone(),
        };
        out.insert(key.clone(), value);
    }
    Ok(out)
}

impl UrlGeneratorInterface for UrlGenerator {
    fn generate(
        &self,
        name: &[u8],
        mut parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, Error> {
        let Some((route, route_name)) = self.find(name, &parameters)? else {
            return Err(Error::new(
                Class::RouteNotFound,
                concat(&[
                    b"Unable to generate a URL for the named route \"",
                    name,
                    b"\" as such route does not exist.",
                ]),
            ));
        };

        // the Route has a cache of its own and is not recompiled as long as it does not get modified
        let mut owned;
        let route = if route.compiled().is_some() {
            route
        } else {
            owned = route.clone();
            owned.compile()?;
            &owned
        };
        let compiled = route
            .compiled()
            .ok_or_else(|| Error::new(Class::NotPorted, "route not compiled"))?;

        let defaults = route.defaults();
        let variables = compiled.variables();

        // an alias that ends with the locale of its route is a localized route, as in the compiled generator
        if let Some(locale) = get(defaults, b"_locale")
            && (isset(defaults, b"_canonical_route")
                || self.routes.alias(&route_name).is_some()
                    && route_name.ends_with(&concat(&[b".", cast(locale)?.as_bytes()])))
        {
            localize_parameters(defaults, variables, &mut parameters);
        }

        self.do_generate(
            variables,
            defaults,
            route.requirements(),
            compiled.tokens(),
            parameters,
            name,
            reference_type,
            compiled.host_tokens(),
            route.schemes(),
        )
    }

    fn set_context(&mut self, context: RequestContext) {
        self.context = context;
    }

    fn context(&self) -> &RequestContext {
        &self.context
    }
}

impl ConfigurableRequirementsInterface for UrlGenerator {
    fn set_strict_requirements(&mut self, enabled: Option<bool>) {
        self.strict_requirements = enabled;
    }

    fn is_strict_requirements(&self) -> Option<bool> {
        self.strict_requirements
    }
}
