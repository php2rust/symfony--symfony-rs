//! Port of Tests/Fixtures/Author.php, AbstractAuthor.php and
//! AuthorInterface.php.
//!
//! Upstream: symfony/form Tests/Fixtures/Author.php Tests/Fixtures/AbstractAuthor.php Tests/Fixtures/AuthorInterface.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};

/// `Author::class`.
pub const AUTHOR: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\Author";
/// `AbstractAuthor::class`.
pub const ABSTRACT_AUTHOR: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\AbstractAuthor";
/// `AuthorInterface::class`.
pub const AUTHOR_INTERFACE: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\AuthorInterface";

/// The class of `Author`.
static CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    let private = |name| PropertyInfo::new(name).visibility(Visibility::Private);
    let private_method = |name| MethodInfo::new(name).visibility(Visibility::Private);
    let setter = |name, parameter| MethodInfo::new(name).parameter(ParameterInfo::new(parameter));
    ClassInfo::new(AUTHOR)
        .property(PropertyInfo::new("firstName"))
        .property(private("lastName"))
        .property(private("australian"))
        .property(PropertyInfo::new("child"))
        .property(private("readPermissions"))
        .property(private("privateProperty"))
        .method(
            MethodInfo::new("__construct")
                .parameter(ParameterInfo::new("firstName").optional(Value::Null))
                .parameter(ParameterInfo::new("lastName").optional(Value::Null)),
        )
        .method(setter("setLastName", "lastName"))
        .method(MethodInfo::new("getLastName"))
        .method(private_method("getPrivateGetter"))
        .method(setter("setAustralian", "australian"))
        .method(MethodInfo::new("isAustralian"))
        .method(setter("setReadPermissions", "bool"))
        .method(MethodInfo::new("hasReadPermissions"))
        .method(private_method("isPrivateIsser"))
        .method(MethodInfo::new("getPrivateSetter"))
        .method(private_method("setPrivateSetter").parameter(ParameterInfo::new("data")))
});

/// `Author`: public `firstName` and `child`; the other properties through
/// their accessors.
#[derive(Debug)]
pub struct Author {
    store: PropertyStore,
}

impl Author {
    /// `new Author()`.
    pub fn object() -> Value {
        Value::new_object(Self {
            store: PropertyStore::new(&CLASS),
        })
    }

    /// Declares the classes for `class_exists()` and `new Author()`, and
    /// `Author` in the class table (`property_exists()` of the validator).
    pub fn register() {
        if symfony_type_info::class_table::get(AUTHOR).is_none() {
            symfony_type_info::class_table::declare_class(CLASS.clone());
        }
        php2rs_rustfony_form::php::register_class(AUTHOR, Self::object);
        php2rs_rustfony_form::php::declare_class(ABSTRACT_AUTHOR);
        php2rs_rustfony_form::php::declare_class(AUTHOR_INTERFACE);
    }

    /// `$author->$name`, read from outside: a public property.
    pub fn get(author: &Value, name: &str) -> Value {
        author
            .as_object()
            .and_then(|a| a.property_store().and_then(|s| s.get(name)))
            .unwrap_or(Value::Null)
    }

    /// `$author->$name = $value`.
    pub fn set(author: &Value, name: &str, value: Value) {
        if let Some(store) = author.as_object().and_then(|a| a.property_store()) {
            store.set(name, value);
        }
    }
}

impl PhpObject for Author {
    fn deep_clone(&self, cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        let store = PropertyStore::new(&CLASS);
        for (key, value) in cloner.array(&self.store.to_array())?.iter() {
            if let Key::Str(name) = key {
                store.set_bytes(name.as_bytes(), value.clone());
            }
        }
        Ok(php2rs_compatibility_tools::value::value::new_object(Self {
            store,
        }))
    }

    fn class(&self) -> &'static str {
        AUTHOR
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CLASS)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "setLastName",
            "getLastName",
            "setAustralian",
            "isAustralian",
            "setReadPermissions",
            "hasReadPermissions",
            "getPrivateSetter",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = || arguments.first().cloned().unwrap_or(Value::Null);
        let get = |property| self.store.get(property).unwrap_or(Value::Null);
        let set = |property| {
            self.store.set(property, argument());
            Value::Null
        };
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "setlastname" => set("lastName"),
            "getlastname" => get("lastName"),
            "setaustralian" => set("australian"),
            "isaustralian" => get("australian"),
            "setreadpermissions" => set("readPermissions"),
            "hasreadpermissions" => get("readPermissions"),
            "getprivatesetter" => Value::Null,
            _ => return None,
        }))
    }
}
