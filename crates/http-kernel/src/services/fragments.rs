//! The constructors of the ESI, SSI and hinclude fragment renderers, of
//! `SurrogateListener` (`esi_listener`, `ssi_listener`),
//! `AddRequestFormatsListener` and `NotTaggedControllerValueResolver`.
//!
//! A surrogate is a [`Service`] of an `Arc<dyn SurrogateInterface>`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::Service;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::declare_subscriber;

use super::{
    ValueResolverObject, add, argument, psr_container_of, string, subscriber, type_error,
    uri_signer_argument,
};
use crate::add_request_formats_listener::{self, AddRequestFormatsListener};
use crate::exception::Throwable;
use crate::fragment::{
    EsiFragmentRenderer, FragmentRendererInterface, FragmentRendererObject,
    HIncludeFragmentRenderer, LazyUriSigner, SsiFragmentRenderer, TemplateEngine,
};
use crate::http_cache::SurrogateInterface;
use crate::not_tagged_controller_value_resolver::NotTaggedControllerValueResolver;
use crate::surrogate_listener::{self, SurrogateListener};

/// `Symfony\Component\HttpKernel\Fragment\EsiFragmentRenderer`.
pub const ESI_FRAGMENT_RENDERER: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\EsiFragmentRenderer";
/// `Symfony\Component\HttpKernel\Fragment\SsiFragmentRenderer`.
pub const SSI_FRAGMENT_RENDERER: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\SsiFragmentRenderer";
/// `Symfony\Component\HttpKernel\Fragment\HIncludeFragmentRenderer`.
pub const HINCLUDE_FRAGMENT_RENDERER: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\HIncludeFragmentRenderer";

const SURROGATE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\SurrogateInterface";

/// The `?SurrogateInterface $surrogate` argument `position` of `class`'s
/// constructor.
///
/// # Errors
///
/// PHP's `TypeError` for another value.
pub fn surrogate_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> Result<Option<Arc<dyn SurrogateInterface>>> {
    match argument(arguments, position, "surrogate") {
        Value::Null => Ok(None),
        given => Service::<Arc<dyn SurrogateInterface>>::of(&given)
            .map(|surrogate| Some(Arc::clone(surrogate)))
            .ok_or_else(|| {
                type_error(
                    class,
                    position,
                    "surrogate",
                    &format!("?{SURROGATE_INTERFACE}"),
                    &given,
                )
            }),
    }
}

/// The `twig` service as the hinclude renderer reads it.
struct TwigService(Value);

impl TwigService {
    fn call(
        object: &Value,
        method: &str,
        arguments: &[Value],
    ) -> std::result::Result<Value, Throwable> {
        let called = match object {
            Value::Object(object) => object.call_method(method, arguments),
            _ => None,
        };
        match called {
            Some(result) => result.map_err(|e| -> Throwable { Arc::new(e) }),
            None => Err(Arc::new(php2rs_compatibility_tools::value::Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::{method}()",
                    object.debug_type()
                ),
                0,
            ))),
        }
    }
}

impl TemplateEngine for TwigService {
    fn exists(&self, name: &[u8]) -> bool {
        Self::call(&self.0, "getLoader", &[])
            .and_then(|loader| {
                Self::call(&loader, "exists", &[Value::String(PhpString::from(name))])
            })
            .is_ok_and(|exists| exists.is_truthy())
    }

    fn render(&self, name: &[u8]) -> std::result::Result<PhpString, Throwable> {
        Self::call(&self.0, "render", &[Value::String(PhpString::from(name))])
            .map(|content| string(&content))
    }
}

/// `?UriSigner $signer`.
fn signer(arguments: &PhpArray, class: &'static str, position: i64) -> Option<LazyUriSigner> {
    (!argument(arguments, position, "signer").is_null())
        .then(|| uri_signer_argument(arguments, class, position, "signer"))
}

/// `new ...FragmentRenderer($surrogate, $inlineStrategy, $signer)`.
type NewSurrogateRenderer<R> = fn(
    Option<Arc<dyn SurrogateInterface>>,
    Arc<dyn FragmentRendererInterface>,
    Option<LazyUriSigner>,
) -> R;

/// Declares the constructor of a surrogate renderer.
fn add_surrogate_renderer<R: FragmentRendererInterface + 'static>(
    registry: &mut ClassRegistry,
    class: &'static str,
    new: NewSurrogateRenderer<R>,
) {
    add(registry, class, move |arguments| {
        let inline = argument(arguments, 1, "inlineStrategy");
        let inline = FragmentRendererObject::of(&inline).ok_or_else(|| {
            type_error(
                class,
                1,
                "inlineStrategy",
                "Symfony\\Component\\HttpKernel\\Fragment\\FragmentRendererInterface",
                &inline,
            )
        })?;
        Ok(FragmentRendererObject::value(Arc::new(new(
            surrogate_argument(arguments, class, 0)?,
            inline,
            signer(arguments, class, 2),
        ))))
    });
}

/// `AddRequestFormatsListener`'s `$formats`: format => MIME types.
fn formats(value: &Value) -> Vec<(PhpString, Vec<PhpString>)> {
    value.as_array().map_or_else(Vec::new, |formats| {
        formats
            .iter()
            .map(|(format, mime_types)| {
                let format = match format {
                    Key::Int(format) => PhpString::from(format.to_string()),
                    Key::Str(format) => format.clone(),
                };
                let mime_types = match mime_types {
                    Value::Array(types) => types.values().map(string).collect(),
                    mime_type => vec![string(mime_type)],
                };
                (format, mime_types)
            })
            .collect()
    })
}

/// Declares these constructors to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add_surrogate_renderer(
        registry,
        ESI_FRAGMENT_RENDERER,
        EsiFragmentRenderer::with_lazy_signer,
    );
    add_surrogate_renderer(
        registry,
        SSI_FRAGMENT_RENDERER,
        SsiFragmentRenderer::with_lazy_signer,
    );
    add(registry, HINCLUDE_FRAGMENT_RENDERER, |arguments| {
        let twig = argument(arguments, 0, "twig");
        let twig =
            (!twig.is_null()).then(|| Arc::new(TwigService(twig)) as Arc<dyn TemplateEngine>);
        let text = |position, name| {
            let value = argument(arguments, position, name);
            (!value.is_null()).then(|| string(&value))
        };
        Ok(FragmentRendererObject::value(Arc::new(
            HIncludeFragmentRenderer::with_lazy_signer(
                twig,
                signer(arguments, HINCLUDE_FRAGMENT_RENDERER, 1),
                text(2, "globalDefaultTemplate"),
                text(3, "charset"),
            ),
        )))
    });
    add(registry, surrogate_listener::CLASS, |arguments| {
        let surrogate = surrogate_argument(arguments, surrogate_listener::CLASS, 0)?;
        Ok(subscriber(SurrogateListener::new(surrogate)))
    });
    declare_subscriber(
        registry,
        surrogate_listener::CLASS,
        SurrogateListener::get_subscribed_events(),
    );
    add(registry, add_request_formats_listener::CLASS, |arguments| {
        let formats = formats(&argument(arguments, 0, "formats"));
        Ok(subscriber(AddRequestFormatsListener::new(formats)))
    });
    declare_subscriber(
        registry,
        add_request_formats_listener::CLASS,
        AddRequestFormatsListener::get_subscribed_events(),
    );
    add(
        registry,
        NotTaggedControllerValueResolver::CLASS,
        |arguments| {
            let container = argument(arguments, 0, "container");
            let locator = psr_container_of(&container).ok_or_else(|| {
                type_error(
                    NotTaggedControllerValueResolver::CLASS,
                    0,
                    "container",
                    "Psr\\Container\\ContainerInterface",
                    &container,
                )
            })?;
            Ok(ValueResolverObject::value(
                NotTaggedControllerValueResolver::new(locator),
            ))
        },
    );
}
