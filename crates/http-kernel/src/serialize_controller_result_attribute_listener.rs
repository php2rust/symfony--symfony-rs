//! Port of
//! Symfony\Component\HttpKernel\EventListener\SerializeControllerResultAttributeListener.php:
//! makes the response of a controller that has a `#[Serialize]` attribute
//! by serializing its result in the request format.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/SerializeControllerResultAttributeListener.php
//!
//! symfony/serializer (for its data collector) and symfony/object-mapper
//! (by symfony/cache) depend on this crate, so the listener is given a
//! [`ResultSerializer`] and a [`ResultMapper`]: those crates implement them
//! behind their `http-kernel` features.
//!
//! The controller's return type is read from its declaration
//! ([`crate::controller::Controller::with_reflection`]). The object mapper,
//! the stream writer, the type resolver and the type cache can be given as
//! closures, which are called on first use.
//!
//! The stream writer of symfony/json-streamer makes all the chunks before
//! the response is sent.

use std::sync::{Arc, LazyLock, OnceLock};

use php2rs_compatibility_tools::value::iteration::{Generator, Keys, foreach};
use php2rs_compatibility_tools::value::reflection::MethodInfo;
use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{Handle, Key, Object, PhpArray, PhpString, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_json_streamer::JsonStreamWriter;
use symfony_type_info::reflection::{Function, Subject};
use symfony_type_info::type_resolver::{TypeResolver, TypeResolverInterface};
use symfony_type_info::{Exception as TypeInfoException, Type, TypeValue};

use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::event::{ControllerArgumentsMetadata, ViewEvent};
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable, to_thrown};
use crate::http_kernel::{KernelEvents, foundation, header_values_of};
use crate::serialize_attribute::{self, Serialize, SerializeObject};

/// `Symfony\Component\HttpKernel\EventListener\SerializeControllerResultAttributeListener`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\SerializeControllerResultAttributeListener";

/// `KernelEvents::VIEW.'.'.Serialize::class`.
static VIEW_EVENT: LazyLock<String> =
    LazyLock::new(|| format!("{}.{}", KernelEvents::VIEW, serialize_attribute::CLASS));

/// What `SerializerInterface::serialize()` threw.
#[derive(Debug, Clone)]
pub enum SerializeError {
    /// `UnsupportedFormatException`, with its `getPrevious()`.
    UnsupportedFormat { previous: Option<Throwable> },
    /// Anything else.
    Other(Throwable),
}

/// `SerializerInterface`: what the listener calls.
pub trait ResultSerializer: Send + Sync {
    /// `serialize($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &PhpArray,
    ) -> Result<PhpString, SerializeError>;
}

/// `ObjectMapperInterface`: what the listener calls.
pub trait ResultMapper: Send + Sync {
    /// `map($source, $target)`, for a class name as the target.
    ///
    /// # Errors
    ///
    /// What the object mapper throws.
    fn map(&self, source: &Object, target: &str) -> Result<Value, Throwable>;
}

/// `StreamWriterInterface`: what the listener calls.
pub trait ResultStreamWriter: Send + Sync {
    /// `write($data, $type, $options)`: the chunks.
    ///
    /// # Errors
    ///
    /// What the stream writer throws.
    fn write(
        &self,
        data: Value,
        type_: &Type,
        options: &PhpArray,
    ) -> Result<Vec<String>, Throwable>;
}

impl ResultStreamWriter for JsonStreamWriter {
    fn write(
        &self,
        data: Value,
        type_: &Type,
        options: &PhpArray,
    ) -> Result<Vec<String>, Throwable> {
        Self::write(self, data, type_, options)
            .map(|written| written.into_iter().collect())
            .map_err(|e| Arc::new(e.to_thrown()) as Throwable)
    }
}

/// `CacheItemPoolInterface`: what the listener calls for the return types
/// of the controllers.
pub trait TypeCache: Send + Sync {
    /// The cached type of `$key`, for a hit.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn get(&self, key: &[u8]) -> Result<Option<Type>, Throwable>;

    /// `save($item->set($type))`.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn save(&self, key: &[u8], type_: Type) -> Result<(), Throwable>;
}

impl<P: CacheItemPoolInterface + ?Sized> TypeCache for P {
    fn get(&self, key: &[u8]) -> Result<Option<Type>, Throwable> {
        let item = self
            .get_item(key)
            .map_err(|e| crate::exception::from_box(Box::new(e)))?;
        if !item.is_hit() {
            return Ok(None);
        }
        Ok(TypeValue::of(&item.get()).cloned())
    }

    fn save(&self, key: &[u8], type_: Type) -> Result<(), Throwable> {
        let mut item = self
            .get_item(key)
            .map_err(|e| crate::exception::from_box(Box::new(e)))?;
        item.set(TypeValue(type_).value());
        CacheItemPoolInterface::save(self, &item);
        Ok(())
    }
}

/// What gives a dependency on first use, or `None`.
type Factory<T> = Arc<dyn Fn() -> Result<Option<Arc<T>>, Throwable> + Send + Sync>;

/// A dependency of the listener: `T|(\Closure(): ?T)|null`.
pub struct Dependency<T: ?Sized> {
    factory: Option<Factory<T>>,
    resolved: Arc<OnceLock<Option<Arc<T>>>>,
}

impl<T: ?Sized> Clone for Dependency<T> {
    fn clone(&self) -> Self {
        Self {
            factory: self.factory.clone(),
            resolved: Arc::clone(&self.resolved),
        }
    }
}

impl<T: ?Sized> Default for Dependency<T> {
    /// `null`.
    fn default() -> Self {
        Self::from(None)
    }
}

impl<T: ?Sized> From<Option<Arc<T>>> for Dependency<T> {
    fn from(dependency: Option<Arc<T>>) -> Self {
        Self {
            factory: None,
            resolved: Arc::new(OnceLock::from(dependency)),
        }
    }
}

impl<T: ?Sized> From<Arc<T>> for Dependency<T> {
    fn from(dependency: Arc<T>) -> Self {
        Self::from(Some(dependency))
    }
}

impl<T: ?Sized> Dependency<T> {
    /// `static fn () => ...`, called on first use.
    pub fn lazy(factory: impl Fn() -> Option<Arc<T>> + Send + Sync + 'static) -> Self {
        Self::fallible(move || Ok(factory()))
    }

    /// `static fn () => ...` that can throw, called on first use; it is
    /// called again after it threw.
    pub fn fallible(
        factory: impl Fn() -> Result<Option<Arc<T>>, Throwable> + Send + Sync + 'static,
    ) -> Self {
        Self {
            factory: Some(Arc::new(factory)),
            resolved: Arc::default(),
        }
    }

    /// `resolve($dependency)`.
    fn get(&self) -> Result<Option<&Arc<T>>, Throwable> {
        if let Some(resolved) = self.resolved.get() {
            return Ok(resolved.as_ref());
        }
        let dependency = match &self.factory {
            Some(factory) => factory()?,
            None => None,
        };
        Ok(self.resolved.get_or_init(|| dependency).as_ref())
    }
}

/// `SerializeControllerResultAttributeListener`.
#[derive(Clone, Default)]
pub struct SerializeControllerResultAttributeListener {
    serializer: Dependency<dyn ResultSerializer>,
    object_mapper: Dependency<dyn ResultMapper>,
    stream_writer: Dependency<dyn ResultStreamWriter>,
    type_resolver: Dependency<dyn TypeResolverInterface>,
    type_cache: Dependency<dyn TypeCache>,
    default_type_resolver: Arc<OnceLock<TypeResolver>>,
}

impl std::fmt::Debug for SerializeControllerResultAttributeListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SerializeControllerResultAttributeListener")
            .finish_non_exhaustive()
    }
}

impl SerializeControllerResultAttributeListener {
    /// `new SerializeControllerResultAttributeListener($serializer)`.
    pub fn new(serializer: impl Into<Dependency<dyn ResultSerializer>>) -> Self {
        Self {
            serializer: serializer.into(),
            ..Self::default()
        }
    }

    /// With `$objectMapper`, for `#[Serialize(map: ...)]`.
    #[must_use]
    pub fn with_object_mapper(
        mut self,
        object_mapper: impl Into<Dependency<dyn ResultMapper>>,
    ) -> Self {
        self.object_mapper = object_mapper.into();
        self
    }

    /// With `$streamWriter`, for `#[Serialize(stream: true)]`.
    #[must_use]
    pub fn with_stream_writer(
        mut self,
        stream_writer: impl Into<Dependency<dyn ResultStreamWriter>>,
    ) -> Self {
        self.stream_writer = stream_writer.into();
        self
    }

    /// With `$typeResolver`, which gives the return type of a controller;
    /// `TypeResolver::create()` by default.
    #[must_use]
    pub fn with_type_resolver(
        mut self,
        type_resolver: impl Into<Dependency<dyn TypeResolverInterface>>,
    ) -> Self {
        self.type_resolver = type_resolver.into();
        self
    }

    /// With `$typeCache`, the cache of the return types of controllers.
    #[must_use]
    pub fn with_type_cache(mut self, type_cache: impl Into<Dependency<dyn TypeCache>>) -> Self {
        self.type_cache = type_cache.into();
        self
    }

    /// `onView($event)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` without a serializer, an
    /// `UnsupportedMediaTypeHttpException` for a format the serializer
    /// does not support, and what the components or the response throw.
    pub fn on_view(&self, event: &mut ControllerAttributeEvent) -> Result<(), Throwable> {
        let Some(attribute) = SerializeObject::of(&event.attribute).cloned() else {
            return Ok(());
        };
        let AttributeKernelEvent::View(kernel_event) = &mut event.kernel_event else {
            return Ok(());
        };

        if attribute.stream {
            if self.stream_writer.get()?.is_none() {
                return Err(missing("json-streamer", "\"stream\" option of the "));
            }
        } else if self.serializer.get()?.is_none() {
            return Err(missing("serializer", ""));
        }

        let request = kernel_event.get_request().clone();
        let format = request
            .with_mut(|r| r.get_request_format(Some("json")))
            .map_err(foundation)?
            .unwrap_or_default();
        let format = String::from_utf8_lossy(format.as_bytes()).into_owned();

        if attribute.stream && format != "json" {
            return Err(unsupported_format(&format, None));
        }

        let mut controller_result = kernel_event.get_controller_result().clone();
        if let Some(map) = &attribute.map {
            controller_result = self.map(controller_result, map)?;
        }

        if attribute.stream
            && let Some(stream_writer) = self.stream_writer.get()?
        {
            let type_ =
                self.resolve_type(&controller_result, attribute.map.as_deref(), kernel_event)?;
            let data = stream_writer.write(controller_result, &type_, &attribute.context)?;
            let headers = merge_headers(&attribute, &request, &format);
            let headers =
                ResponseHeaderBag::new(header_values_of(&headers)?).map_err(foundation)?;
            let chunks = CallbackOrChunks::Chunks(data.into_iter().map(PhpString::from).collect());
            let response =
                streamed_response::new(chunks, attribute.code, headers).map_err(foundation)?;
            kernel_event.set_response(Handle::new(response));
            return Ok(());
        }

        let Some(serializer) = self.serializer.get()? else {
            return Err(missing("serializer", ""));
        };
        let data = match serializer.serialize(&controller_result, &format, &attribute.context) {
            Ok(data) => data,
            Err(SerializeError::UnsupportedFormat { previous }) => {
                return Err(unsupported_format(&format, previous));
            }
            Err(SerializeError::Other(e)) => return Err(e),
        };

        let headers = merge_headers(&attribute, &request, &format);
        let headers = ResponseHeaderBag::new(header_values_of(&headers)?).map_err(foundation)?;
        let response = Response::new(Some(data), attribute.code, headers).map_err(foundation)?;

        kernel_event.set_response(Handle::new(response));
        Ok(())
    }

    /// `map($value, $class)`.
    fn map(&self, value: Value, class: &str) -> Result<Value, Throwable> {
        let Some(object_mapper) = self.object_mapper.get()? else {
            return Err(missing("object-mapper", "\"map\" option of the "));
        };
        let object = match value {
            Value::Array(array) => {
                let mut mapped = PhpArray::new();
                for (key, item) in array.iter() {
                    mapped.insert(
                        key.clone(),
                        map_item(object_mapper.as_ref(), item.clone(), class)?,
                    );
                }
                return Ok(Value::Array(mapped));
            }
            Value::Object(object) => object,
            other => return Ok(other),
        };
        if !object.instance_of("Traversable") {
            return map_item(object_mapper.as_ref(), Value::Object(object), class);
        }

        let object_mapper = Arc::clone(object_mapper);
        let class = class.to_owned();
        // the traversal starts when the mapped iterable is read
        let mut items = None;
        Ok(Generator::object(std::iter::from_fn(move || {
            let items = items.get_or_insert_with(|| foreach_pairs(&object).into_iter());
            let pair = items.next()?;
            Some(pair.and_then(|(key, item)| {
                map_item(object_mapper.as_ref(), item, &class)
                    .map(|item| (key, item))
                    .map_err(|e| to_thrown(&*e))
            }))
        })))
    }

    /// `resolveType($controllerResult, $map, $event)`.
    fn resolve_type(
        &self,
        controller_result: &Value,
        map: Option<&str>,
        event: &ViewEvent,
    ) -> Result<Type, Throwable> {
        if let Some(map) = map {
            let iterable = match controller_result {
                Value::Array(_) => true,
                Value::Object(object) => object.instance_of("Traversable"),
                _ => false,
            };
            return Ok(if iterable {
                Type::list(Some(Type::object_of(map))).map_err(|e| Arc::new(e) as Throwable)?
            } else if controller_result.is_null() {
                Type::null()
            } else {
                Type::object_of(map)
            });
        }

        let controller = event
            .controller_metadata
            .as_ref()
            .map(ControllerArgumentsMetadata::get_controller);
        let reflector = controller.as_ref().and_then(|c| c.reflection());

        // anonymous functions are left out: the name of one doesn't identify
        // it
        let key = reflector
            .filter(|r| !r.name.contains("{closure"))
            .map(|r| rawurlencode(format!("{}::{}", r.class, r.name).as_bytes()));
        let Some((key, cache)) = key.zip(self.type_cache_when(reflector)?) else {
            return self.resolve_return_type(reflector);
        };

        if let Some(type_) = cache.get(&key)? {
            return Ok(type_);
        }
        let type_ = self.resolve_return_type(reflector)?;
        cache.save(&key, type_.clone())?;
        Ok(type_)
    }

    /// The type cache, resolved only for a controller that a name
    /// identifies.
    fn type_cache_when(
        &self,
        reflector: Option<&MethodInfo>,
    ) -> Result<Option<&Arc<dyn TypeCache>>, Throwable> {
        if reflector.is_none_or(|r| r.name.contains("{closure")) {
            return Ok(None);
        }
        self.type_cache.get()
    }

    /// `resolveReturnType($reflector)`.
    fn resolve_return_type(&self, reflector: Option<&MethodInfo>) -> Result<Type, Throwable> {
        let subject = match reflector {
            Some(r) if r.class.is_empty() => Subject::Function(Function::Function {
                function: r,
                scope_class: None,
            }),
            Some(r) => Subject::Function(Function::Method(r)),
            None => Subject::Value(&Value::Null),
        };
        let resolved = match self.type_resolver.get()? {
            Some(resolver) => resolver.resolve(&subject, None),
            None => self
                .default_type_resolver
                .get_or_init(|| TypeResolver::create(None))
                .resolve(&subject, None),
        };
        resolved.map_err(|e| {
            if !matches!(e, TypeInfoException::Unsupported { .. }) {
                return Arc::new(e) as Throwable;
            }
            PhpException::new(
                PhpClass::LogicException,
                format!(
                    "The \"stream\" option of the \"#[{}]\" attribute requires the \"map\" option or a return type on the controller: {}",
                    serialize_attribute::CLASS,
                    e.message()
                ),
            )
            .with_previous(Arc::new(e))
            .throwable()
        })
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(VIEW_EVENT.as_str(), Subscription::Method("onView"))]
    }
}

/// The `\LogicException` for a component that is not installed.
fn missing(component: &str, option: &str) -> Throwable {
    PhpException::new(
        PhpClass::LogicException,
        format!(
            "The \"symfony/{component}\" component is required to use the {option}\"#[{}]\" attribute. Try running \"composer require symfony/{component}\".",
            serialize_attribute::CLASS
        ),
    )
    .throwable()
}

/// `new UnsupportedMediaTypeHttpException("Unsupported format ...")`.
fn unsupported_format(format: &str, previous: Option<Throwable>) -> Throwable {
    HttpException::unsupported_media_type(HttpArgs {
        message: PhpString::from(format!("Unsupported format \"{format}\".")),
        previous,
        ..HttpArgs::default()
    })
    .throwable()
}

/// `\is_object($item) ? $objectMapper->map($item, $class) : $item`.
fn map_item(
    object_mapper: &dyn ResultMapper,
    item: Value,
    class: &str,
) -> Result<Value, Throwable> {
    match item {
        Value::Object(object) => object_mapper.map(&object, class),
        other => Ok(other),
    }
}

/// `foreach ($value as $key => $item)` over a `\Traversable`; its error is
/// the only item when it cannot start.
fn foreach_pairs(object: &Object) -> Pairs {
    match foreach(object.as_ref(), Keys::With) {
        Some(Ok(pairs)) => pairs.collect(),
        Some(Err(thrown)) => vec![Err(thrown)],
        None => Vec::new(),
    }
}

type Pairs = Vec<Result<(Value, Value), php2rs_compatibility_tools::value::Thrown>>;

/// `mergeHeaders($attribute, $request, $format)`: the attribute's headers
/// with lowercase names, and a `content-type` for the format when they
/// have none.
fn merge_headers(
    attribute: &Serialize,
    request: &symfony_http_foundation::request_stack::RequestHandle,
    format: &str,
) -> PhpArray {
    let mut headers = PhpArray::new();
    for (name, value) in attribute.headers.iter() {
        let name = name.to_value().to_php_string().unwrap_or_default();
        headers.insert(
            Key::from_bytes(&name.as_bytes().to_ascii_lowercase()),
            value.clone(),
        );
    }

    if !headers.contains_key(&Key::from("content-type")) {
        let mime_type = request.with(|r| r.get_mime_type(format.as_bytes()));
        headers.insert("content-type", mime_type.map_or(Value::Null, Value::String));
    }

    headers
}

impl Callable for SerializeControllerResultAttributeListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let result = match method {
            "onView" => match event.downcast_mut::<ControllerAttributeEvent>() {
                Some(event) => self.on_view(event),
                None => Err(PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "{CLASS}::onView(): Argument #1 ($event) must be of type {}",
                        ControllerAttributeEvent::CLASS
                    ),
                )
                .throwable()),
            },
            other => return Err(UndefinedMethod::error(CLASS, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for SerializeControllerResultAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
