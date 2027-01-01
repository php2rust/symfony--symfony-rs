//! The constructor of `FrameworkBundle`'s `slugger` service
//! (`Resources/config/services.php`: `new AsciiSlugger(%kernel.default_locale%)`,
//! tagged `kernel.locale_aware`). Not upstream's.
//!
//! The service keeps the locale (`setLocale($locale)`, which
//! `LocaleAwareListener` calls on each request, and `getLocale()`, which
//! gives `''` without one, as upstream's); `slug()` is symfony/string's
//! `AsciiSlugger` on that locale, and gives a `UnicodeString` object. `withEmoji()` refuses all but `false`
//! (symfony/emoji is not ported).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Error;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_string::StringObject;
use symfony_string::slugger::{AsciiSlugger, SluggerInterface};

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
        .method("slug", |object, arguments| {
            let text = |i: usize| {
                arguments
                    .get(i)
                    .filter(|v| !matches!(v, Value::Null))
                    .map(|v| {
                        v.to_php_string().map_or_else(String::new, |s| {
                            String::from_utf8_lossy(s.as_bytes()).into_owned()
                        })
                    })
            };
            let slugger =
                AsciiSlugger::new(text_of(object.property("defaultLocale")).as_deref(), None);
            let slug = slugger
                .slug(
                    &text(0).unwrap_or_default(),
                    &text(1).unwrap_or_else(|| "-".to_owned()),
                    text(2).as_deref(),
                )
                .map_err(|e| Error::logic(e.to_string()))?;
            Ok(StringObject::value(slug))
        })
        .method("withEmoji", |object, arguments| {
            let emoji = arguments.first().is_none_or(Value::is_truthy);
            let slugger =
                AsciiSlugger::new(text_of(object.property("defaultLocale")).as_deref(), None);
            slugger
                .with_emoji(emoji)
                .map_err(|e| Error::logic(e.to_string()))?;
            let mut arguments = PhpArray::new();
            arguments.insert(
                Key::Int(0),
                object.property("defaultLocale").unwrap_or_default(),
            );
            Ok(ascii_slugger(&arguments))
        })
        .into_value()
}

/// A string property (`None` for null or a missing one).
fn text_of(value: Option<Value>) -> Option<String> {
    value
        .filter(|v| !matches!(v, Value::Null))
        .and_then(|v| v.to_php_string())
        .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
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
