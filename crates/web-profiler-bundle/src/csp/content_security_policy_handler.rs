//! Port of Symfony\Bundle\WebProfilerBundle\Csp\ContentSecurityPolicyHandler.php:
//! gives the profiler's scripts and styles their nonces and adds those
//! nonces to the response's `Content-Security-Policy` headers.
//!
//! A directive set is PHP's array of directive name to source list: the
//! names keep their first position when a name comes again, as PHP's
//! array assignment does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Csp/ContentSecurityPolicyHandler.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php_value::{PhpArray, PhpString, Thrown, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::to_thrown;

use super::nonce_generator::NonceGeneratorInterface;

/// `ContentSecurityPolicyHandler::class`.
pub const CLASS: &str = "Symfony\\Bundle\\WebProfilerBundle\\Csp\\ContentSecurityPolicyHandler";

const SCRIPT_NONCE_HEADER: &str = "X-SymfonyProfiler-Script-Nonce";
const STYLE_NONCE_HEADER: &str = "X-SymfonyProfiler-Style-Nonce";

/// The three headers that hold a policy, in the order
/// `getCspHeaders()` reads them.
const CSP_HEADERS: [&str; 3] = [
    "Content-Security-Policy",
    "Content-Security-Policy-Report-Only",
    "X-Content-Security-Policy",
];

/// The directives that get a nonce, and which nonce.
const TYPES: [(&str, NonceKind); 4] = [
    ("script-src", NonceKind::Script),
    ("script-src-elem", NonceKind::Script),
    ("style-src", NonceKind::Style),
    ("style-src-elem", NonceKind::Style),
];

#[derive(Debug, Clone, Copy)]
enum NonceKind {
    Script,
    Style,
}

/// `['csp_script_nonce' => ..., 'csp_style_nonce' => ...]`: a nonce is
/// `None` when the header that gave it had a `null` value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Nonces {
    /// `csp_script_nonce`.
    pub csp_script_nonce: Option<PhpString>,
    /// `csp_style_nonce`.
    pub csp_style_nonce: Option<PhpString>,
}

impl Nonces {
    /// Two nonces.
    pub fn new(script: impl Into<PhpString>, style: impl Into<PhpString>) -> Self {
        Self {
            csp_script_nonce: Some(script.into()),
            csp_style_nonce: Some(style.into()),
        }
    }

    fn get(&self, kind: NonceKind) -> Option<&PhpString> {
        match kind {
            NonceKind::Script => self.csp_script_nonce.as_ref(),
            NonceKind::Style => self.csp_style_nonce.as_ref(),
        }
    }

    /// The PHP array.
    pub fn to_array(&self) -> PhpArray {
        let value = |nonce: &Option<PhpString>| nonce.clone().map_or(Value::Null, Value::String);
        let mut array = PhpArray::new();
        array.insert("csp_script_nonce", value(&self.csp_script_nonce));
        array.insert("csp_style_nonce", value(&self.csp_style_nonce));
        array
    }
}

/// What `WebDebugToolbarListener` and `ProfilerController` call on the
/// handler: a [`ContentSecurityPolicyHandler`], or a test's mock.
pub trait CspHandlerInterface: Send + Sync {
    /// `getNonces($request, $response)`.
    ///
    /// # Errors
    ///
    /// What generating a nonce throws.
    fn get_nonces(&self, request: &Request, response: &mut Response) -> Result<Nonces, Thrown>;

    /// `disableCsp()`.
    fn disable_csp(&self);

    /// `updateResponseHeaders($request, $response)`: `None` is the `[]`
    /// of a disabled handler.
    ///
    /// # Errors
    ///
    /// What generating a nonce throws.
    fn update_response_headers(
        &self,
        request: &Request,
        response: &mut Response,
    ) -> Result<Option<Nonces>, Thrown>;
}

/// `class ContentSecurityPolicyHandler`.
pub struct ContentSecurityPolicyHandler {
    nonce_generator: Arc<dyn NonceGeneratorInterface>,
    csp_disabled: AtomicBool,
}

impl std::fmt::Debug for ContentSecurityPolicyHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContentSecurityPolicyHandler")
            .field("csp_disabled", &self.csp_disabled)
            .finish_non_exhaustive()
    }
}

/// A directive set: name, then its source list.
type Directives = Vec<(Vec<u8>, Vec<Vec<u8>>)>;

fn directive<'a>(set: &'a Directives, name: &str) -> Option<&'a Vec<Vec<u8>>> {
    set.iter()
        .find(|(n, _)| n.as_slice() == name.as_bytes())
        .map(|(_, sources)| sources)
}

fn header(set: &[u8]) -> PhpString {
    PhpString::from(set)
}

fn foundation(e: &symfony_http_foundation::exception::Error) -> Thrown {
    to_thrown(e)
}

impl ContentSecurityPolicyHandler {
    /// `new ContentSecurityPolicyHandler($nonceGenerator)`.
    pub fn new(nonce_generator: Arc<dyn NonceGeneratorInterface>) -> Self {
        Self {
            nonce_generator,
            csp_disabled: AtomicBool::new(false),
        }
    }

    /// `generateNonce()`.
    fn generate_nonce(&self) -> Result<PhpString, Thrown> {
        self.nonce_generator.generate().map(PhpString::from)
    }

    /// `cleanHeaders($response)`.
    fn clean_headers(response: &mut Response) {
        response.headers_mut().remove(SCRIPT_NONCE_HEADER);
        response.headers_mut().remove(STYLE_NONCE_HEADER);
    }

    /// `removeCspHeaders($response)`.
    fn remove_csp_headers(response: &mut Response) {
        response.headers_mut().remove("X-Content-Security-Policy");
        response.headers_mut().remove("Content-Security-Policy");
        response
            .headers_mut()
            .remove("Content-Security-Policy-Report-Only");
    }

    /// `updateCspHeaders($response, $nonces)`.
    fn update_csp_headers(&self, response: &mut Response, nonces: &Nonces) -> Result<(), Thrown> {
        // array_replace([generated...], $nonces): the given ones win.
        let _ = self.generate_nonce()?;
        let _ = self.generate_nonce()?;

        let mut rule_is_set = false;

        let mut headers = Self::get_csp_headers(response);

        for (_, directives) in &mut headers {
            for (kind, token) in TYPES {
                if Self::authorizes_inline(directives, kind) {
                    continue;
                }
                if directive(directives, kind).is_none() {
                    let Some(mut fallback) =
                        Self::get_directive_fallback(directives, kind).cloned()
                    else {
                        continue;
                    };

                    if fallback == [b"'none'".to_vec()] {
                        // Fallback came from "default-src: 'none'"
                        // 'none' is invalid if it's not the only expression in the source list, so we leave it out
                        fallback = Vec::new();
                    }

                    directives.push((kind.as_bytes().to_vec(), fallback));
                }
                rule_is_set = true;
                let sources = directives
                    .iter_mut()
                    .find(|(n, _)| n.as_slice() == kind.as_bytes())
                    .map(|(_, sources)| sources);
                if let Some(sources) = sources {
                    if !sources.iter().any(|s| s.as_slice() == b"'unsafe-inline'") {
                        sources.push(b"'unsafe-inline'".to_vec());
                    }
                    let mut nonce = b"'nonce-".to_vec();
                    if let Some(value) = nonces.get(token) {
                        nonce.extend_from_slice(value.as_bytes());
                    }
                    nonce.push(b'\'');
                    sources.push(nonce);
                }
            }
        }

        if !rule_is_set {
            return Ok(());
        }

        for (name, directives) in &headers {
            response
                .headers_mut()
                .set(name, header(&Self::generate_csp_header(directives)), true)
                .map_err(|e| foundation(&e))?;
        }

        Ok(())
    }

    /// `generateCspHeader($directives)`.
    fn generate_csp_header(directives: &Directives) -> Vec<u8> {
        let mut header = Vec::new();
        for (name, sources) in directives {
            if !header.is_empty() {
                header.extend_from_slice(b"; ");
            }
            header.extend_from_slice(name);
            header.push(b' ');
            header.extend_from_slice(&sources.join(&b' '));
        }
        header
    }

    /// `parseDirectives($header)`.
    fn parse_directives(header: &[u8]) -> Directives {
        let mut directives: Directives = Vec::new();

        for directive in header.split(|b| *b == b';') {
            let mut parts = php_trim(directive)
                .split(|b| *b == b' ')
                .map(<[u8]>::to_vec);
            // explode() always gives at least one part.
            let Some(name) = parts.next() else {
                continue;
            };
            let parts: Vec<Vec<u8>> = parts.collect();
            match directives.iter_mut().find(|(n, _)| *n == name) {
                Some((_, sources)) => *sources = parts,
                None => directives.push((name, parts)),
            }
        }

        directives
    }

    /// `authorizesInline($directivesSet, $type)`.
    fn authorizes_inline(directives_set: &Directives, kind: &str) -> bool {
        let directives = match directive(directives_set, kind) {
            Some(directives) => directives,
            None => match Self::get_directive_fallback(directives_set, kind) {
                Some(directives) => directives,
                None => return false,
            },
        };

        directives
            .iter()
            .any(|d| d.as_slice() == b"'unsafe-inline'")
            && !Self::has_hash_or_nonce(directives)
    }

    /// `hasHashOrNonce($directives)`.
    fn has_hash_or_nonce(directives: &[Vec<u8>]) -> bool {
        for directive in directives {
            if !directive.ends_with(b"'") {
                continue;
            }
            if directive.starts_with(b"'nonce-") {
                return true;
            }
            let prefix = &directive[..directive.len().min(8)];
            if [&b"'sha256-"[..], b"'sha384-", b"'sha512-"].contains(&prefix) {
                return true;
            }
        }

        false
    }

    /// `getDirectiveFallback($directiveSet, $type)`.
    fn get_directive_fallback<'a>(
        directive_set: &'a Directives,
        kind: &str,
    ) -> Option<&'a Vec<Vec<u8>>> {
        if ["script-src-elem", "style-src-elem"].contains(&kind) {
            // Let the browser fallback on it's own
            return None;
        }

        directive(directive_set, "default-src")
    }

    /// `getCspHeaders($response)`.
    fn get_csp_headers(response: &Response) -> Vec<(Vec<u8>, Directives)> {
        let mut headers = Vec::new();

        for name in CSP_HEADERS {
            if response.headers().has(name) {
                let value = response.headers().get(name, None).unwrap_or_default();
                headers.push((
                    name.as_bytes().to_vec(),
                    Self::parse_directives(value.as_bytes()),
                ));
            }
        }

        headers
    }
}

/// `trim($s)`: PHP's default characters (space, tab, newline, carriage
/// return, NUL, vertical tab).
fn php_trim(s: &[u8]) -> &[u8] {
    let blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = s.iter().position(|b| !blank(b)).unwrap_or(s.len());
    let end = s.iter().rposition(|b| !blank(b)).map_or(start, |i| i + 1);
    &s[start..end]
}

impl CspHandlerInterface for ContentSecurityPolicyHandler {
    fn get_nonces(&self, request: &Request, response: &mut Response) -> Result<Nonces, Thrown> {
        if request.headers().has(SCRIPT_NONCE_HEADER) && request.headers().has(STYLE_NONCE_HEADER) {
            return Ok(Nonces {
                csp_script_nonce: request.headers().get(SCRIPT_NONCE_HEADER, None),
                csp_style_nonce: request.headers().get(STYLE_NONCE_HEADER, None),
            });
        }

        if response.headers().has(SCRIPT_NONCE_HEADER) && response.headers().has(STYLE_NONCE_HEADER)
        {
            return Ok(Nonces {
                csp_script_nonce: response.headers().get(SCRIPT_NONCE_HEADER, None),
                csp_style_nonce: response.headers().get(STYLE_NONCE_HEADER, None),
            });
        }

        let script = self.generate_nonce()?;
        let style = self.generate_nonce()?;

        response
            .headers_mut()
            .set(SCRIPT_NONCE_HEADER.as_bytes(), script.clone(), true)
            .map_err(|e| foundation(&e))?;
        response
            .headers_mut()
            .set(STYLE_NONCE_HEADER.as_bytes(), style.clone(), true)
            .map_err(|e| foundation(&e))?;

        Ok(Nonces::new(script, style))
    }

    fn disable_csp(&self) {
        self.csp_disabled.store(true, Ordering::SeqCst);
    }

    fn update_response_headers(
        &self,
        request: &Request,
        response: &mut Response,
    ) -> Result<Option<Nonces>, Thrown> {
        if self.csp_disabled.load(Ordering::SeqCst) {
            Self::remove_csp_headers(response);

            return Ok(None);
        }

        let nonces = self.get_nonces(request, response)?;
        Self::clean_headers(response);
        self.update_csp_headers(response, &nonces)?;

        Ok(Some(nonces))
    }
}
