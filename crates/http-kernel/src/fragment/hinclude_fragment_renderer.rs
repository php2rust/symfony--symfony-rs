//! Port of Symfony\Component\HttpKernel\Fragment\HIncludeFragmentRenderer.php:
//! renders a fragment as an `<hx:include>` tag for hinclude.js to load,
//! a controller as a signed URI of the fragment path, with default content
//! (a template, when the template engine has one of that name).
//!
//! The Twig `Environment` is a [`TemplateEngine`], so this crate does not
//! depend on Twig: its loader's `exists()` and its `render()`.
//!
//! Deprecated since Symfony 8.2: use the `esi` or `inline` fragment
//! renderer, or Symfony UX Turbo, instead.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Fragment/HIncludeFragmentRenderer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::uri_signer::UriSigner;

use super::{
    FragmentRendererInterface, FragmentUri, FragmentUriGenerator, FragmentUriGeneratorInterface,
    LazyUriSigner, RoutableFragmentRenderer,
};
use crate::controller::ResponseHandle;
use crate::exception::Throwable;

/// The `Twig\Environment` the renderer reads.
pub trait TemplateEngine: Send + Sync {
    /// `$twig->getLoader()->exists($name)`.
    fn exists(&self, name: &[u8]) -> bool;

    /// `$twig->render($name)`.
    fn render(&self, name: &[u8]) -> Result<PhpString, Throwable>;
}

/// `Symfony\Component\HttpKernel\Fragment\HIncludeFragmentRenderer`.
pub struct HIncludeFragmentRenderer {
    routable: RoutableFragmentRenderer,
    twig: Option<Arc<dyn TemplateEngine>>,
    signer: Option<LazyUriSigner>,
    global_default_template: Option<PhpString>,
    charset: PhpString,
}

/// Whether `s` starts with a character reference's name and `;`, as
/// `htmlspecialchars(..., double_encode: false)` leaves it.
fn is_reference(s: &[u8]) -> bool {
    let end = s.iter().position(|&b| b == b';');
    let Some(end) = end else { return false };
    let name = &s[..end];
    match name {
        [b'#', b'x' | b'X', hex @ ..] => !hex.is_empty() && hex.iter().all(u8::is_ascii_hexdigit),
        [b'#', digits @ ..] => !digits.is_empty() && digits.iter().all(u8::is_ascii_digit),
        [first, rest @ ..] => {
            first.is_ascii_alphabetic() && rest.iter().all(u8::is_ascii_alphanumeric)
        }
        [] => false,
    }
}

/// `htmlspecialchars($s, ENT_QUOTES | ENT_SUBSTITUTE, 'utf-8', false)`:
/// invalid UTF-8 becomes U+FFFD, and existing references are kept.
fn htmlspecialchars(s: &[u8]) -> Vec<u8> {
    let s = String::from_utf8_lossy(s);
    let s = s.as_bytes();
    let mut out = Vec::with_capacity(s.len());
    for (i, &b) in s.iter().enumerate() {
        match b {
            b'&' if is_reference(&s[i + 1..]) => out.push(b'&'),
            b'&' => out.extend_from_slice(b"&amp;"),
            b'"' => out.extend_from_slice(b"&quot;"),
            b'\'' => out.extend_from_slice(b"&#039;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b => out.push(b),
        }
    }
    out
}

impl HIncludeFragmentRenderer {
    /// `new HIncludeFragmentRenderer($twig, $signer, $globalDefaultTemplate,
    /// $charset)`.
    pub fn new(
        twig: Option<Arc<dyn TemplateEngine>>,
        signer: Option<UriSigner>,
        global_default_template: Option<PhpString>,
        charset: Option<PhpString>,
    ) -> Self {
        let signer = signer.map(|signer| LazyUriSigner::ready(Arc::new(signer)));
        Self::with_lazy_signer(twig, signer, global_default_template, charset)
    }

    /// [`Self::new`] with a signer that a lazy service gives at its first
    /// use.
    pub fn with_lazy_signer(
        twig: Option<Arc<dyn TemplateEngine>>,
        signer: Option<LazyUriSigner>,
        global_default_template: Option<PhpString>,
        charset: Option<PhpString>,
    ) -> Self {
        trigger_deprecation(
            b"symfony/http-kernel",
            b"8.2",
            b"The \"Symfony\\Component\\HttpKernel\\Fragment\\HIncludeFragmentRenderer\" class is deprecated and will be removed in 9.0; use the \"esi\" or \"inline\" fragment renderer, or Symfony UX Turbo, instead.",
        );
        Self {
            routable: RoutableFragmentRenderer::default(),
            twig,
            signer,
            global_default_template,
            charset: charset.unwrap_or_else(|| PhpString::from("utf-8")),
        }
    }

    /// `setFragmentPath($path)`.
    pub fn set_fragment_path(&self, path: impl Into<PhpString>) {
        self.routable.set_fragment_path(path);
    }

    /// `hasTemplating()`.
    pub fn has_templating(&self) -> bool {
        self.twig.is_some()
    }

    /// The charset, which `htmlspecialchars()` would use: only UTF-8 is
    /// ported.
    pub fn charset(&self) -> &PhpString {
        &self.charset
    }
}

impl FragmentRendererInterface for HIncludeFragmentRenderer {
    fn render(
        &self,
        uri: FragmentUri,
        request: &RequestHandle,
        options: &PhpArray,
    ) -> Result<ResponseHandle, Throwable> {
        let uri = match uri {
            FragmentUri::Uri(uri) => uri,
            FragmentUri::Controller(mut reference) => FragmentUriGenerator::with_lazy_signer(
                self.routable.fragment_path(),
                self.signer.clone(),
                None,
            )
            .generate(&mut reference, Some(request), false, true, true)?,
        };

        // We need to replace ampersands in the URI with the encoded form in order to return valid html/xml content.
        let mut src = Vec::with_capacity(uri.as_bytes().len());
        for &b in uri.as_bytes() {
            if b == b'&' {
                src.extend_from_slice(b"&amp;");
            } else {
                src.push(b);
            }
        }

        let template = match options.get(&Key::from("default")).filter(|v| !v.is_null()) {
            Some(default) => Some(default.clone()),
            None => self.global_default_template.clone().map(Value::String),
        };
        let content = match (&self.twig, &template) {
            (Some(twig), Some(template)) if template.is_truthy() => {
                let name = super::php_string(template)?;
                if twig.exists(name.as_bytes()) {
                    twig.render(name.as_bytes())?
                } else {
                    name
                }
            }
            (_, Some(template)) => super::php_string(template)?,
            (_, None) => PhpString::default(),
        };

        let mut attributes = match options.get(&Key::from("attributes")) {
            Some(Value::Array(attributes)) => attributes.clone(),
            _ => PhpArray::new(),
        };
        if option_truthy(options, "id")
            && let Some(id) = options.get(&Key::from("id"))
        {
            attributes.insert("id", id.clone());
        }
        let mut rendered = Vec::new();
        for (attribute, value) in attributes.iter() {
            let attribute = match attribute {
                Key::Int(i) => i.to_string().into_bytes(),
                Key::Str(s) => s.as_bytes().to_vec(),
            };
            rendered.push(b' ');
            rendered.extend(htmlspecialchars(&attribute));
            rendered.extend_from_slice(b"=\"");
            rendered.extend(htmlspecialchars(super::php_string(value)?.as_bytes()));
            rendered.push(b'"');
        }

        let body = [
            &b"<hx:include src=\""[..],
            &src,
            b"\"",
            &rendered,
            b">",
            content.as_bytes(),
            b"</hx:include>",
        ]
        .concat();
        Response::new(Some(PhpString::from(body)), 200, ResponseHeaderBag::empty())
            .map(ResponseHandle::new)
            .map_err(|e| -> Throwable { Arc::new(e) })
    }

    fn get_name(&self) -> PhpString {
        PhpString::from("hinclude")
    }

    fn set_fragment_path(&self, path: PhpString) -> bool {
        Self::set_fragment_path(self, path);
        true
    }
}

/// `isset($options[$key]) && $options[$key]`.
fn option_truthy(options: &PhpArray, key: &str) -> bool {
    options.get(&Key::from(key)).is_some_and(Value::is_truthy)
}
