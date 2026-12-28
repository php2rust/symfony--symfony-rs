//! Port of
//! Symfony\Component\HttpClient\Recorder\Redactor\DefaultRedactor.php.
//!
//! Upstream: symfony/http-client Recorder/Redactor/DefaultRedactor.php

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{PhpArray, Value, url as php_url};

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
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields keep the names of upstream's properties"
)]
pub struct DefaultRedactor {
    header_deny_list: Vec<String>,
    query_param_deny_list: Vec<String>,
    body_field_deny_list: Vec<String>,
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
        let list = |defaults: &[&str]| {
            defaults
                .iter()
                .chain(names)
                .map(|name| name.to_ascii_lowercase())
                .filter(|name| !except.iter().any(|e| e.eq_ignore_ascii_case(name)))
                .collect()
        };

        Self {
            header_deny_list: list(&DEFAULT_HEADERS),
            query_param_deny_list: list(&DEFAULT_QUERY_PARAMS),
            body_field_deny_list: list(&DEFAULT_BODY_FIELDS),
        }
    }

    /// `maskJson($json)`: masks deny-listed members in place, so that
    /// everything else stays byte-identical: decoding and re-encoding would
    /// turn `{}` into `[]`, `1.0` into `1` and lose the precision of big
    /// integers. The body must be valid JSON; it is scanned once.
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

    /// `redactFormEncodedBody($body)`: the pattern
    /// `/^(?:[^=&\s]+=[^&\s]*)(?:&[^=&\s]+=[^&\s]*)*$/`.
    fn redact_form_encoded_body(&self, body: &[u8]) -> Vec<u8> {
        // `$` also matches before a last newline
        let form = body.strip_suffix(b"\n").unwrap_or(body);
        let is_form = !form.iter().any(|b| b" \t\n\r\x0B\x0C".contains(b))
            && form.split(|&b| b == b'&').all(|pair| {
                pair.iter()
                    .position(|&b| b == b'=')
                    .is_some_and(|eq| 0 < eq)
            });
        if !is_form {
            return body.to_vec();
        }

        mask_pairs(
            body,
            &[
                self.body_field_deny_list.as_slice(),
                &self.query_param_deny_list,
            ]
            .concat(),
        )
    }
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
/// rename `a.b` to `a_b` and turn `flag` into `flag=`. A nested name like
/// `user[password]` is masked when any of its segments is deny-listed.
fn mask_pairs(pairs: &[u8], deny_list: &[String]) -> Vec<u8> {
    let masked: Vec<Vec<u8>> = pairs
        .split(|&b| b == b'&')
        .map(|pair| {
            let Some(eq) = pair.iter().position(|&b| b == b'=') else {
                return pair.to_vec();
            };

            let name = php_url::urldecode(&pair[..eq]);
            if name
                .split(|b| b"[]".contains(b))
                .any(|segment| is_denied(deny_list, segment))
            {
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

        if !matches!(body.get(space(body, 0)), Some(b'{' | b'['))
            || decode_assoc(body, 512, false).is_err()
        {
            return self.redact_form_encoded_body(body);
        }

        self.mask_json(body)
    }
}
