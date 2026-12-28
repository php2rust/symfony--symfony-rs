//! Port of Symfony\Component\HttpKernel\Fragment\AbstractSurrogateFragmentRenderer.php,
//! EsiFragmentRenderer.php and SsiFragmentRenderer.php: render a fragment
//! as a surrogate include tag (`<esi:include>`, `<!--#include -->`), a
//! controller as a signed URI of the fragment path, and fall back to the
//! inline strategy when the request has no surrogate capability.
//!
//! The ESI and SSI renderers are [`AbstractSurrogateFragmentRenderer`]s
//! that differ by name only: [`EsiFragmentRenderer`] and
//! [`SsiFragmentRenderer`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Fragment/AbstractSurrogateFragmentRenderer.php Fragment/EsiFragmentRenderer.php Fragment/SsiFragmentRenderer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::uri_signer::UriSigner;

use super::{
    FragmentRendererInterface, FragmentUri, FragmentUriGenerator, FragmentUriGeneratorInterface,
    LazyUriSigner, RoutableFragmentRenderer, php_string,
};
use crate::controller::ResponseHandle;
use crate::controller_reference::ControllerReference;
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::http_cache::SurrogateInterface;

/// `AbstractSurrogateFragmentRenderer`.
pub struct AbstractSurrogateFragmentRenderer {
    routable: RoutableFragmentRenderer,
    surrogate: Option<Arc<dyn SurrogateInterface>>,
    inline_strategy: Arc<dyn FragmentRendererInterface>,
    signer: Option<LazyUriSigner>,
}

/// `containsNonScalars($values)`.
fn contains_non_scalars(values: &PhpArray) -> bool {
    values.iter().any(|(_, value)| match value {
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => false,
        Value::Array(values) => contains_non_scalars(values),
        _ => true,
    })
}

/// `$options[$key] ?? null`.
fn option<'a>(options: &'a PhpArray, key: &str) -> Option<&'a Value> {
    options.get(&Key::from(key)).filter(|v| !v.is_null())
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

impl AbstractSurrogateFragmentRenderer {
    /// `new ...FragmentRenderer($surrogate, $inlineStrategy, $signer)`. The
    /// "fallback" strategy when the surrogate is not available should
    /// always be an `InlineFragmentRenderer`.
    pub fn new(
        surrogate: Option<Arc<dyn SurrogateInterface>>,
        inline_strategy: Arc<dyn FragmentRendererInterface>,
        signer: Option<UriSigner>,
    ) -> Self {
        let signer = signer.map(|signer| LazyUriSigner::ready(Arc::new(signer)));
        Self::with_lazy_signer(surrogate, inline_strategy, signer)
    }

    /// [`Self::new`] with a signer that a lazy service gives at its first
    /// use.
    pub fn with_lazy_signer(
        surrogate: Option<Arc<dyn SurrogateInterface>>,
        inline_strategy: Arc<dyn FragmentRendererInterface>,
        signer: Option<LazyUriSigner>,
    ) -> Self {
        Self {
            routable: RoutableFragmentRenderer::default(),
            surrogate,
            inline_strategy,
            signer,
        }
    }

    /// `setFragmentPath($path)`.
    pub fn set_fragment_path(&self, path: impl Into<PhpString>) {
        self.routable.set_fragment_path(path);
    }

    /// `generateSignedFragmentUri($uri, $request, $absolute)`.
    fn generate_signed_fragment_uri(
        &self,
        mut uri: ControllerReference,
        request: &RequestHandle,
        absolute: bool,
    ) -> Result<PhpString, Throwable> {
        FragmentUriGenerator::with_lazy_signer(
            self.routable.fragment_path(),
            self.signer.clone(),
            None,
        )
        .generate(&mut uri, Some(request), absolute, true, true)
    }

    /// `render($uri, $request, $options)`. Options: `alt` (a URI or a
    /// controller to render on error), `comment`, `absolute_uri` and
    /// `ignore_errors`; without surrogate capability, the inline strategy
    /// renders the fragment.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for non-scalar attributes when
    /// falling back, a `\LogicException` for a controller without a
    /// signer, and what the inline strategy throws.
    pub fn render(
        &self,
        uri: FragmentUri,
        request: &RequestHandle,
        options: &PhpArray,
    ) -> Result<ResponseHandle, Throwable> {
        let Some(surrogate) = self
            .surrogate
            .as_ref()
            .filter(|surrogate| surrogate.has_surrogate_capability(request))
        else {
            request.with_mut(|r| {
                r.attributes_mut()
                    .set("_check_controller_is_allowed", Value::Bool(true));
            });

            if let FragmentUri::Controller(reference) = &uri
                && contains_non_scalars(&reference.attributes)
            {
                return Err(PhpException::new(
                    PhpClass::InvalidArgumentException,
                    "Passing non-scalar values as part of URI attributes to the ESI and SSI rendering strategies is not supported. Use a different rendering strategy or pass scalar values.",
                )
                .throwable());
            }

            return self.inline_strategy.render(uri, request, options);
        };

        let absolute = option(options, "absolute_uri").is_some_and(Value::is_truthy);

        let uri = match uri {
            FragmentUri::Uri(uri) => uri,
            FragmentUri::Controller(reference) => {
                self.generate_signed_fragment_uri(reference, request, absolute)?
            }
        };

        let alt = match option(options, "alt") {
            None => None,
            Some(alt) => Some(match ControllerReference::of(alt) {
                Some(reference) => {
                    self.generate_signed_fragment_uri(reference, request, absolute)?
                }
                None => php_string(alt)?,
            }),
        };

        let ignore_errors = option(options, "ignore_errors").is_some_and(Value::is_truthy);
        let comment = match option(options, "comment") {
            Some(comment) => php_string(comment)?,
            None => PhpString::from(""),
        };
        let tag = surrogate.render_include_tag(
            uri.as_bytes(),
            alt.as_ref().map(PhpString::as_bytes),
            ignore_errors,
            comment.as_bytes(),
        );

        Response::new(Some(tag), 200, ResponseHeaderBag::empty())
            .map(ResponseHandle::new)
            .map_err(foundation)
    }
}

/// A renderer named `esi` or `ssi`.
macro_rules! surrogate_renderer {
    ($(#[$doc:meta])* $name:ident, $renderer:literal) => {
        $(#[$doc])*
        pub struct $name(pub AbstractSurrogateFragmentRenderer);

        impl $name {
            /// `new ...($surrogate, $inlineStrategy, $signer)`.
            pub fn new(
                surrogate: Option<Arc<dyn SurrogateInterface>>,
                inline_strategy: Arc<dyn FragmentRendererInterface>,
                signer: Option<UriSigner>,
            ) -> Self {
                Self(AbstractSurrogateFragmentRenderer::new(surrogate, inline_strategy, signer))
            }

            /// [`Self::new`] with a signer that a lazy service gives at
            /// its first use.
            pub fn with_lazy_signer(
                surrogate: Option<Arc<dyn SurrogateInterface>>,
                inline_strategy: Arc<dyn FragmentRendererInterface>,
                signer: Option<LazyUriSigner>,
            ) -> Self {
                Self(AbstractSurrogateFragmentRenderer::with_lazy_signer(
                    surrogate,
                    inline_strategy,
                    signer,
                ))
            }
        }

        impl std::ops::Deref for $name {
            type Target = AbstractSurrogateFragmentRenderer;

            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl FragmentRendererInterface for $name {
            fn render(
                &self,
                uri: FragmentUri,
                request: &RequestHandle,
                options: &PhpArray,
            ) -> Result<ResponseHandle, Throwable> {
                self.0.render(uri, request, options)
            }

            fn get_name(&self) -> PhpString {
                PhpString::from($renderer)
            }

            fn set_fragment_path(&self, path: PhpString) -> bool {
                self.0.set_fragment_path(path);
                true
            }
        }
    };
}

surrogate_renderer!(
    /// `EsiFragmentRenderer`: the ESI rendering strategy.
    EsiFragmentRenderer,
    "esi"
);
surrogate_renderer!(
    /// `SsiFragmentRenderer`: the SSI rendering strategy.
    SsiFragmentRenderer,
    "ssi"
);
