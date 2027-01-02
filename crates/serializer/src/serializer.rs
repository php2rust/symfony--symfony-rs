//! Port of Symfony\Component\Serializer\Serializer.php: dispatches to the
//! normalizers and encoders it is given.
//!
//! The serializer gives itself to its normalizers and encoders as a weak
//! link ([`crate::Link::Weak`]): PHP collects that cycle, Rust does not.
//! So a [`Serializer`] lives in an [`Arc`] that [`Serializer::new`]
//! returns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Serializer.php

mod weak_serializer;

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_php_call_stack::with_room;

use self::weak_serializer::WeakSerializer;
use crate::encoder::{ChainDecoder, ChainEncoder, DecoderInterface, EncoderInterface};
use crate::exception::Error;
use crate::normalizer::abstract_normalizer::{
    EXTRA_ATTRIBUTES_EXCEPTIONS, ErrorCollector, MAX_COLLECTED_DENORMALIZATION_ERRORS,
    NOT_NORMALIZABLE_VALUE_EXCEPTIONS,
};
use crate::normalizer::abstract_object_normalizer::PRESERVE_EMPTY_OBJECTS;
use crate::normalizer::{
    COLLECT_DENORMALIZATION_ERRORS, COLLECT_EXTRA_ATTRIBUTES_ERRORS, DenormalizerInterface,
    NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use crate::php::{self, ArrayExt};
use crate::{Component, Context, Link, Result, SerializerComponent, SerializerInterface};

/// `Serializer::EMPTY_ARRAY_AS_OBJECT`.
pub const EMPTY_ARRAY_AS_OBJECT: &str = "empty_array_as_object";

/// `Serializer::SCALAR_TYPES`.
const SCALAR_TYPES: [&str; 4] = ["int", "bool", "float", "string"];

/// One `$cache[$format][$type]` entry: normalizer index => whether its
/// support answer was cached as `true`.
type CacheEntry = Vec<(usize, bool)>;

/// `$cache[$format][$type]`.
type Cache = HashMap<(String, String), CacheEntry>;

/// `$sharedNormalizerCache` and `$sharedDenormalizerCache`:
/// `$cache[$sharedCacheKey][$format][$type]`.
type SharedCache = LazyLock<Mutex<HashMap<String, Cache>>>;

static SHARED_NORMALIZER_CACHE: SharedCache = LazyLock::new(|| Mutex::new(HashMap::new()));
static SHARED_DENORMALIZER_CACHE: SharedCache = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `Serializer`.
pub struct Serializer {
    /// `$this`, for [`Self::shutdown`].
    this: Weak<Self>,
    normalizers: Vec<Component>,
    encoders: Vec<Component>,
    encoder: ChainEncoder,
    decoder: ChainDecoder,
    default_context: Context,
    shared_cache_key: Option<String>,
    normalizer_cache: Mutex<Cache>,
    denormalizer_cache: Mutex<Cache>,
}

impl fmt::Debug for Serializer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Serializer")
            .field("normalizers", &self.normalizers)
            .field("default_context", &self.default_context)
            .finish_non_exhaustive()
    }
}

/// `$cache[$k] = $value`, keeping the first position of `k`.
fn set_cached(entry: &mut CacheEntry, k: usize, value: bool) {
    match entry.iter_mut().find(|(i, _)| *i == k) {
        Some(slot) => slot.1 = value,
        None => entry.push((k, value)),
    }
}

/// `array_key_exists($key, $supportedTypes)`.
fn has_type(types: &SupportedTypes, key: &str) -> bool {
    types.iter().any(|(t, _)| t == key)
}

/// `$supportedTypes[$key] ?? null`.
fn cacheable(types: &SupportedTypes, key: &str) -> Option<bool> {
    types.iter().find(|(t, _)| t == key).and_then(|(_, c)| *c)
}

impl Serializer {
    /// `new Serializer($normalizers, $encoders, $defaultContext)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a normalizer that is neither a
    /// normalizer nor a denormalizer, or an encoder that is neither an
    /// encoder nor a decoder.
    pub fn new(
        normalizers: Vec<Component>,
        encoders: Vec<Component>,
        default_context: Context,
    ) -> Result<Arc<Self>> {
        Self::with_shared_cache_key(normalizers, encoders, default_context, None)
    }

    /// `new Serializer($normalizers, $encoders, $defaultContext,
    /// $sharedCacheKey)`: serializers created with the same key and
    /// normalizers of the same classes share which normalizers support
    /// which types.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_shared_cache_key(
        normalizers: Vec<Component>,
        encoders: Vec<Component>,
        default_context: Context,
        shared_cache_key: Option<&str>,
    ) -> Result<Arc<Self>> {
        // PHP finds these classes itself; `getDenormalizer()` asks for them
        // before a denormalizer is called.
        crate::normalizer::data_uri_normalizer::declare_file_classes();
        for normalizer in &normalizers {
            if normalizer.as_normalizer().is_none() && normalizer.as_denormalizer().is_none() {
                return Err(Error::invalid_argument(format!(
                    "The class \"{}\" neither implements \"Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface\" nor \"Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface\".",
                    normalizer.debug_type()
                )));
            }
        }
        for encoder in &encoders {
            if encoder.as_encoder().is_none() && encoder.as_decoder().is_none() {
                return Err(Error::invalid_argument(format!(
                    "The class \"{}\" neither implements \"Symfony\\Component\\Serializer\\Encoder\\EncoderInterface\" nor \"Symfony\\Component\\Serializer\\Encoder\\DecoderInterface\".",
                    encoder.debug_type()
                )));
            }
        }
        // a service can inherit the key from its parent definition and still use other normalizers
        let shared_cache_key = shared_cache_key.map(|key| {
            let classes = PhpArray::list(
                normalizers
                    .iter()
                    .map(|normalizer| Value::from(normalizer.debug_type())),
            );
            php::serialized_hash(format!("{key}:").as_bytes(), &Value::Array(classes))
                .unwrap_or_else(|| key.to_owned())
        });
        Ok(Arc::new_cyclic(|this: &Weak<Self>| {
            let weak: Weak<dyn SerializerComponent> = this.clone();
            for normalizer in &normalizers {
                if let Some(aware) = normalizer.as_serializer_aware() {
                    aware.set_serializer(Link::Weak(weak.clone()));
                }
                if let Some(aware) = normalizer.as_denormalizer_aware() {
                    aware.set_denormalizer(Link::Weak(weak.clone()));
                }
                if let Some(aware) = normalizer.as_normalizer_aware() {
                    aware.set_normalizer(Link::Weak(weak.clone()));
                }
            }
            let mut decoders = Vec::new();
            let mut real_encoders = Vec::new();
            for encoder in &encoders {
                if let Some(aware) = encoder.as_serializer_aware() {
                    aware.set_serializer(Link::Weak(weak.clone()));
                }
                if encoder.as_decoder().is_some() {
                    decoders.push(encoder.clone());
                }
                if encoder.as_encoder().is_some() {
                    real_encoders.push(encoder.clone());
                }
            }
            Self {
                this: this.clone(),
                normalizers,
                encoders,
                encoder: ChainEncoder::new(real_encoders),
                decoder: ChainDecoder::new(decoders),
                default_context,
                shared_cache_key,
                normalizer_cache: Mutex::new(HashMap::new()),
                denormalizer_cache: Mutex::new(HashMap::new()),
            }
        }))
    }

    /// `shutdown()`: gives the normalizers and the encoders an object that
    /// does not keep this serializer alive, and that says so once the
    /// serializer is released.
    pub fn shutdown(&self) {
        let serializer: Component = Arc::new(WeakSerializer(self.this.clone()));
        for normalizer in &self.normalizers {
            if let Some(aware) = normalizer.as_serializer_aware() {
                aware.set_serializer(Link::Strong(serializer.clone()));
            }
            if let Some(aware) = normalizer.as_denormalizer_aware() {
                aware.set_denormalizer(Link::Strong(serializer.clone()));
            }
            if let Some(aware) = normalizer.as_normalizer_aware() {
                aware.set_normalizer(Link::Strong(serializer.clone()));
            }
        }
        for encoder in &self.encoders {
            if let Some(aware) = encoder.as_serializer_aware() {
                aware.set_serializer(Link::Strong(serializer.clone()));
            }
        }
    }

    /// The entry of `cache_key` that a serializer with the same shared
    /// cache key found.
    fn shared_entry(
        &self,
        cache: &SharedCache,
        cache_key: &(String, String),
    ) -> Option<CacheEntry> {
        let key = self.shared_cache_key.as_deref()?;
        cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)?
            .get(cache_key)
            .cloned()
    }

    /// Gives `entry` to the serializers with the same shared cache key.
    fn share_entry(&self, cache: &SharedCache, cache_key: &(String, String), entry: &CacheEntry) {
        if let Some(key) = &self.shared_cache_key {
            cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(key.clone())
                .or_default()
                .insert(cache_key.clone(), entry.clone());
        }
    }

    /// `$context[$key] ?? $this->defaultContext[$key] ?? false`, truthy.
    fn flag(&self, context: &Context, key: &str) -> bool {
        php::flag(context, &self.default_context, key, false)
    }

    /// `getNormalizer($data, $format, $context)`.
    fn get_normalizer(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Option<&dyn NormalizerInterface>> {
        let (ty, generic_type) = match data {
            Value::Object(object) => (object.class().to_owned(), "object"),
            other => (format!("native-{}", php_type(other)), "*"),
        };
        let cache_key = (format.unwrap_or("").to_owned(), ty.clone());
        let cached = self
            .normalizer_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cache_key)
            .cloned()
            .or_else(|| self.shared_entry(&SHARED_NORMALIZER_CACHE, &cache_key));
        let entry = if let Some(entry) = cached {
            entry
        } else {
            let mut entry = CacheEntry::new();
            'normalizers: for (k, component) in self.normalizers.iter().enumerate() {
                let Some(normalizer) = component.as_normalizer() else {
                    continue;
                };
                let mut supported_types = normalizer.get_supported_types(format);
                for (supported_type, is_cacheable) in supported_types.clone() {
                    if supported_type == "*"
                        || supported_type == "object"
                        || (ty != supported_type
                            && (generic_type != "object"
                                // `is_subclass_of($type, $supportedType)`: the
                                // object knows its parents when the class
                                // table does not.
                                || !(php::is_subclass_of(&ty, &supported_type)
                                    || php::value_instance_of(data, &supported_type))))
                    {
                        continue;
                    }
                    match is_cacheable {
                        None => supported_types.retain(|(t, _)| t != "*" && t != "object"),
                        Some(is_cacheable) => {
                            let value = is_cacheable
                                && normalizer.supports_normalization(data, format, context)?;
                            set_cached(&mut entry, k, value);
                            if value {
                                break 'normalizers;
                            }
                        }
                    }
                    break;
                }
                let key = if has_type(&supported_types, generic_type) {
                    generic_type
                } else {
                    "*"
                };
                let Some(is_cacheable) = cacheable(&supported_types, key) else {
                    continue;
                };
                let value = if let Some((_, value)) = entry.iter().find(|(i, _)| *i == k) {
                    *value
                } else {
                    let value =
                        is_cacheable && normalizer.supports_normalization(data, format, context)?;
                    set_cached(&mut entry, k, value);
                    value
                };
                if value {
                    break;
                }
            }
            self.share_entry(&SHARED_NORMALIZER_CACHE, &cache_key, &entry);
            self.normalizer_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(cache_key, entry.clone());
            entry
        };
        for (k, cached) in entry {
            let Some(normalizer) = self.normalizers.get(k).and_then(|c| c.as_normalizer()) else {
                continue;
            };
            if cached || normalizer.supports_normalization(data, format, context)? {
                return Ok(Some(normalizer));
            }
        }
        Ok(None)
    }

    /// `getDenormalizer($data, $class, $format, $context)`.
    fn get_denormalizer(
        &self,
        data: &Value,
        class: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Option<&dyn DenormalizerInterface>> {
        let cache_key = (format.unwrap_or("").to_owned(), class.to_owned());
        let cached = self
            .denormalizer_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cache_key)
            .cloned()
            .or_else(|| self.shared_entry(&SHARED_DENORMALIZER_CACHE, &cache_key));
        let entry = if let Some(entry) = cached {
            entry
        } else {
            let mut entry = CacheEntry::new();
            let generic_type = if php::class_exists(class) || php::interface_exists(class) {
                "object"
            } else {
                "*"
            };
            let does_class_represent_collection = class.ends_with("[]");
            let before_brackets = |name: &str| name.split("[]").next().unwrap_or("").to_owned();
            'normalizers: for (k, component) in self.normalizers.iter().enumerate() {
                let Some(denormalizer) = component.as_denormalizer() else {
                    continue;
                };
                let mut supported_types = denormalizer.get_supported_types(format);
                for (supported_type, is_cacheable) in supported_types.clone() {
                    if supported_type == "*"
                        || supported_type == "object"
                        || (class != supported_type
                            && (generic_type != "object" || !php::is_a(class, &supported_type))
                            && !(does_class_represent_collection
                                && supported_type.ends_with("[]")
                                && php::is_subclass_of(
                                    &before_brackets(class),
                                    &before_brackets(&supported_type),
                                )))
                    {
                        continue;
                    }
                    match is_cacheable {
                        None => supported_types.retain(|(t, _)| t != "*" && t != "object"),
                        Some(is_cacheable) => {
                            let value = is_cacheable
                                && denormalizer.supports_denormalization(
                                    &Value::Null,
                                    class,
                                    format,
                                    context,
                                )?;
                            set_cached(&mut entry, k, value);
                            if value {
                                break 'normalizers;
                            }
                        }
                    }
                    break;
                }
                let key = if has_type(&supported_types, generic_type) {
                    generic_type
                } else {
                    "*"
                };
                let Some(is_cacheable) = cacheable(&supported_types, key) else {
                    continue;
                };
                let value = if let Some((_, value)) = entry.iter().find(|(i, _)| *i == k) {
                    *value
                } else {
                    let value = is_cacheable
                        && denormalizer.supports_denormalization(
                            &Value::Null,
                            class,
                            format,
                            context,
                        )?;
                    set_cached(&mut entry, k, value);
                    value
                };
                if value {
                    break;
                }
            }
            self.share_entry(&SHARED_DENORMALIZER_CACHE, &cache_key, &entry);
            self.denormalizer_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(cache_key, entry.clone());
            entry
        };
        for (k, cached) in entry {
            let Some(denormalizer) = self.normalizers.get(k).and_then(|c| c.as_denormalizer())
            else {
                continue;
            };
            if cached || denormalizer.supports_denormalization(data, class, format, context)? {
                return Ok(Some(denormalizer));
            }
        }
        Ok(None)
    }

    /// `encode($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when no encoder supports the format, and what
    /// the encoder throws.
    pub fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        self.encoder.encode(data, format, context)
    }

    /// `decode($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when no decoder supports the format, and what
    /// the decoder throws.
    pub fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        self.decoder.decode(data, format, context)
    }

    /// `supportsEncoding($format, $context)`.
    pub fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        self.encoder.supports_encoding(format, context)
    }

    /// `supportsDecoding($format, $context)`.
    pub fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        self.decoder.supports_decoding(format, context)
    }
}

/// `gettype($value)`.
fn php_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Resource(_) => "resource",
    }
}

impl SerializerInterface for Serializer {
    fn serialize(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        if !self.supports_encoding(format, context) {
            return Err(Error::new(
                crate::exception::Class::UnsupportedFormat,
                format!("Serialization for the format \"{format}\" is not supported."),
            ));
        }
        let normalized;
        let data = if self.encoder.needs_normalization(format, context)? {
            normalized = NormalizerInterface::normalize(self, data, Some(format), context)?;
            &normalized
        } else {
            data
        };
        self.encode(data, format, context)
    }

    fn deserialize(
        &self,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
    ) -> Result<Value> {
        if !self.supports_decoding(format, context) {
            return Err(Error::new(
                crate::exception::Class::UnsupportedFormat,
                format!("Deserialization for the format \"{format}\" is not supported."),
            ));
        }
        let bytes = php2rs_compatibility_tools::value::ops::to_string(data).map_err(Error::php)?;
        let data = self.decode(bytes.as_bytes(), format, context)?;
        DenormalizerInterface::denormalize(self, data, ty, Some(format), context)
    }
}

impl SupportedTypesInterface for Serializer {
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        let _ = format;
        vec![("*".to_owned(), Some(false))]
    }
}

/// Runs `call` with more stack when little is left: each level of the data
/// calls the serializer again, and PHP has no limit there.
fn with_enough_stack<T>(call: impl FnOnce() -> T) -> T {
    const RED_ZONE: usize = 512 * 1024;
    const GROWTH: usize = 8 * 1024 * 1024;
    stacker::maybe_grow(RED_ZONE, GROWTH, call)
}

impl NormalizerInterface for Serializer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        // Nested data comes back here for each level: PHP's stack grows
        with_room(|| self.normalize_value(data, format, context))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(self.get_normalizer(data, format, context)?.is_some())
    }
}

impl Serializer {
    /// The body of `normalize()`.
    fn normalize_value(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        // If a normalizer supports the given data, use it
        if let Some(normalizer) = self.get_normalizer(data, format, context)? {
            return with_enough_stack(|| normalizer.normalize(data, format, context));
        }
        if matches!(
            data,
            Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
        ) {
            return Ok(data.clone());
        }
        if let Value::Array(array) = data
            && array.is_empty()
            && self.flag(context, EMPTY_ARRAY_AS_OBJECT)
        {
            return Ok(Value::new_object(
                php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
            ));
        }
        if php::is_iterable(data) {
            if let Value::Object(object) = data
                && php::instance_of(object, "Countable")
                && self.flag(context, PRESERVE_EMPTY_OBJECTS)
                && object.php_count().transpose().map_err(Error::php)? == Some(0)
            {
                return Ok(Value::new_object(
                    php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
                ));
            }
            let mut normalized = PhpArray::new();
            for (key, val) in php::iterate(data).map_err(Error::php)? {
                let key = Key::from_value(&key).unwrap_or(Key::Int(0));
                let val = self.normalize(&val, format, context)?;
                if matches!(data, Value::Array(_)) {
                    normalized.insert(key, val);
                } else {
                    php::insert_item(&mut normalized, key, val);
                }
            }
            return Ok(Value::Array(normalized));
        }
        if let Value::Object(_) = data {
            if self.normalizers.is_empty() {
                return Err(Error::logic(
                    "You must register at least one normalizer to be able to normalize objects.",
                ));
            }
            return Err(Error::not_normalizable(format!(
                "Could not normalize object of type \"{}\", no supporting normalizer found.",
                data.debug_type()
            )));
        }
        Err(Error::not_normalizable(
            "An unexpected value could not be normalized: \"stream\" resource",
        ))
    }

    /// The body of `denormalize()`.
    fn denormalize_value(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        if context.isset(COLLECT_DENORMALIZATION_ERRORS)
            && context.isset(NOT_NORMALIZABLE_VALUE_EXCEPTIONS)
        {
            return Err(Error::logic(format!(
                "Passing a value for \"{NOT_NORMALIZABLE_VALUE_EXCEPTIONS}\" context key is not allowed."
            )));
        }
        if context.isset(COLLECT_EXTRA_ATTRIBUTES_ERRORS)
            && context.isset(EXTRA_ATTRIBUTES_EXCEPTIONS)
        {
            return Err(Error::logic(format!(
                "Passing a value for \"{EXTRA_ATTRIBUTES_EXCEPTIONS}\" context key is not allowed."
            )));
        }
        let normalizer = self.get_denormalizer(&data, ty, format, context)?;
        // Check for a denormalizer first, e.g. the data is wrapped
        if normalizer.is_none() && SCALAR_TYPES.contains(&ty) {
            let matches = match ty {
                "int" => matches!(data, Value::Int(_)),
                "bool" => matches!(data, Value::Bool(_)),
                "float" => matches!(data, Value::Float(_)),
                _ => matches!(data, Value::String(_)),
            };
            if !matches {
                let path = php::non_null(context, "deserialization_path")
                    .and_then(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned());
                return Err(Error::for_unexpected_data_type(
                    format!(
                        "Data expected to be of type \"{ty}\" (\"{}\" given).",
                        data.debug_type()
                    ),
                    &data,
                    &[ty],
                    path.as_deref(),
                    true,
                ));
            }
            return Ok(data);
        }
        if self.normalizers.is_empty() {
            return Err(Error::logic(
                "You must register at least one normalizer to be able to denormalize objects.",
            ));
        }
        let Some(normalizer) = normalizer else {
            return Err(Error::not_normalizable(format!(
                "Could not denormalize object of type \"{ty}\", no supporting normalizer found."
            )));
        };
        let collect_not_normalizable = self.flag(context, COLLECT_DENORMALIZATION_ERRORS)
            && !context.isset(NOT_NORMALIZABLE_VALUE_EXCEPTIONS);
        let collect_extra_attributes = self.flag(context, COLLECT_EXTRA_ATTRIBUTES_ERRORS)
            && !context.isset(EXTRA_ATTRIBUTES_EXCEPTIONS);
        let mut context = context.clone();
        let mut not_normalizable_errors = None;
        let mut extra_attributes_exceptions = None;
        if collect_not_normalizable {
            context.unset(COLLECT_DENORMALIZATION_ERRORS);
            let (collector, value) = ErrorCollector::value();
            context.insert(NOT_NORMALIZABLE_VALUE_EXCEPTIONS, value);
            not_normalizable_errors = Some(collector);
        }
        if collect_extra_attributes {
            context.unset(COLLECT_EXTRA_ATTRIBUTES_ERRORS);
            let (collector, value) = ErrorCollector::value();
            context.insert(EXTRA_ATTRIBUTES_EXCEPTIONS, value);
            extra_attributes_exceptions = Some(collector);
        }
        if (collect_not_normalizable || collect_extra_attributes)
            && !context.isset(MAX_COLLECTED_DENORMALIZATION_ERRORS)
        {
            context.insert(MAX_COLLECTED_DENORMALIZATION_ERRORS, Value::Int(50));
        }
        let denormalized =
            with_enough_stack(|| normalizer.denormalize(data, ty, format, &context))?;
        let not_normalizable_errors = not_normalizable_errors.map_or_default(|c| c.errors());
        let extra_attributes_exceptions =
            extra_attributes_exceptions.map_or_default(|c| c.errors());
        if !not_normalizable_errors.is_empty() || !extra_attributes_exceptions.is_empty() {
            // merge errors so that one path has only one error
            let mut unique_errors: Vec<Error> = Vec::new();
            let mut paths: Vec<String> = Vec::new();
            for error in not_normalizable_errors {
                let Some(path) = error.get_path().map(str::to_owned) else {
                    unique_errors.push(error);
                    continue;
                };
                if !paths.contains(&path) {
                    paths.push(path);
                    unique_errors.push(error);
                }
            }
            return Err(Error::partial_denormalization(
                denormalized,
                unique_errors,
                &extra_attributes_exceptions,
            ));
        }
        Ok(denormalized)
    }
}

impl DenormalizerInterface for Serializer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        // Nested data comes back here for each level: PHP's stack grows
        with_room(|| self.denormalize_value(data, ty, format, context))
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(SCALAR_TYPES.contains(&ty)
            || self.get_denormalizer(data, ty, format, context)?.is_some())
    }
}

impl EncoderInterface for Serializer {
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        Self::encode(self, data, format, context)
    }

    fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        Self::supports_encoding(self, format, context)
    }

    fn is_context_aware(&self) -> bool {
        true
    }
}

impl DecoderInterface for Serializer {
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        Self::decode(self, data, format, context)
    }

    fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        Self::supports_decoding(self, format, context)
    }

    fn is_context_aware(&self) -> bool {
        true
    }
}

impl SerializerComponent for Serializer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Serializer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        Some(self)
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }

    fn as_shutdown(&self) -> Option<&Serializer> {
        Some(self)
    }
}
