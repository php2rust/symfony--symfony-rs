//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\AbstractStaticOption.php.
//!
//! The options are shared by every form of a type: the first option made
//! for a type (and `$vary`) is the one all later ones return. The form
//! type is any Rust object; its address is its id ([`object_id`]).
//!
//! `self::$options` is static to a PHP process, which runs one request
//! at a time; here it is static to a thread. So a form type freed on
//! another thread, whose address a new type gets, cannot give the new
//! type its options.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/AbstractStaticOption.php

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::callable::Callable;
use crate::choice_list::factory::caching_factory_decorator::{CachingFactoryDecorator, object_id};
use crate::choice_list::loader::ChoiceLoaderRef;

/// The class name.
pub const CLASS: &str =
    "Symfony\\Component\\Form\\ChoiceList\\Factory\\Cache\\AbstractStaticOption";

/// An option that `self::$options` holds.
#[derive(Clone)]
enum StaticOption {
    /// A bool, string, array or closure.
    Value(Value),
    /// A choice loader.
    Loader(ChoiceLoaderRef),
}

thread_local! {
    /// `self::$options`, of this thread.
    static OPTIONS: RefCell<HashMap<String, StaticOption>> = RefCell::new(HashMap::new());
}

/// `$option instanceof \Closure || \is_string($option) ||
/// \is_bool($option) || !\is_callable($option) ? $option : $option(...)`.
/// Only objects with `__invoke()` are callables that are not closures
/// here ([`Callable::from_value`]).
fn closure_of(option: Value) -> Value {
    let invokable = option
        .as_object()
        .is_some_and(|object| !object.class().eq_ignore_ascii_case(Closure::CLASS));
    match Callable::from_value(&option) {
        Some(callable) if invokable => {
            Callable::new(move |arguments| callable.call(arguments)).to_value()
        }
        _ => option,
    }
}

/// `new static($formType, $option, $vary)`: the option first stored for
/// `class`, the form type and `vary`, or `option`.
fn get_or_store<T: ?Sized>(
    class: &str,
    form_type: &T,
    option: StaticOption,
    vary: &Value,
) -> StaticOption {
    get_or_store_for_id(class, object_id(form_type), option, vary)
}

/// [`get_or_store`] for the form type with the id `form_type_id`.
fn get_or_store_for_id(
    class: &str,
    form_type_id: i64,
    option: StaticOption,
    vary: &Value,
) -> StaticOption {
    let hash = CachingFactoryDecorator::generate_hash(
        &Value::from(PhpArray::list([
            Value::from(class),
            Value::Int(form_type_id),
            vary.clone(),
        ])),
        "",
    );
    OPTIONS.with_borrow_mut(|options| {
        options
            .entry(hash)
            .or_insert_with(|| match option {
                StaticOption::Value(value) => StaticOption::Value(closure_of(value)),
                loader @ StaticOption::Loader(_) => loader,
            })
            .clone()
    })
}

/// `AbstractStaticOption::reset()`.
pub fn reset() {
    OPTIONS.with_borrow_mut(HashMap::clear);
}

/// The private `$option` property as `(array)` casts it.
pub(crate) fn properties(option: Value) -> PhpArray {
    let mut properties = PhpArray::new();
    properties.insert(
        php2rs_compatibility_tools::value::Key::from_bytes(format!("\0{CLASS}\0option").as_bytes()),
        option,
    );
    properties
}

/// Defines a final option class: a PHP object holding one value option.
macro_rules! value_option {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone)]
        pub struct $name {
            option: php2rs_compatibility_tools::value::Value,
        }

        impl $name {
            /// The class name.
            pub const CLASS: &'static str = concat!(
                "Symfony\\Component\\Form\\ChoiceList\\Factory\\Cache\\",
                stringify!($name)
            );

            /// `new self($formType, $option, $vary)`: `form_type` is the
            /// form type or type extension object.
            pub fn new<T: ?Sized>(
                form_type: &T,
                option: php2rs_compatibility_tools::value::Value,
                vary: &php2rs_compatibility_tools::value::Value,
            ) -> Self {
                Self {
                    option: $crate::choice_list::factory::cache::abstract_static_option::value(
                        Self::CLASS,
                        form_type,
                        option,
                        vary,
                    ),
                }
            }

            /// The option as a PHP object.
            pub fn object(self) -> php2rs_compatibility_tools::value::Value {
                php2rs_compatibility_tools::value::Value::new_object(self)
            }

            /// `getOption()`.
            pub const fn get_option(&self) -> &php2rs_compatibility_tools::value::Value {
                &self.option
            }

            /// `$value instanceof self ? $value->getOption() : null`.
            pub fn option_of(value: &php2rs_compatibility_tools::value::Value) -> Option<php2rs_compatibility_tools::value::Value> {
                value
                    .as_object()?
                    .downcast_ref::<Self>()
                    .map(|option| option.option.clone())
            }
        }

        impl php2rs_compatibility_tools::value::PhpObject for $name {
            fn class(&self) -> &str {
                Self::CLASS
            }

            fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
                $crate::choice_list::factory::cache::abstract_static_option::properties(
                    self.option.clone(),
                )
            }

            fn instance_of(&self, class: &str) -> bool {
                class.eq_ignore_ascii_case(Self::CLASS)
                    || class.eq_ignore_ascii_case(
                        $crate::choice_list::factory::cache::abstract_static_option::CLASS,
                    )
            }
        }
    };
}

pub(crate) use value_option;

/// `new static($formType, $option, $vary)` for a value option: the
/// value first stored.
pub(crate) fn value<T: ?Sized>(class: &str, form_type: &T, option: Value, vary: &Value) -> Value {
    match get_or_store(class, form_type, StaticOption::Value(option), vary) {
        StaticOption::Value(option) => option,
        // The class is part of the hash: a value class never gets a loader.
        StaticOption::Loader(_) => Value::Null,
    }
}

/// `new ChoiceLoader($formType, $loader, $vary)`: the loader first
/// stored.
pub(crate) fn loader<T: ?Sized>(
    class: &str,
    form_type: &T,
    loader: ChoiceLoaderRef,
    vary: &Value,
) -> ChoiceLoaderRef {
    loader_for_id(class, object_id(form_type), loader, vary)
}

/// [`loader`] for the form type with the id `form_type_id`
/// ([`object_id`]).
pub(crate) fn loader_for_id(
    class: &str,
    form_type_id: i64,
    loader: ChoiceLoaderRef,
    vary: &Value,
) -> ChoiceLoaderRef {
    match get_or_store_for_id(
        class,
        form_type_id,
        StaticOption::Loader(Arc::clone(&loader)),
        vary,
    ) {
        StaticOption::Loader(stored) => stored,
        // The class is part of the hash: the loader class never gets a value.
        StaticOption::Value(_) => loader,
    }
}
