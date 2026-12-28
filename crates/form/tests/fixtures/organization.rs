//! Port of Tests/Fixtures/Organization.php.
//!
//! Upstream: symfony/form Tests/Fixtures/Organization.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// `Organization::class`.
pub const ORGANIZATION: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\Organization";

/// The class of `Organization`.
static CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(ORGANIZATION)
        .property(PropertyInfo::new("authors"))
        .method(
            MethodInfo::new("__construct")
                .parameter(ParameterInfo::new("authors").optional(Value::Array(PhpArray::new()))),
        )
        .method(MethodInfo::new("getAuthors"))
        .method(MethodInfo::new("addAuthor").parameter(ParameterInfo::new("author")))
        .method(MethodInfo::new("removeAuthor").parameter(ParameterInfo::new("author")))
});

/// `Organization`: a public `authors` list with an adder and a remover.
#[derive(Debug)]
pub struct Organization {
    store: PropertyStore,
}

impl Organization {
    /// `new Organization($authors)`.
    pub fn object(authors: PhpArray) -> Value {
        let store = PropertyStore::new(&CLASS);
        store.set("authors", Value::Array(authors));
        Value::new_object(Self { store })
    }

    /// Declares the class for `new Organization()` and in the class table
    /// (`property_exists()` of the validator).
    pub fn register() {
        if symfony_type_info::class_table::get(ORGANIZATION).is_none() {
            symfony_type_info::class_table::declare_class(CLASS.clone());
        }
        php2rs_rustfony_form::php::register_class(ORGANIZATION, || Self::object(PhpArray::new()));
    }

    /// `$this->authors`.
    fn authors(&self) -> PhpArray {
        match self.store.get("authors") {
            Some(Value::Array(authors)) => authors,
            _ => PhpArray::new(),
        }
    }
}

impl PhpObject for Organization {
    fn class(&self) -> &'static str {
        ORGANIZATION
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
        ["__construct", "getAuthors", "addAuthor", "removeAuthor"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let author = arguments.first().cloned().unwrap_or(Value::Null);
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getauthors" => Value::Array(self.authors()),
            "addauthor" => {
                let mut authors = self.authors();
                if authors.push(author).is_err() {
                    return Some(Err(Thrown::new(
                        "Error",
                        "Cannot add element to the array as the next element is already occupied",
                        0,
                    )));
                }
                self.store.set("authors", Value::Array(authors));
                Value::Null
            }
            "removeauthor" => {
                // `array_search($author, $this->authors, true)` then
                // `array_splice($this->authors, $key, 1)`: a list again.
                let authors = self.authors();
                if authors.values().any(|a| *a == author) {
                    let mut removed = false;
                    let kept = authors.values().filter(|a| {
                        if !removed && **a == author {
                            removed = true;
                            return false;
                        }
                        true
                    });
                    let kept = PhpArray::list(kept.cloned());
                    self.store.set("authors", Value::Array(kept));
                }
                Value::Null
            }
            _ => return None,
        }))
    }
}
