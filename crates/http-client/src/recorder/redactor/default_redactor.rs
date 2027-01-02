//! Port of
//! Symfony\Component\HttpClient\Recorder\Redactor\DefaultRedactor.php.
//!
//! Upstream: symfony/http-client Recorder/Redactor/DefaultRedactor.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{PhpArray, Value, url as php_url};
use symfony_php_call_stack::with_room;

use crate::recorder::redactor::RedactorInterface;

const MASK: &[u8] = b"[REDACTED]";

const DEFAULT_HEADERS: [&str; 7] = [
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "x-auth-token",
    "dpop",
];

const DEFAULT_QUERY_PARAMS: [&str; 15] = [
    "token",
    "access_token",
    "api_key",
    "apikey",
    "secret",
    "password",
    "key",
    "client_secret",
    "code",
    "id_token",
    "refresh_token",
    "user_code",
    "samlrequest",
    "samlresponse",
    "samlart",
];

const DEFAULT_BODY_FIELDS: [&str; 23] = [
    "password",
    "secret",
    "token",
    "access_token",
    "api_key",
    "client_secret",
    "authorization",
    "refresh_token",
    "id_token",
    "client_assertion",
    "assertion",
    "code_verifier",
    "device_code",
    "user_code",
    "verification_uri_complete",
    "subject_token",
    "actor_token",
    "registration_access_token",
    "auth_req_id",
    "logout_token",
    "samlresponse",
    "samlrequest",
    "samlart",
];

/// `DefaultRedactor`: masks credentials and tokens defined by:
///
/// - RFC 6749 (OAuth 2.0): `access_token`, `refresh_token`,
///   `client_secret`, `password`, `code`
/// - RFC 7521 / RFC 7523 (assertion grants): `assertion`,
///   `client_assertion`
/// - RFC 7591 (dynamic client registration): `registration_access_token`
/// - RFC 7636 (PKCE): `code_verifier`
/// - RFC 7662 / RFC 7009 (introspection, revocation): `token`
/// - RFC 8628 (device flow): `device_code`, `user_code`,
///   `verification_uri_complete`
/// - RFC 8693 (token exchange): `subject_token`, `actor_token`
/// - RFC 9449 (DPoP): the `DPoP` header
/// - `OpenID` Connect Core 1.0: `id_token`
/// - `OpenID` Connect Back-Channel Logout 1.0: `logout_token`
/// - `OpenID` Connect CIBA Core 1.0: `auth_req_id`
/// - SAML 2.0 Bindings: `SAMLRequest`, `SAMLResponse`, `SAMLart`
///
/// plus common non-standard names (`api_key`, `x-api-key`, `x-auth-token`,
/// `secret`, `key`). See
/// <https://www.iana.org/assignments/oauth-parameters/oauth-parameters.xhtml>.
///
/// Bodies are masked when they are forms (urlencoded or multipart), JSON
/// documents, JSON lines or server-sent events with JSON data. Any other
/// format is recorded as is.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields keep the names of upstream's properties"
)]
pub struct DefaultRedactor {
    header_deny_list: Vec<String>,
    query_param_deny_list: Vec<String>,
    body_field_deny_list: Vec<String>,
    form_field_deny_list: Vec<String>,
}

impl Default for DefaultRedactor {
    fn default() -> Self {
        Self::new(&[], &[])
    }
}

impl DefaultRedactor {
    /// `new DefaultRedactor($names, $except)`: `names` are header,
    /// query-string, form and JSON field names to mask, added to the
    /// built-in lists; `except` are names never masked, removed from the
    /// lists. Both are case-insensitive.
    pub fn new(names: &[&str], except: &[&str]) -> Self {
        let list = |defaults: &[&str]| -> Vec<String> {
            defaults
                .iter()
                .chain(names)
                .map(|name| name.to_ascii_lowercase())
                .filter(|name| !except.iter().any(|e| e.eq_ignore_ascii_case(name)))
                .collect()
        };

        let query_param_deny_list = list(&DEFAULT_QUERY_PARAMS);
        let body_field_deny_list = list(&DEFAULT_BODY_FIELDS);

        Self {
            header_deny_list: list(&DEFAULT_HEADERS),
            form_field_deny_list: [body_field_deny_list.as_slice(), &query_param_deny_list]
                .concat(),
            query_param_deny_list,
            body_field_deny_list,
        }
    }

    /// `maskJson($json)`: masks deny-listed members in place, so that
    /// everything else stays byte-identical: decoding and re-encoding would
    /// turn `{}` into `[]`, `1.0` into `1` and lose the precision of big
    /// integers. The document must be valid JSON; it is scanned once.
    fn mask_json(&self, json: &[u8]) -> Vec<u8> {
        let mut redacted = Vec::new();
        let mut copy_from = 0;
        let mut containers = Vec::new();
        let mut expect_key = false;
        let mut i = 0;

        while let Some(&byte) = json.get(i) {
            match byte {
                b'"' => {
                    let end = skip_string(json, i);

                    if !expect_key {
                        i = end;
                        continue;
                    }

                    expect_key = false;
                    let key = decode_assoc(&json[i..end], 512, false)
                        .ok()
                        .and_then(|key| key.to_php_string())
                        .unwrap_or_default();
                    i = end + space(json, end) + 1; // past the colon
                    i += space(json, i);

                    if is_denied(&self.body_field_deny_list, key.as_bytes()) {
                        redacted.extend_from_slice(json.get(copy_from..i).unwrap_or_default());
                        redacted.push(b'"');
                        redacted.extend_from_slice(MASK);
                        redacted.push(b'"');
                        copy_from = skip_value(json, i);
                        i = copy_from;
                    }
                }
                b'{' => {
                    containers.push(b'{');
                    expect_key = true;
                    i += 1;
                }
                b'[' => {
                    containers.push(b'[');
                    i += 1;
                }
                b'}' | b']' => {
                    containers.pop();
                    i += 1;
                }
                b',' => {
                    expect_key = Some(&b'{') == containers.last();
                    i += 1;
                }
                _ => i += until(json, i, b"\"{}[],"),
            }
        }

        redacted.extend_from_slice(json.get(copy_from..).unwrap_or_default());
        redacted
    }

    /// `redactMultipartBody($body, $boundary, $eol)`: masks the content of
    /// the parts that have a deny-listed name. The other ones are redacted
    /// as a body of their own.
    fn redact_multipart_body(&self, body: &[u8], boundary: &[u8], eol: &[u8]) -> Vec<u8> {
        let separator = [eol, b"--", boundary].concat();
        let blank_line = eol.repeat(2);
        let body = [eol, body].concat();

        let parts: Vec<Vec<u8>> = explode(&separator, &body)
            .into_iter()
            .enumerate()
            .map(|(i, part)| {
                let Some(content_at) = find(part, &blank_line).filter(|_| 0 != i) else {
                    return part.to_vec();
                };
                let (headers, content) = part.split_at(content_at + blank_line.len());
                let content = if part_name(headers)
                    .is_some_and(|name| is_name_denied(&self.form_field_deny_list, name))
                {
                    MASK.to_vec()
                } else {
                    with_room(|| self.redact_body(content))
                };
                [headers, &content].concat()
            })
            .collect();

        parts.join(separator.as_slice()).split_off(eol.len())
    }

    /// `redactJsonLines($body)`: masks the JSON documents found on lines of
    /// their own (JSON lines) and in the data of server-sent events.
    fn redact_json_lines(&self, body: &[u8]) -> Vec<u8> {
        let mut redacted: Vec<Vec<u8>> = Vec::new();
        let mut lines = body.split(|&b| b == b'\n').peekable();

        while let Some(line) = lines.next() {
            let (prefix, line) = match line.strip_prefix(b"data:") {
                Some(data) => (b"data:".as_slice(), data),
                None => (b"".as_slice(), line),
            };
            let mut json = vec![line];

            // the data of an event can span several lines
            while !prefix.is_empty()
                && let Some(data) = lines.peek().and_then(|line| line.strip_prefix(prefix))
            {
                json.push(data);
                lines.next();
            }

            let document = json.join(&b'\n');
            let json: Vec<Vec<u8>> = if is_json(&document) {
                self.mask_json(&document)
                    .split(|&b| b == b'\n')
                    .map(<[u8]>::to_vec)
                    .collect()
            } else {
                json.into_iter()
                    .map(|line| {
                        if is_json(line) {
                            self.mask_json(line)
                        } else {
                            line.to_vec()
                        }
                    })
                    .collect()
            };

            redacted.extend(json.iter().map(|line| [prefix, line].concat()));
        }

        redacted.join(&b'\n')
    }

    /// `redactFormEncodedBody($body)`.
    fn redact_form_encoded_body(&self, body: &[u8]) -> Vec<u8> {
        let end = body
            .iter()
            .rposition(|b| !b"\r\n".contains(b))
            .map_or(0, |last| last + 1);
        let (form, newlines) = body.split_at(end);

        // a text with URLs in it, e.g. an HTML page, is not a form: everything up to the next "&" would be masked
        if !is_form(form) {
            return body.to_vec();
        }

        [
            mask_pairs(form, &self.form_field_deny_list),
            newlines.to_vec(),
        ]
        .concat()
    }
}

/// `isJson($body)`.
fn is_json(body: &[u8]) -> bool {
    matches!(body.get(space(body, 0)), Some(b'{' | b'[')) && decode_assoc(body, 512, false).is_ok()
}

/// The pattern `/^(?:[^=&\s<>(){}"']*+[=&]|\S++$)/D`.
fn is_form(form: &[u8]) -> bool {
    let is_space = |b: &u8| b" \t\n\r\x0B\x0C".contains(b);
    let name = form
        .iter()
        .take_while(|b| !is_space(b) && !b"=&<>(){}\"'".contains(b))
        .count();
    matches!(form.get(name), Some(b'=' | b'&')) || (!form.is_empty() && !form.iter().any(is_space))
}

/// The boundary and the end of line of a multipart body: the pattern
/// `/^--([^\r\n]++)(\r?\n)(?=[\w-]++:|\r?\n)/`.
fn match_multipart(body: &[u8]) -> Option<(&[u8], &[u8])> {
    let rest = body.strip_prefix(b"--")?;
    let (boundary, rest) = rest.split_at(until(rest, 0, b"\r\n"));
    let eol: &[u8] = if rest.starts_with(b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    let rest = rest.strip_prefix(eol)?;
    let name = rest
        .iter()
        .take_while(|&&b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        .count();
    let is_header = 0 < name && Some(&b':') == rest.get(name);
    (!boundary.is_empty() && (is_header || rest.starts_with(b"\n") || rest.starts_with(b"\r\n")))
        .then_some((boundary, eol))
}

/// The name of a multipart part, from its headers.
fn part_name(headers: &[u8]) -> Option<&[u8]> {
    static NAME: LazyLock<Option<Pcre>> = LazyLock::new(|| {
        let pattern =
            r#"/^Content-Disposition:[^\r\n]*?;\s*+name=(?:"([^"\r\n]*+)"|([^\s;]++))/im"#;
        Pcre::new(pattern.as_bytes()).ok()
    });
    let groups = NAME.as_ref()?.captures_from(headers, 0).ok()??;
    let (start, end) = groups.into_iter().skip(1).flatten().next()?;
    headers.get(start..end)
}

/// `strpos($text, $needle)`.
fn find(text: &[u8], needle: &[u8]) -> Option<usize> {
    text.windows(needle.len())
        .position(|window| window == needle)
}

/// `explode($separator, $text)`.
fn explode<'a>(separator: &[u8], mut text: &'a [u8]) -> Vec<&'a [u8]> {
    let mut parts = Vec::new();
    while let Some(at) = find(text, separator) {
        parts.push(&text[..at]);
        text = &text[at + separator.len()..];
    }
    parts.push(text);
    parts
}

/// `isDenied($name, $denyList)`: a nested name like `user[password]` is
/// deny-listed when any of its segments is.
fn is_name_denied(deny_list: &[String], name: &[u8]) -> bool {
    name.split(|b| b"[]".contains(b))
        .any(|segment| is_denied(deny_list, segment))
}

fn is_denied(deny_list: &[String], name: &[u8]) -> bool {
    deny_list
        .iter()
        .any(|denied| denied.as_bytes().eq_ignore_ascii_case(name))
}

/// `strspn($json, " \t\n\r", $i)`.
fn space(json: &[u8], i: usize) -> usize {
    json.iter()
        .skip(i)
        .take_while(|b| b" \t\n\r".contains(b))
        .count()
}

/// `strcspn($json, $stop, $i)`.
fn until(json: &[u8], i: usize, stop: &[u8]) -> usize {
    json.iter()
        .skip(i)
        .take_while(|b| !stop.contains(b))
        .count()
}

/// `skipString($json, $i)`: the offset right after the string starting at
/// `i`.
fn skip_string(json: &[u8], mut i: usize) -> usize {
    loop {
        i += 1 + until(json, i + 1, b"\"\\");

        if Some(&b'\\') != json.get(i) {
            return (i + 1).min(json.len());
        }

        i += 1; // the escaped character is skipped by the next until()
    }
}

/// `skipValue($json, $i)`: the offset right after the value starting at
/// `i`.
fn skip_value(json: &[u8], mut i: usize) -> usize {
    match json.get(i) {
        Some(b'"') => return skip_string(json, i),
        Some(b'{' | b'[') => {}
        _ => return i + until(json, i, b" \t\n\r,}]"),
    }

    let mut depth = 0_usize;
    loop {
        i += until(json, i, b"\"{}[]");

        match json.get(i) {
            Some(b'"') => i = skip_string(json, i),
            Some(b'{' | b'[') => {
                depth += 1;
                i += 1;
            }
            Some(_) if 1 < depth => {
                depth -= 1;
                i += 1;
            }
            Some(_) => return i + 1,
            None => return json.len(),
        }
    }
}

/// `maskPairs($pairs, $denyList)`: masks the values of deny-listed
/// `name=value` pairs in place, so that everything else stays
/// byte-identical: parsing and rebuilding would merge repeated names,
/// rename `a.b` to `a_b` and turn `flag` into `flag=`.
fn mask_pairs(pairs: &[u8], deny_list: &[String]) -> Vec<u8> {
    let masked: Vec<Vec<u8>> = pairs
        .split(|&b| b == b'&')
        .map(|pair| {
            let Some(eq) = pair.iter().position(|&b| b == b'=') else {
                return pair.to_vec();
            };

            let name = php_url::urldecode(&pair[..eq]);
            if is_name_denied(deny_list, &name) {
                [&pair[..=eq], &php_url::urlencode(MASK)[..]].concat()
            } else {
                pair.to_vec()
            }
        })
        .collect();

    masked.join(&b'&')
}

/// `explode($separator, $text, 2) + [1 => null]`.
fn split_once(text: &[u8], separator: u8) -> (&[u8], Option<&[u8]>) {
    match text.iter().position(|&b| b == separator) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    }
}

/// The length of `#^([a-zA-Z][a-zA-Z0-9+.-]*+://)[^/@]*+@#` in `url`, and of
/// its first group.
fn match_userinfo(url: &[u8]) -> Option<(usize, usize)> {
    let scheme = url
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || b"+.-".contains(b))
        .count();
    if !url.first()?.is_ascii_alphabetic() || !url[scheme..].starts_with(b"://") {
        return None;
    }
    let start = scheme + 3;
    let end = start + url[start..].iter().position(|b| b"/@".contains(b))?;
    (b'@' == url[end]).then_some((start, end + 1))
}

impl RedactorInterface for DefaultRedactor {
    fn redact_url(&self, url: &[u8]) -> Vec<u8> {
        let (url, fragment) = split_once(url, b'#');
        let (url, query) = split_once(url, b'?');

        let mut redacted = match match_userinfo(url) {
            Some((scheme, userinfo)) => [
                &url[..scheme],
                &php_url::rawurlencode(MASK)[..],
                b"@",
                &url[userinfo..],
            ]
            .concat(),
            None => url.to_vec(),
        };

        if let Some(query) = query {
            redacted.push(b'?');
            redacted.extend(mask_pairs(query, &self.query_param_deny_list));
        }

        if let Some(fragment) = fragment {
            redacted.push(b'#');
            if fragment.contains(&b'=') {
                redacted.extend(mask_pairs(fragment, &self.query_param_deny_list));
            } else {
                redacted.extend_from_slice(fragment);
            }
        }

        redacted
    }

    fn redact_headers(&self, headers: &PhpArray) -> PhpArray {
        headers
            .iter()
            .map(|(name, values)| {
                let values = match values {
                    Value::Array(values) => values.clone(),
                    Value::Null => PhpArray::new(),
                    value => PhpArray::list([value.clone()]),
                };
                let values = if is_denied(&self.header_deny_list, &name.bytes()) {
                    PhpArray::list(values.values().map(|_| Value::String(MASK.into())))
                } else if name.bytes().eq_ignore_ascii_case(b"location") {
                    values
                        .iter()
                        .map(|(i, url)| {
                            let url = url.to_php_string().unwrap_or_default();
                            (
                                i.clone(),
                                Value::String(self.redact_url(url.as_bytes()).into()),
                            )
                        })
                        .collect()
                } else {
                    values
                };
                (name.clone(), Value::Array(values))
            })
            .collect()
    }

    fn redact_body(&self, body: &[u8]) -> Vec<u8> {
        if body.is_empty() {
            return Vec::new();
        }

        if is_json(body) {
            return self.mask_json(body);
        }

        if let Some((boundary, eol)) = match_multipart(body) {
            return self.redact_multipart_body(body, boundary, eol);
        }

        self.redact_form_encoded_body(&self.redact_json_lines(body))
    }
}
