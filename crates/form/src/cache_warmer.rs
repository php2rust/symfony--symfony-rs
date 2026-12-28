//! Port of Symfony\Component\Form\CacheWarmer\TypeInfoFormTypeGuesserCacheWarmer.php:
//! guesses the form types of the fields of the data classes when the cache
//! is warmed up.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form CacheWarmer/TypeInfoFormTypeGuesserCacheWarmer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_cache::ArrayAdapter;
use symfony_cache::cache_warmer::abstract_php_file_cache_warmer as php_file;
use symfony_type_info::type_resolver::TypeResolverInterface;

use crate::form_type_guesser_interface::FormTypeGuesserInterface as _;
use crate::type_info_form_type_guesser::TypeInfoFormTypeGuesser;

/// `TypeInfoFormTypeGuesserCacheWarmer::class`.
pub const TYPE_INFO_FORM_TYPE_GUESSER_CACHE_WARMER: &str =
    "Symfony\\Component\\Form\\CacheWarmer\\TypeInfoFormTypeGuesserCacheWarmer";

/// The classes that the warmer is an instance of.
const TYPES: [&str; 3] = [
    TYPE_INFO_FORM_TYPE_GUESSER_CACHE_WARMER,
    php_file::ABSTRACT_PHP_FILE_CACHE_WARMER,
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface",
];

/// `final class TypeInfoFormTypeGuesserCacheWarmer extends
/// AbstractPhpFileCacheWarmer` (internal).
pub struct TypeInfoFormTypeGuesserCacheWarmer {
    fields: Vec<(String, Vec<String>)>,
    php_array_file: String,
    type_resolver: Option<Arc<dyn TypeResolverInterface>>,
}

impl std::fmt::Debug for TypeInfoFormTypeGuesserCacheWarmer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TypeInfoFormTypeGuesserCacheWarmer")
            .field("fields", &self.fields)
            .field("php_array_file", &self.php_array_file)
            .finish_non_exhaustive()
    }
}

impl TypeInfoFormTypeGuesserCacheWarmer {
    /// `new TypeInfoFormTypeGuesserCacheWarmer($fields, $phpArrayFile,
    /// $typeResolver)`: the names of the guessed fields by data class, and
    /// the PHP file where the guesses are cached.
    pub fn new(
        fields: Vec<(String, Vec<String>)>,
        php_array_file: impl Into<String>,
        type_resolver: Option<Arc<dyn TypeResolverInterface>>,
    ) -> Self {
        Self {
            fields,
            php_array_file: php_array_file.into(),
            type_resolver,
        }
    }

    /// `warmUp($cacheDir, $buildDir)`: the classes to preload (none).
    ///
    /// # Errors
    ///
    /// What the guesser throws for a class that exists, and the adapter's
    /// errors.
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        php_file::warm_up(&self.php_array_file, |array_adapter| {
            self.do_warm_up(array_adapter, build_dir)
        })
    }

    /// `doWarmUp($cacheDir, $arrayAdapter, $buildDir)`.
    fn do_warm_up(
        &self,
        array_adapter: &ArrayAdapter,
        build_dir: Option<&str>,
    ) -> Result<bool, Thrown> {
        if build_dir.is_none_or(|dir| dir.is_empty() || dir == "0") {
            return Ok(false);
        }

        // the same keys and values as at run time, since the guesser computes them
        let guesser = TypeInfoFormTypeGuesser::new(
            self.type_resolver.clone(),
            Some(Arc::new(array_adapter.clone())),
        );

        for (class, fields) in &self.fields {
            for field in fields {
                if let Err(e) = guesser.guess_type(class, field) {
                    php_file::ignore_autoload_exception(class, e.to_thrown())?;
                    break;
                }
            }
        }

        Ok(true)
    }
}

impl PhpObject for TypeInfoFormTypeGuesserCacheWarmer {
    fn class(&self) -> &str {
        TYPE_INFO_FORM_TYPE_GUESSER_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "isOptional", "warmUp"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "isoptional" => Some(Ok(Value::Bool(true))),
            "warmup" => {
                let string = |index: usize| {
                    arguments
                        .get(index)
                        .filter(|value| !value.is_null())
                        .and_then(Value::to_php_string)
                        .map(|value| value.to_string_lossy().into_owned())
                };
                Some(
                    self.warm_up(&string(0).unwrap_or_default(), string(1).as_deref())
                        .map(|files| {
                            Value::Array(PhpArray::list(files.into_iter().map(Value::from)))
                        }),
                )
            }
            _ => None,
        }
    }
}
