//! The constructor of `FrameworkBundle`'s `slugger` service
//! (`Resources/config/services.php`: `new AsciiSlugger(%kernel.default_locale%)`,
//! tagged `kernel.locale_aware`). Not upstream's.
//!
//! symfony/string's `AsciiSlugger` is not ported (its transliteration
//! needs ICU's transliterators). The service keeps what
//! `LocaleAwareListener` uses on each request: the locale
//! (`setLocale($locale)`, and `getLocale()`, which gives `''` without one,
//! as upstream's). Its `slug()` and `withEmoji()` are refused with a
//! `LogicException`.
//!
//! Upstream: none

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Error;
use symfony_dependency_injection::service_object::ServiceObject;

/// `Symfony\Component\String\Slugger\AsciiSlugger`.
pub const ASCII_SLUGGER: &str = "Symfony\\Component\\String\\Slugger\\AsciiSlugger";

/// The interfaces an `AsciiSlugger` implements.
const INTERFACES: [&str; 2] = [
    "Symfony\\Component\\String\\Slugger\\SluggerInterface",
    "Symfony\\Contracts\\Translation\\LocaleAwareInterface",
];

/// `new AsciiSlugger($defaultLocale)`.
fn ascii_slugger(arguments: &PhpArray) -> Value {
    let default_locale = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("defaultLocale")))
        .cloned()
        .unwrap_or_default();
    let not_ported = |method: &str| {
        let message = format!("{ASCII_SLUGGER}::{method}() is not ported.");
        move |_: &ServiceObject, _: &[Value]| -> symfony_dependency_injection::Result<Value> {
            Err(Error::logic(message.clone()))
        }
    };
    let mut slugger = ServiceObject::new(ASCII_SLUGGER);
    for interface in INTERFACES {
        slugger = slugger.implements(interface);
    }
    slugger
        .with_property("defaultLocale", default_locale)
        .method("setLocale", |object, arguments| {
            let locale = arguments.first().cloned().unwrap_or_default();
            object.set_property("defaultLocale", locale);
            Ok(Value::Null)
        })
        .method("getLocale", |object, _| {
            Ok(match object.property("defaultLocale") {
                None | Some(Value::Null) => Value::from(""),
                Some(locale) => locale,
            })
        })
        .method("slug", not_ported("slug"))
        .method("withEmoji", not_ported("withEmoji"))
        .into_value()
}

/// Declares to `registry` the constructor of `AsciiSlugger`.
pub fn register_classes(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(ASCII_SLUGGER)
        .map_or_else(
            || ClassMetadata::class(ASCII_SLUGGER).with_interfaces(&INTERFACES),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| Ok(ascii_slugger(arguments)));
    registry.add_class(metadata);
}
