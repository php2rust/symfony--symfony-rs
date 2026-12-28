//! Port of Symfony\Component\Validator\Mapping\Loader\StaticMethodLoader.php:
//! calls a static method of the class (`loadValidatorMetadata()` by
//! default) with its metadata.
//!
//! PHP calls the method by reflection. Here a program registers the body
//! of each such static method with [`register`]; the class table says
//! that the method exists, whether it is static, and which class declares
//! it. A method registered with [`register_abstract`] (or not registered)
//! is abstract: it has no body to call.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/StaticMethodLoader.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::reflection::Binding;
use symfony_type_info::class_table::{self, ClassKind};

use crate::exception::{Class, Error};
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::loader::LoaderInterface;

/// The body of a static loader method: `public static function
/// loadValidatorMetadata(ClassMetadata $metadata)`.
pub type StaticLoaderBody = Arc<dyn Fn(&mut ClassMetadata) -> Result<(), Error> + Send + Sync>;

#[derive(Clone)]
enum Body {
    Concrete(StaticLoaderBody),
    Abstract,
}

static BODIES: LazyLock<RwLock<HashMap<(String, String), Body>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn key(class: &str, method: &str) -> (String, String) {
    (
        class.trim_start_matches('\\').to_ascii_lowercase(),
        method.to_ascii_lowercase(),
    )
}

/// Registers the body of the static method `class::method`.
pub fn register(
    class: &str,
    method: &str,
    body: impl Fn(&mut ClassMetadata) -> Result<(), Error> + Send + Sync + 'static,
) {
    BODIES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class, method), Body::Concrete(Arc::new(body)));
}

/// Registers `class::method` as an abstract method.
pub fn register_abstract(class: &str, method: &str) {
    BODIES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class, method), Body::Abstract);
}

fn body(class: &str, method: &str) -> Option<StaticLoaderBody> {
    match BODIES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(class, method))
    {
        Some(Body::Concrete(body)) => Some(body.clone()),
        Some(Body::Abstract) | None => None,
    }
}

/// `StaticMethodLoader`.
#[derive(Debug, Clone)]
pub struct StaticMethodLoader {
    method_name: String,
}

impl Default for StaticMethodLoader {
    fn default() -> Self {
        Self::new("loadValidatorMetadata")
    }
}

impl StaticMethodLoader {
    /// `new StaticMethodLoader($methodName)`.
    pub fn new(method_name: &str) -> Self {
        Self {
            method_name: method_name.to_owned(),
        }
    }
}

impl LoaderInterface for StaticMethodLoader {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        let Some(entry) = class_table::get(metadata.get_class_name()) else {
            return Ok(false);
        };
        if entry.kind == ClassKind::Interface {
            return Ok(false);
        }
        let Some(method) = entry.info.get_method(&self.method_name) else {
            return Ok(false);
        };
        let Some(body) = body(&method.class, &method.name) else {
            // An abstract method.
            return Ok(false);
        };
        if method.binding != Binding::Static {
            return Err(Error::new(
                Class::Mapping,
                format!(
                    "The method \"{}::{}()\" should be static.",
                    entry.info.name, self.method_name
                ),
            ));
        }
        if !method.class.eq_ignore_ascii_case(&entry.info.name) {
            return Ok(false);
        }
        body(metadata)?;
        Ok(true)
    }
}
