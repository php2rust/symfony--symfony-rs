//! The bags of a session as PHP objects: what `getBag()`, `getFlashBag()`
//! and `getMetadataBag()` of a session object give. Each object has the
//! methods of its interface and those of `SessionBagInterface`, but
//! `initialize()`, which only the storage of the session calls.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::exception::Result;
use crate::request_object::thrown;
use crate::session::attribute::attribute_bag_interface::AttributeBagInterface;
use crate::session::flash::flash_bag_interface::FlashBagInterface;
use crate::session::session_bag_interface::SessionBagInterface;
use crate::session::storage::metadata_bag::MetadataBag;
use crate::session_object::{array, lifetime, text};

/// `SessionBagInterface::class`.
const SESSION_BAG_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\SessionBagInterface";
/// `FlashBagInterface::class`.
const FLASH_BAG_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Flash\\FlashBagInterface";
/// `AttributeBagInterface::class`.
const ATTRIBUTE_BAG_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Attribute\\AttributeBagInterface";
/// `MetadataBag::class`.
const METADATA_BAG: &str = "Symfony\\Component\\HttpFoundation\\Session\\Storage\\MetadataBag";

/// The methods of `SessionBagInterface`.
const BAG_METHODS: [&str; 3] = ["getName", "getStorageKey", "clear"];

type Call = Option<std::result::Result<Value, Thrown>>;

/// The object of a bag that `$session->getBag($name)` gives.
pub(crate) fn bag_value(bag: Arc<dyn SessionBagInterface>) -> Value {
    if let Some(bag) = Arc::clone(&bag).into_flash_bag() {
        return Value::new_object(FlashBagObject(bag));
    }
    if let Some(bag) = Arc::clone(&bag).into_attribute_bag() {
        return Value::new_object(AttributeBagObject(bag));
    }
    Value::new_object(BagObject(bag))
}

/// The object of the metadata bag of a session.
pub(crate) fn metadata_bag_value(bag: Arc<MetadataBag>) -> Value {
    Value::new_object(MetadataBagObject(bag))
}

/// `$bag->$name()` for the methods of `SessionBagInterface`.
fn call_bag(bag: &(impl SessionBagInterface + ?Sized), name: &str) -> Option<Result<Value>> {
    Some(match name {
        "getname" => Ok(bag.get_name().into()),
        "getstoragekey" => Ok(bag.get_storage_key().into()),
        "clear" => bag.clear(),
        _ => return None,
    })
}

/// The names of the methods, with those of `SessionBagInterface`.
fn with_bag_methods(own: &[&str]) -> Vec<String> {
    let all = own.iter().chain(&BAG_METHODS);
    all.map(|&method| method.to_owned()).collect()
}

fn is_one_of(class: &str, known: &[&str]) -> bool {
    let class = class.trim_start_matches('\\');
    known.iter().any(|known| known.eq_ignore_ascii_case(class))
}

fn null(_: ()) -> Value {
    Value::Null
}

/// The flash bag of a session.
pub struct FlashBagObject(Arc<dyn FlashBagInterface>);

impl FlashBagObject {
    /// The object of `bag`.
    #[must_use]
    pub fn new(bag: Arc<dyn FlashBagInterface>) -> Self {
        Self(bag)
    }

    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value>> {
        let kind = text(arguments, 0);
        let argument = arguments.get(1).cloned().unwrap_or_default();
        Some(match name {
            "add" => self.0.add(&kind, argument).map(null),
            "set" => self.0.set(&kind, argument).map(null),
            "peek" => self.0.peek(&kind, array(arguments, 1)).map(Value::Array),
            "peekall" => self.0.peek_all().map(Value::Array),
            "get" => self.0.get(&kind, array(arguments, 1)).map(Value::Array),
            "all" => self.0.all().map(Value::Array),
            "setall" => self.0.set_all(array(arguments, 0)).map(null),
            "has" => self.0.has(&kind).map(Value::Bool),
            "keys" => self.0.keys().map(|keys| Value::Array(PhpArray::list(keys))),
            _ => return call_bag(&*self.0, name),
        })
    }
}

impl std::fmt::Debug for FlashBagObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FlashBagObject").finish_non_exhaustive()
    }
}

impl PhpObject for FlashBagObject {
    fn class(&self) -> &'static str {
        FLASH_BAG_INTERFACE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        with_bag_methods(&[
            "add", "set", "peek", "peekAll", "get", "all", "setAll", "has", "keys",
        ])
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Call {
        self.call(&name.to_ascii_lowercase(), arguments)
            .map(|result| result.map_err(|error| thrown(&error)))
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[FLASH_BAG_INTERFACE, SESSION_BAG_INTERFACE])
    }
}

/// An attribute bag of a session.
#[derive(Debug)]
struct AttributeBagObject(Arc<dyn AttributeBagInterface>);

impl AttributeBagObject {
    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value>> {
        let key = text(arguments, 0);
        let argument = arguments.get(1).cloned().unwrap_or_default();
        Some(match name {
            "has" => Ok(self.0.has(&key).into()),
            "get" => self.0.get(&key, argument),
            "set" => self.0.set(&key, argument).map(null),
            "all" => self.0.all().map(Value::Array),
            "replace" => self.0.replace(&array(arguments, 0)).map(null),
            "remove" => Ok(self.0.remove(&key)),
            _ => return call_bag(&*self.0, name),
        })
    }
}

impl PhpObject for AttributeBagObject {
    fn class(&self) -> &'static str {
        ATTRIBUTE_BAG_INTERFACE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        with_bag_methods(&["has", "get", "set", "all", "replace", "remove"])
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Call {
        self.call(&name.to_ascii_lowercase(), arguments)
            .map(|result| result.map_err(|error| thrown(&error)))
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[ATTRIBUTE_BAG_INTERFACE, SESSION_BAG_INTERFACE])
    }
}

/// Another bag of a session.
#[derive(Debug)]
struct BagObject(Arc<dyn SessionBagInterface>);

impl PhpObject for BagObject {
    fn class(&self) -> &'static str {
        SESSION_BAG_INTERFACE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        with_bag_methods(&[])
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Call {
        call_bag(&*self.0, &name.to_ascii_lowercase())
            .map(|result| result.map_err(|error| thrown(&error)))
    }
}

/// The metadata bag of a session.
#[derive(Debug)]
struct MetadataBagObject(Arc<MetadataBag>);

impl MetadataBagObject {
    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value>> {
        Some(match name {
            "getcreated" => self.0.get_created().map(Value::Int),
            "getlastused" => self.0.get_last_used().map(Value::Int),
            "getlifetime" => self.0.get_lifetime().map(Value::Int),
            "stampnew" => {
                self.0.stamp_new(lifetime(arguments, 0));
                Ok(Value::Null)
            }
            "setname" => {
                self.0.set_name(text(arguments, 0));
                Ok(Value::Null)
            }
            _ => return call_bag(&*self.0, name),
        })
    }
}

impl PhpObject for MetadataBagObject {
    fn class(&self) -> &'static str {
        METADATA_BAG
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        with_bag_methods(&[
            "getCreated",
            "getLastUsed",
            "getLifetime",
            "stampNew",
            "setName",
        ])
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Call {
        self.call(&name.to_ascii_lowercase(), arguments)
            .map(|result| result.map_err(|error| thrown(&error)))
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[METADATA_BAG, SESSION_BAG_INTERFACE])
    }
}
