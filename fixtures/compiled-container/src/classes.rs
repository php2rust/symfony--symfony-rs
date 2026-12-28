//! The fixture application's classes, as the class registry holds them:
//! the Rust code of each constructor, method and static factory method.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, PropertyMetadata,
};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::{ServiceLocator, ServiceObject};

/// Argument `i` of a call, or `null`.
fn arg(arguments: &[Value], i: usize) -> Value {
    arguments.get(i).cloned().unwrap_or_default()
}

/// Constructor argument `i`, or `null`.
fn constructor_arg(arguments: &PhpArray, i: i64) -> Value {
    arguments.get(&Key::Int(i)).cloned().unwrap_or_default()
}

/// A public property with a default value.
fn property(name: &str, default: Value) -> PropertyMetadata {
    PropertyMetadata {
        name: name.to_owned(),
        default: Some(default),
        ..PropertyMetadata::default()
    }
}

/// `App\Clock`: immutable, `withZone()` returns a copy.
fn clock(zone: Value) -> Value {
    ServiceObject::new("App\\Clock")
        .with_property("zone", zone)
        .method("withZone", |_, arguments| Ok(clock(arg(arguments, 0))))
        .into_value()
}

fn newsletter(arguments: &PhpArray) -> Value {
    ServiceObject::new("App\\Newsletter")
        .with_property("mailer", constructor_arg(arguments, 0))
        .with_property("tags", Value::Array(PhpArray::new()))
        .with_property("logger", Value::Null)
        .with_property("configured", Value::Bool(false))
        .method("addTag", |this, arguments| {
            let mut tags = match this.property("tags") {
                Some(Value::Array(tags)) => tags,
                _ => PhpArray::new(),
            };
            let _ = tags.push(arg(arguments, 0));
            this.set_property("tags", Value::Array(tags));
            Ok(Value::Null)
        })
        .method("setLogger", |this, arguments| {
            this.set_property("logger", arg(arguments, 0));
            Ok(Value::Null)
        })
        .into_value()
}

/// Adds the fixture's classes to `registry`.
pub fn register(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class("App\\Transport").with_property(property("host", Value::Null)),
        )
        .add_class(ClassMetadata::class("App\\Logger"))
        .add_class(
            ClassMetadata::class("App\\Mailer").with_constructor(|arguments| {
                Ok(ServiceObject::new("App\\Mailer")
                    .with_property("transport", constructor_arg(arguments, 0))
                    .with_property("logger", constructor_arg(arguments, 1))
                    .with_property("from", constructor_arg(arguments, 2))
                    .with_property("discount", constructor_arg(arguments, 3))
                    .into_value())
            }),
        )
        .add_class(
            ClassMetadata::class("App\\Newsletter")
                .with_constructor(|arguments| Ok(newsletter(arguments))),
        )
        .add_class(
            ClassMetadata::class("App\\NewsletterConfigurator").with_constructor(|_| {
                Ok(ServiceObject::new("App\\NewsletterConfigurator")
                    .method("configure", |_, arguments| {
                        if let Some(newsletter) = arguments.first().and_then(
                            symfony_dependency_injection::object::downcast::<ServiceObject>,
                        ) {
                            newsletter.set_property("configured", Value::Bool(true));
                        }
                        Ok(Value::Null)
                    })
                    .into_value())
            }),
        )
        .add_class(ClassMetadata::class("App\\Counter"))
        .add_class(clock_class())
        .add_class(
            ClassMetadata::class("App\\ClockFactory").with_method(
                MethodMetadata::public("create")
                    .with_static(true)
                    .with_implementation(|arguments| Ok(clock(constructor_arg(arguments, 0)))),
            ),
        )
        .add_class(ClassMetadata::class("App\\OldService"))
        .add_class(heavy_class())
        .add_class(
            ClassMetadata::class("App\\Greeter").with_constructor(|arguments| {
                Ok(ServiceObject::new("App\\Greeter")
                    .with_property("name", constructor_arg(arguments, 0))
                    .with_property("greeting", constructor_arg(arguments, 1))
                    .into_value())
            }),
        )
        .add_class(
            ClassMetadata::class("App\\MailerUser").with_constructor(|arguments| {
                let mailer = constructor_arg(arguments, 0);
                let missing = constructor_arg(arguments, 1);
                Ok(ServiceObject::new("App\\MailerUser")
                    // $this->mailer = $mailer(): the closure runs on demand.
                    .method("mailer", move |_, _| invoke(&mailer))
                    .method("missing", move |_, _| invoke(&missing))
                    .into_value())
            }),
        )
        .add_class(
            ClassMetadata::class("App\\Chain").with_constructor(|arguments| {
                let services = constructor_arg(arguments, 0);
                Ok(ServiceObject::new("App\\Chain")
                    // iterator_to_array($this->services) and count($this->services).
                    .method("all", move |_, _| {
                        let Some(generator) = symfony_dependency_injection::object::downcast::<
                            RewindableGenerator,
                        >(&services) else {
                            return Ok(Value::Null);
                        };
                        let mut all = PhpArray::new();
                        for item in generator.get_iterator() {
                            let (key, value) = item?;
                            let key = key.to_php_string().unwrap_or_default();
                            all.insert(Key::from_bytes(key.as_bytes()), value);
                        }
                        all.insert("count", Value::Int(generator.count()?));
                        Ok(Value::Array(all))
                    })
                    .into_value())
            }),
        )
        .add_class(
            ClassMetadata::class("App\\Registry")
                .with_constructor(|arguments| Ok(locator_user(constructor_arg(arguments, 0)))),
        );
}

/// `App\Clock`'s class: its methods are what a lazy proxy of it has.
fn clock_class() -> ClassMetadata {
    ClassMetadata::class("App\\Clock").with_method(MethodMetadata::public("withZone"))
}

/// `App\Heavy`: a lazy service, `name()` gives its constructor's argument.
fn heavy_class() -> ClassMetadata {
    ClassMetadata::class("App\\Heavy")
        .with_method(MethodMetadata::public("name"))
        .with_constructor(|arguments| {
            Ok(ServiceObject::new("App\\Heavy")
                .with_property("name", constructor_arg(arguments, 0))
                .method("name", |this, _| {
                    Ok(this.property("name").unwrap_or_default())
                })
                .into_value())
        })
}

/// `App\Registry`:`$this->locator->get($id)` and `->has($id)`.
fn locator_user(locator: Value) -> Value {
    let has = locator.clone();
    ServiceObject::new("App\\Registry")
        .method("get", move |_, arguments| {
            let id = arg(arguments, 0).to_php_string().unwrap_or_default();
            match downcast::<ServiceLocator>(&locator) {
                Some(locator) => locator.get(&id.to_string_lossy()),
                None => Ok(Value::Null),
            }
        })
        .method("has", move |_, arguments| {
            let id = arg(arguments, 0).to_php_string().unwrap_or_default();
            Ok(Value::Bool(
                downcast::<ServiceLocator>(&has).is_some_and(|l| l.has(&id.to_string_lossy())),
            ))
        })
        .into_value()
}

/// `$closure()` of a service closure.
fn invoke(closure: &Value) -> symfony_dependency_injection::Result<Value> {
    match Closure::from_value(closure) {
        Some(closure) => closure.invoke(&[]),
        None => Ok(Value::Null),
    }
}
