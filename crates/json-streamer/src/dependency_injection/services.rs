//! The run-time constructors of the json-streamer services
//! (`FrameworkBundle`'s `json_streamer.php`): the stream writer and
//! reader, the property metadata loaders, the transformers, the cache
//! warmer and the compiler passes. A container's class registry gives
//! them to the classes it declares.
//!
//! A transformer service is a [`TransformerObject`]; the transformers
//! container is the service locator the passes make, read through
//! [`LocatorTransformers`].
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php_value::object::GenericObject;
use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::config::run_time::ConfigCacheFactoryObject;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{Error as DiError, ErrorKind, Result as DiResult};
use symfony_type_info::services::{Service, TypeInfoObject, resolver_of};

use super::{
    COMPILER_PASS_INTERFACE, CheckTypeInfoPass, DeprecateValueTransformerTagPass,
    PROPERTY_VALUE_TRANSFORMER_INTERFACE, StreamablePass, TransformerPass,
    VALUE_OBJECT_TRANSFORMER_INTERFACE,
};
use crate::attribute::{JsonStreamable, json_streamable};
use crate::cache_warmer::{Streamable, StreamerCacheWarmer};
use crate::json_stream_writer::default_value_object_transformers;
use crate::mapping::{
    GenericTypePropertyMetadataLoader, PropertyMetadataLoader, PropertyMetadataLoaderInterface,
    read, write,
};
use crate::streamer_dumper::CacheFactory;
use crate::transformers::{Transformer, TransformerMap, Transformers};
use crate::value_transformer::{
    DateTimeToStringValueTransformer, StringToDateTimeValueTransformer,
};
use crate::{JsonStreamReader, JsonStreamWriter};

const NAMESPACE: &str = "Symfony\\Component\\JsonStreamer\\";
const PROPERTY_METADATA_LOADER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Mapping\\PropertyMetadataLoaderInterface";
const VALUE_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\ValueTransformer\\ValueTransformerInterface";
const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";
const WARMABLE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface";

/// `JsonStreamWriter::class`.
pub const JSON_STREAM_WRITER: &str = "Symfony\\Component\\JsonStreamer\\JsonStreamWriter";
/// `JsonStreamReader::class`.
pub const JSON_STREAM_READER: &str = "Symfony\\Component\\JsonStreamer\\JsonStreamReader";
/// `StreamerCacheWarmer::class`.
pub const STREAMER_CACHE_WARMER: &str =
    "Symfony\\Component\\JsonStreamer\\CacheWarmer\\StreamerCacheWarmer";

/// A json-streamer service as a PHP value: its class and the Rust service.
#[derive(Clone)]
pub enum JsonStreamerObject {
    /// A stream writer.
    Writer(Arc<JsonStreamWriter>),
    /// A stream reader.
    Reader(Arc<JsonStreamReader>),
    /// A property metadata loader, with its class.
    Loader(&'static str, Arc<dyn PropertyMetadataLoaderInterface>),
    /// A transformer, with its class.
    Transformer(String, Transformer),
    /// The cache warmer.
    CacheWarmer(Arc<StreamerCacheWarmer>),
}

impl fmt::Debug for JsonStreamerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.class_name())
    }
}

impl JsonStreamerObject {
    fn class_name(&self) -> String {
        match self {
            Self::Writer(_) => JSON_STREAM_WRITER.to_owned(),
            Self::Reader(_) => JSON_STREAM_READER.to_owned(),
            Self::Loader(class, _) => (*class).to_owned(),
            Self::Transformer(class, _) => class.clone(),
            Self::CacheWarmer(_) => STREAMER_CACHE_WARMER.to_owned(),
        }
    }

    /// The service a value holds.
    pub fn of(value: &Value) -> Option<Self> {
        value.as_object()?.downcast_ref::<Self>().cloned()
    }

    /// The stream writer a value holds.
    pub fn writer_of(value: &Value) -> Option<Arc<JsonStreamWriter>> {
        match Self::of(value)? {
            Self::Writer(writer) => Some(writer),
            _ => None,
        }
    }

    /// The stream reader a value holds.
    pub fn reader_of(value: &Value) -> Option<Arc<JsonStreamReader>> {
        match Self::of(value)? {
            Self::Reader(reader) => Some(reader),
            _ => None,
        }
    }

    /// The cache warmer a value holds.
    pub fn cache_warmer_of(value: &Value) -> Option<Arc<StreamerCacheWarmer>> {
        match Self::of(value)? {
            Self::CacheWarmer(warmer) => Some(warmer),
            _ => None,
        }
    }

    /// A transformer of the class `class` as a value (a test's own
    /// transformer classes use this too).
    pub fn transformer(class: impl Into<String>, transformer: Transformer) -> Value {
        Value::new_object(Self::Transformer(class.into(), transformer))
    }
}

impl PhpObject for JsonStreamerObject {
    fn class(&self) -> &str {
        match self {
            Self::Writer(_) => JSON_STREAM_WRITER,
            Self::Reader(_) => JSON_STREAM_READER,
            Self::Loader(class, _) => class,
            Self::Transformer(class, _) => class,
            Self::CacheWarmer(_) => STREAMER_CACHE_WARMER,
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let interfaces: &[&str] = match self {
            Self::Writer(_) => &["Symfony\\Component\\JsonStreamer\\StreamWriterInterface"],
            Self::Reader(_) => &["Symfony\\Component\\JsonStreamer\\StreamReaderInterface"],
            Self::Loader(..) => &[PROPERTY_METADATA_LOADER_INTERFACE],
            Self::Transformer(_, Transformer::Property(_)) => {
                &[PROPERTY_VALUE_TRANSFORMER_INTERFACE]
            }
            Self::Transformer(_, Transformer::ValueObject(_)) => {
                &[VALUE_OBJECT_TRANSFORMER_INTERFACE]
            }
            Self::Transformer(_, Transformer::Other(_)) => &[],
            Self::CacheWarmer(_) => &[CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE],
        };
        class.eq_ignore_ascii_case(&self.class_name())
            || interfaces.iter().any(|i| class.eq_ignore_ascii_case(i))
    }

    fn methods(&self) -> Vec<String> {
        match self {
            Self::CacheWarmer(_) => vec!["warmUp".to_owned(), "isOptional".to_owned()],
            _ => Vec::new(),
        }
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let Self::CacheWarmer(warmer) = self else {
            return None;
        };
        if name.eq_ignore_ascii_case("isOptional") {
            return Some(Ok(Value::Bool(warmer.is_optional())));
        }
        if !name.eq_ignore_ascii_case("warmUp") {
            return None;
        }
        let text = |value: Option<&Value>| {
            value
                .and_then(Value::to_php_string)
                .map(|s| s.to_string_lossy().into_owned())
        };
        let cache_dir = text(arguments.first()).unwrap_or_default();
        let build_dir = text(arguments.get(1).filter(|v| !v.is_null()));
        Some(
            warmer
                .warm_up(&cache_dir, build_dir.as_deref())
                .map(|files| Value::Array(PhpArray::list(files.into_iter().map(Value::from))))
                .map_err(|error| error.to_thrown()),
        )
    }
}

/// The transformers container: a service locator of transformer
/// services.
pub struct LocatorTransformers(Arc<ServiceLocator>);

impl Transformers for LocatorTransformers {
    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn get(&self, id: &str) -> Option<Transformer> {
        let value = self.0.get(id).ok()?;
        Some(match JsonStreamerObject::of(&value) {
            Some(JsonStreamerObject::Transformer(_, transformer)) => transformer,
            _ => Transformer::Other(value.debug_type()),
        })
    }
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// PHP's `TypeError` for argument `position` (from 0) of `method`.
fn type_error(method: &str, position: i64, name: &str, expected: &str, given: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{method}(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// A constructor's arguments, read with its method name for messages.
struct Arguments<'a> {
    arguments: &'a PhpArray,
    method: String,
}

impl Arguments<'_> {
    fn value(&self, position: i64, name: &str) -> Value {
        argument(self.arguments, position, name)
    }

    fn transformers(&self, position: i64, name: &str) -> DiResult<Arc<dyn Transformers>> {
        let value = self.value(position, name);
        if let Value::Object(object) = &value {
            let any: Arc<dyn Any + Send + Sync> = object.clone();
            if let Ok(locator) = any.downcast::<ServiceLocator>() {
                return Ok(Arc::new(LocatorTransformers(locator)));
            }
        }
        Err(type_error(
            &self.method,
            position,
            name,
            "Psr\\Container\\ContainerInterface",
            &value,
        ))
    }

    fn optional_transformers(
        &self,
        position: i64,
        name: &str,
    ) -> DiResult<Option<Arc<dyn Transformers>>> {
        if self.value(position, name).is_null() {
            return Ok(None);
        }
        self.transformers(position, name).map(Some)
    }

    fn loader(
        &self,
        position: i64,
        name: &str,
    ) -> DiResult<Arc<dyn PropertyMetadataLoaderInterface>> {
        let value = self.value(position, name);
        match JsonStreamerObject::of(&value) {
            Some(JsonStreamerObject::Loader(_, loader)) => Ok(loader),
            _ => Err(type_error(
                &self.method,
                position,
                name,
                PROPERTY_METADATA_LOADER_INTERFACE,
                &value,
            )),
        }
    }

    fn string(&self, position: i64, name: &str) -> DiResult<Vec<u8>> {
        let value = self.value(position, name);
        match &value {
            Value::String(s) => Ok(s.as_bytes().to_vec()),
            other => Err(type_error(&self.method, position, name, "string", other)),
        }
    }

    fn cache_factory(&self, position: i64, name: &str) -> DiResult<Option<CacheFactory>> {
        let value = self.value(position, name);
        if value.is_null() {
            return Ok(None);
        }
        ConfigCacheFactoryObject::of(&value)
            .map(|factory| Some(Arc::new(factory) as CacheFactory))
            .ok_or_else(|| {
                type_error(
                    &self.method,
                    position,
                    name,
                    "?Symfony\\Component\\Config\\ConfigCacheFactoryInterface",
                    &value,
                )
            })
    }

    fn array(&self, position: i64, name: &str) -> DiResult<PhpArray> {
        match self.value(position, name) {
            Value::Array(array) => Ok(array),
            Value::Null => Ok(PhpArray::new()),
            other => Err(type_error(&self.method, position, name, "array", &other)),
        }
    }

    fn type_resolver(
        &self,
        position: i64,
        name: &str,
    ) -> DiResult<Arc<dyn symfony_type_info::type_resolver::TypeResolverInterface>> {
        let value = self.value(position, name);
        resolver_of(&value).ok_or_else(|| {
            type_error(
                &self.method,
                position,
                name,
                "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolverInterface",
                &value,
            )
        })
    }
}

fn arguments<'a>(arguments: &'a PhpArray, class: &str) -> Arguments<'a> {
    Arguments {
        arguments,
        method: format!("{class}::__construct"),
    }
}

fn loader_value(class: &'static str, loader: Arc<dyn PropertyMetadataLoaderInterface>) -> Value {
    Value::new_object(JsonStreamerObject::Loader(class, loader))
}

/// The streamable classes: `[$class => ['object' => bool, 'list' => bool]]`.
fn streamable(array: &PhpArray) -> Vec<(String, Streamable)> {
    array
        .iter()
        .map(|(class, entry)| {
            let flag = |name: &str| {
                entry
                    .as_array()
                    .and_then(|e| e.get(&Key::from(name)))
                    .is_some_and(Value::is_truthy)
            };
            let class = match class {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            (
                class,
                Streamable {
                    object: flag("object"),
                    list: flag("list"),
                },
            )
        })
        .collect()
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    interfaces: &[&str],
    constructor: impl Fn(&PhpArray) -> DiResult<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(
            || ClassMetadata::class(class).with_interfaces(interfaces),
            |c| (*c).clone(),
        )
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// A value object transformer class: its constructor and its static
/// `getValueObjectClassName()`.
fn add_value_object_transformer(registry: &mut ClassRegistry, transformer: Transformer) {
    let Transformer::ValueObject(object) = &transformer else {
        return;
    };
    let class = object.class();
    let value_object_class = object.value_object_class_name();
    let metadata = ClassMetadata::class(class)
        .with_interfaces(&[VALUE_OBJECT_TRANSFORMER_INTERFACE])
        .with_method(
            MethodMetadata::public("getValueObjectClassName")
                .with_static(true)
                .with_returns(Value::from(value_object_class)),
        )
        .with_constructor(move |_| Ok(JsonStreamerObject::transformer(class, transformer.clone())));
    registry.add_class(metadata);
}

/// Gives `registry` the constructors of the json-streamer classes.
pub fn register_classes(registry: &mut ClassRegistry) {
    for interface in [
        PROPERTY_VALUE_TRANSFORMER_INTERFACE,
        VALUE_OBJECT_TRANSFORMER_INTERFACE,
        PROPERTY_METADATA_LOADER_INTERFACE,
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    add(
        registry,
        StreamablePass::CLASS,
        &[COMPILER_PASS_INTERFACE],
        |_| Ok(Pass::new(StreamablePass::new()).to_value()),
    );
    add(
        registry,
        TransformerPass::CLASS,
        &[COMPILER_PASS_INTERFACE],
        |_| Ok(Pass::new(TransformerPass::new()).to_value()),
    );
    add(
        registry,
        CheckTypeInfoPass::CLASS,
        &[COMPILER_PASS_INTERFACE],
        |_| Ok(Pass::new(CheckTypeInfoPass::new()).to_value()),
    );
    add(
        registry,
        DeprecateValueTransformerTagPass::CLASS,
        &[COMPILER_PASS_INTERFACE],
        |_| Ok(Pass::new(DeprecateValueTransformerTagPass::new()).to_value()),
    );
    crate::transformer::uid::declare_classes();
    for transformer in default_value_object_transformers() {
        add_value_object_transformer(registry, Transformer::ValueObject(transformer));
    }
    for (short, make) in [
        (
            "DateTimeToStringValueTransformer",
            (|| Transformer::Property(Arc::new(DateTimeToStringValueTransformer::new())))
                as fn() -> Transformer,
        ),
        ("StringToDateTimeValueTransformer", || {
            Transformer::Property(Arc::new(StringToDateTimeValueTransformer::new()))
        }),
    ] {
        let class = format!("{NAMESPACE}ValueTransformer\\{short}");
        let object_class = class.clone();
        add(
            registry,
            &class,
            &[
                PROPERTY_VALUE_TRANSFORMER_INTERFACE,
                VALUE_TRANSFORMER_INTERFACE,
            ],
            move |_| {
                Ok(JsonStreamerObject::transformer(
                    object_class.clone(),
                    make(),
                ))
            },
        );
    }
    register_loaders(registry);
    register_streams(registry);
    // `#[JsonStreamable]`: the attribute object FrameworkBundle's
    // autoconfiguration reads.
    add(registry, json_streamable::CLASS, &[], |arguments| {
        let vars = JsonStreamable::from_arguments(arguments).vars();
        Ok(Value::new_object(GenericObject::new(
            json_streamable::CLASS,
            vars,
        )))
    });
}

fn register_loaders(registry: &mut ClassRegistry) {
    const LOADER: &str = "Symfony\\Component\\JsonStreamer\\Mapping\\PropertyMetadataLoader";
    const GENERIC: &str =
        "Symfony\\Component\\JsonStreamer\\Mapping\\GenericTypePropertyMetadataLoader";
    const WRITE_ATTRIBUTE: &str =
        "Symfony\\Component\\JsonStreamer\\Mapping\\Write\\AttributePropertyMetadataLoader";
    const READ_ATTRIBUTE: &str =
        "Symfony\\Component\\JsonStreamer\\Mapping\\Read\\AttributePropertyMetadataLoader";
    const WRITE_DATE_TIME: &str =
        "Symfony\\Component\\JsonStreamer\\Mapping\\Write\\DateTimeTypePropertyMetadataLoader";
    const READ_DATE_TIME: &str =
        "Symfony\\Component\\JsonStreamer\\Mapping\\Read\\DateTimeTypePropertyMetadataLoader";
    let interfaces = &[PROPERTY_METADATA_LOADER_INTERFACE];
    add(registry, LOADER, interfaces, |raw| {
        let args = arguments(raw, LOADER);
        let resolver = args.type_resolver(0, "typeResolver")?;
        Ok(loader_value(
            LOADER,
            Arc::new(PropertyMetadataLoader::new(resolver)),
        ))
    });
    add(registry, GENERIC, interfaces, |raw| {
        let args = arguments(raw, GENERIC);
        let decorated = args.loader(0, "decorated")?;
        let factory = args.value(1, "typeContextFactory");
        let Some(Service::TypeContextFactory(factory)) = TypeInfoObject::of(&factory) else {
            return Err(type_error(
                &args.method,
                1,
                "typeContextFactory",
                "Symfony\\Component\\TypeInfo\\TypeContext\\TypeContextFactory",
                &factory,
            ));
        };
        Ok(loader_value(
            GENERIC,
            Arc::new(GenericTypePropertyMetadataLoader::new(decorated, factory)),
        ))
    });
    add(registry, WRITE_ATTRIBUTE, interfaces, |raw| {
        let args = arguments(raw, WRITE_ATTRIBUTE);
        Ok(loader_value(
            WRITE_ATTRIBUTE,
            Arc::new(write::AttributePropertyMetadataLoader::new(
                args.loader(0, "decorated")?,
                args.transformers(1, "transformers")?,
                args.type_resolver(2, "typeResolver")?,
            )),
        ))
    });
    add(registry, READ_ATTRIBUTE, interfaces, |raw| {
        let args = arguments(raw, READ_ATTRIBUTE);
        Ok(loader_value(
            READ_ATTRIBUTE,
            Arc::new(read::AttributePropertyMetadataLoader::new(
                args.loader(0, "decorated")?,
                args.transformers(1, "transformers")?,
                args.type_resolver(2, "typeResolver")?,
            )),
        ))
    });
    add(registry, WRITE_DATE_TIME, interfaces, |raw| {
        let args = arguments(raw, WRITE_DATE_TIME);
        Ok(loader_value(
            WRITE_DATE_TIME,
            Arc::new(write::DateTimeTypePropertyMetadataLoader::new(
                args.loader(0, "decorated")?,
            )),
        ))
    });
    add(registry, READ_DATE_TIME, interfaces, |raw| {
        let args = arguments(raw, READ_DATE_TIME);
        Ok(loader_value(
            READ_DATE_TIME,
            Arc::new(read::DateTimeTypePropertyMetadataLoader::new(
                args.loader(0, "decorated")?,
            )),
        ))
    });
}

fn register_streams(registry: &mut ClassRegistry) {
    add(
        registry,
        JSON_STREAM_WRITER,
        &["Symfony\\Component\\JsonStreamer\\StreamWriterInterface"],
        |raw| {
            let args = arguments(raw, JSON_STREAM_WRITER);
            let writer = JsonStreamWriter::new(
                args.transformers(0, "transformers")?,
                args.loader(1, "propertyMetadataLoader")?,
                args.string(2, "streamWritersDir")?,
                args.array(4, "defaultOptions")?,
            )
            .with_cache_factory(args.cache_factory(3, "configCacheFactory")?);
            Ok(Value::new_object(JsonStreamerObject::Writer(Arc::new(
                writer,
            ))))
        },
    );
    add(
        registry,
        JSON_STREAM_READER,
        &["Symfony\\Component\\JsonStreamer\\StreamReaderInterface"],
        |raw| {
            let args = arguments(raw, JSON_STREAM_READER);
            let reader = JsonStreamReader::new(
                args.transformers(0, "transformers")?,
                args.loader(1, "propertyMetadataLoader")?,
                args.string(2, "streamReadersDir")?,
                args.array(4, "defaultOptions")?,
            )
            .with_cache_factory(args.cache_factory(3, "configCacheFactory")?);
            Ok(Value::new_object(JsonStreamerObject::Reader(Arc::new(
                reader,
            ))))
        },
    );
    add(
        registry,
        STREAMER_CACHE_WARMER,
        &[CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE],
        |raw| {
            let args = arguments(raw, STREAMER_CACHE_WARMER);
            let logger = args.value(5, "logger");
            let warmer = StreamerCacheWarmer::new(
                streamable(&args.array(0, "streamable")?),
                args.loader(1, "streamWriterPropertyMetadataLoader")?,
                args.loader(2, "streamReaderPropertyMetadataLoader")?,
                args.string(3, "streamWritersDir")?,
                args.string(4, "streamReadersDir")?,
                logger_of(&logger),
                Some(
                    args.optional_transformers(7, "transformers")?
                        .unwrap_or_else(|| Arc::new(TransformerMap::default())),
                ),
                args.array(8, "defaultOptions")?,
            )
            .with_cache_factory(args.cache_factory(6, "configCacheFactory")?);
            Ok(Value::new_object(JsonStreamerObject::CacheWarmer(
                Arc::new(warmer),
            )))
        },
    );
}
