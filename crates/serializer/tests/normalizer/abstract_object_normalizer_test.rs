//! AbstractObjectNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/AbstractObjectNormalizerTest.php

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::{ArrayObject, StdClass};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, Visibility, engine,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::mapping::factory::{
    ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::mapping::{
    AttributeMetadata, ClassDiscriminatorFromClassMetadata, ClassDiscriminatorMapping,
    ClassDiscriminatorResolverInterface, ClassMetadata,
};
use php2rs_rustfony_serializer::name_converter::{
    CamelCaseToSnakeCaseNameConverter, MetadataAwareNameConverter, NameConverterInterface,
};
use php2rs_rustfony_serializer::normalizer::abstract_normalizer::{
    self, AllowedAttributes, CALLBACKS, FILTER_BOOL, NormalizerBehavior, OBJECT_TO_POPULATE,
};
use php2rs_rustfony_serializer::normalizer::abstract_object_normalizer::{
    self as object_fns, DEEP_OBJECT_TO_POPULATE, DISABLE_TYPE_ENFORCEMENT, ENABLE_MAX_DEPTH,
    ENABLE_TYPE_CONVERSION, EXCLUDE_FROM_CACHE_KEY,
};
use php2rs_rustfony_serializer::normalizer::date_time_normalizer::FORMAT_KEY as DATETIME_FORMAT;
use php2rs_rustfony_serializer::normalizer::{
    AbstractNormalizer, AbstractObjectNormalizer, ArrayDenormalizer, BackedEnumNormalizer,
    COLLECT_DENORMALIZATION_ERRORS, CustomNormalizer, DateTimeNormalizer,
    DenormalizerAwareInterface, DenormalizerInterface, GetSetMethodNormalizer,
    GetSetMethodNormalizerArgs, NormalizerInterface, ObjectNormalizer, ObjectNormalizerArgs,
    ObjectNormalizerBehavior, PropertyNormalizer, PropertyNormalizerArgs, SupportedTypes,
    SupportedTypesInterface,
};
use php2rs_rustfony_serializer::php::ArrayExt;
use php2rs_rustfony_serializer::php::attribute::{Attribute, ClassAttributes};
use php2rs_rustfony_serializer::{
    ClassOrObject, Component, Context, Error, Link, LinkSlot, Result, SerializerAwareInterface,
    SerializerComponent,
};
use rstest::rstest;
use symfony_deprecation_contracts::collect;
use symfony_property_info::extractor::{PhpDocExtractor, PhpStanExtractor, ReflectionExtractor};
use symfony_property_info::{PropertyInfoExtractor, PropertyTypeExtractor};
use symfony_type_info::Type;

/// `TraceableSerializer::DEBUG_TRACE_ID`.
const DEBUG_TRACE_ID: &str = "debug_trace_id";

use crate::declared::{self, assert_equals};
use crate::normalizer::support::{ctx, expect_error, serializer};

fn local(name: &str) -> String {
    declared::class(&format!("Normalizer\\{name}"))
}

fn fixture(name: &str) -> String {
    declared::fixture(name)
}

fn features(name: &str) -> String {
    declared::class(&format!("Normalizer\\Features\\{name}"))
}

// --- The normalizers the test file declares ---

/// Which subclass of `AbstractObjectNormalizer` a [`TestNormalizer`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `AbstractObjectNormalizerDummy`.
    Dummy,
    /// `ObjectToPopulateRecordingNormalizer`.
    Recording,
    /// `AbstractObjectNormalizerWithMetadata`.
    WithMetadata,
    /// `AbstractObjectNormalizerCollectionDummy`.
    Collection,
    /// `AbstractObjectNormalizerWithMetadataAndPropertyTypeExtractors`.
    WithTypeExtractors,
    /// `new class extends AbstractObjectNormalizer { ... }`: the default
    /// `isAllowedAttribute()`, and `setAttributeValue()` writes the
    /// property.
    Anonymous,
}

impl Kind {
    fn class(self) -> &'static str {
        match self {
            Self::Dummy => {
                "Symfony\\Component\\Serializer\\Tests\\Normalizer\\AbstractObjectNormalizerDummy"
            }
            Self::Recording => {
                "Symfony\\Component\\Serializer\\Tests\\Normalizer\\ObjectToPopulateRecordingNormalizer"
            }
            Self::WithMetadata => {
                "Symfony\\Component\\Serializer\\Tests\\Normalizer\\AbstractObjectNormalizerWithMetadata"
            }
            Self::Collection => {
                "Symfony\\Component\\Serializer\\Tests\\Normalizer\\AbstractObjectNormalizerCollectionDummy"
            }
            Self::WithTypeExtractors => {
                "Symfony\\Component\\Serializer\\Tests\\Normalizer\\AbstractObjectNormalizerWithMetadataAndPropertyTypeExtractors"
            }
            Self::Anonymous => "class@anonymous",
        }
    }
}

/// The arguments of `AbstractObjectNormalizer::__construct()`.
#[derive(Default)]
struct Args {
    class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
    name_converter: Option<Arc<dyn NameConverterInterface>>,
    property_type_extractor: Option<Arc<dyn PropertyTypeExtractor>>,
    class_discriminator_resolver: Option<Arc<dyn ClassDiscriminatorResolverInterface>>,
    default_context: PhpArray,
}

type ExtractFn =
    dyn Fn(&TestNormalizer, &Object, Option<&str>, &Context) -> Result<Vec<String>> + Send + Sync;
type GetFn =
    dyn Fn(&TestNormalizer, &Object, &str, Option<&str>, &Context) -> Result<Value> + Send + Sync;
type ChildContextFn =
    dyn Fn(&TestNormalizer, &Context, &str, Option<&str>) -> Result<Context> + Send + Sync;
type AllowedFn =
    dyn Fn(&TestNormalizer, ClassOrObject<'_>, &Context) -> Result<AllowedAttributes> + Send + Sync;
type ConstructorFn = dyn Fn(&Context, &ClassInfo) -> Option<MethodInfo> + Send + Sync;
type SupportsFn =
    dyn Fn(&TestNormalizer, &Value, Option<&str>, &Context) -> Result<bool> + Send + Sync;

/// The methods an anonymous subclass (`new class extends
/// AbstractObjectNormalizerDummy { ... }`) overrides.
#[derive(Default)]
struct Hooks {
    /// The anonymous class's name.
    class: Option<String>,
    /// The class of `getSupportedTypes()`.
    supported_type: Option<String>,
    extract_attributes: Option<Box<ExtractFn>>,
    get_attribute_value: Option<Box<GetFn>>,
    create_child_context: Option<Box<ChildContextFn>>,
    get_allowed_attributes: Option<Box<AllowedFn>>,
    supports_normalization: Option<Box<SupportsFn>>,
    get_constructor: Option<Box<ConstructorFn>>,
}

/// The subclasses of `AbstractObjectNormalizer` the test file declares.
struct TestNormalizer {
    kind: Kind,
    inner: AbstractObjectNormalizer,
    hooks: Hooks,
    /// The public properties a subclass records into
    /// (`ObjectToPopulateRecordingNormalizer::$objectsToPopulate`, ...).
    state: Mutex<PhpArray>,
}

impl fmt::Debug for TestNormalizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestNormalizer")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl TestNormalizer {
    fn new(kind: Kind, args: Args) -> Arc<Self> {
        Self::with_hooks(kind, args, Hooks::default())
    }

    fn with_hooks(kind: Kind, args: Args, hooks: Hooks) -> Arc<Self> {
        declared::declare();
        let inner = AbstractObjectNormalizer::new(
            args.class_metadata_factory,
            args.name_converter,
            args.property_type_extractor,
            args.class_discriminator_resolver,
            None,
            &args.default_context,
        )
        .unwrap();
        Arc::new(Self {
            kind,
            inner,
            hooks,
            state: Mutex::new(PhpArray::new()),
        })
    }

    /// `new AbstractObjectNormalizerWithMetadata()`.
    fn with_metadata() -> Arc<Self> {
        let factory = attribute_factory();
        Self::new(
            Kind::WithMetadata,
            Args {
                class_metadata_factory: Some(factory.clone()),
                name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
                ..Args::default()
            },
        )
    }

    /// `new AbstractObjectNormalizerWithMetadataAndPropertyTypeExtractors()`.
    fn with_type_extractors() -> Arc<Self> {
        Self::new(
            Kind::WithTypeExtractors,
            Args {
                class_metadata_factory: Some(attribute_factory()),
                property_type_extractor: Some(Arc::new(PropertyInfoExtractor::new(
                    vec![],
                    vec![
                        Arc::new(PhpDocExtractor::default()),
                        Arc::new(ReflectionExtractor::default()),
                    ],
                    vec![],
                    vec![],
                    vec![],
                ))),
                ..Args::default()
            },
        )
    }

    /// `$normalizer->$name`.
    fn state(&self, name: &str) -> Value {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_str(name)
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `$this->$name = $value`.
    fn set_state(&self, name: &str, value: Value) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name, value);
    }

    /// `$this->$name[$key] = $value`.
    fn set_state_entry(&self, name: &str, key: &str, value: Value) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let mut entries = state
            .get_str(name)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        entries.insert(key, value);
        state.insert(name, Value::Array(entries));
    }

    /// `parent::createChildContext($parentContext, $attribute, $format)`.
    fn parent_create_child_context(
        &self,
        parent_context: &Context,
        attribute: &str,
        format: Option<&str>,
    ) -> Context {
        object_fns::create_child_context(&self.inner, parent_context, attribute, format)
    }

    fn denormalize(&self, data: impl Into<Value>, ty: &str) -> Result<Value> {
        DenormalizerInterface::denormalize(self, data.into(), ty, None, &ctx())
    }

    fn denormalize_with(
        &self,
        data: impl Into<Value>,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        DenormalizerInterface::denormalize(self, data.into(), ty, format, context)
    }
}

impl NormalizerBehavior for TestNormalizer {
    fn abstract_normalizer(&self) -> &AbstractNormalizer {
        &self.inner.base
    }

    fn static_class(&self) -> &str {
        self.hooks
            .class
            .as_deref()
            .unwrap_or_else(|| self.kind.class())
    }

    fn is_allowed_attribute(
        &self,
        class_or_object: ClassOrObject<'_>,
        attribute: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let _ = (class_or_object, format);
        Ok(match self.kind {
            Kind::Dummy | Kind::Recording => ["foo", "baz", "quux", "value"].contains(&attribute),
            Kind::Collection => true,
            Kind::WithMetadata | Kind::WithTypeExtractors | Kind::Anonymous => {
                self.inner.base.is_allowed_attribute(attribute, context)
            }
        })
    }

    fn get_allowed_attributes(
        &self,
        class_or_object: ClassOrObject<'_>,
        context: &Context,
    ) -> Result<AllowedAttributes> {
        if let Some(hook) = &self.hooks.get_allowed_attributes {
            return hook(self, class_or_object, context);
        }
        object_fns::get_allowed_attributes(self, class_or_object, context)
    }

    fn get_constructor(
        &self,
        _: &mut PhpArray,
        _: &str,
        context: &mut Context,
        reflection_class: &ClassInfo,
        _: &AllowedAttributes,
    ) -> Result<Option<MethodInfo>> {
        if let Some(hook) = &self.hooks.get_constructor {
            return Ok(hook(context, reflection_class));
        }
        Ok(reflection_class.constructor().cloned())
    }

    fn instantiate_object(
        &self,
        data: &mut PhpArray,
        class: &str,
        context: &mut Context,
        reflection_class: &ClassInfo,
        allowed_attributes: &AllowedAttributes,
        format: Option<&str>,
    ) -> Result<Object> {
        object_fns::instantiate_object(
            self,
            data,
            class,
            context,
            reflection_class,
            allowed_attributes,
            format,
        )
    }

    fn denormalize_parameter(
        &self,
        class: &ClassInfo,
        parameter: &ParameterInfo,
        parameter_name: &str,
        parameter_data: Value,
        context: &Context,
        format: Option<&str>,
    ) -> Result<Value> {
        object_fns::denormalize_parameter(
            self,
            class,
            parameter,
            parameter_name,
            parameter_data,
            context,
            format,
        )
    }

    fn create_child_context(
        &self,
        parent_context: &Context,
        attribute: &str,
        format: Option<&str>,
    ) -> Result<Context> {
        if let Some(hook) = &self.hooks.create_child_context {
            return hook(self, parent_context, attribute, format);
        }
        Ok(self.parent_create_child_context(parent_context, attribute, format))
    }
}

impl ObjectNormalizerBehavior for TestNormalizer {
    fn abstract_object_normalizer(&self) -> &AbstractObjectNormalizer {
        &self.inner
    }

    fn extract_attributes(
        &self,
        object: &Object,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Vec<String>> {
        if let Some(hook) = &self.hooks.extract_attributes {
            return hook(self, object, format, context);
        }
        Ok(Vec::new())
    }

    fn get_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        if let Some(hook) = &self.hooks.get_attribute_value {
            return hook(self, object, attribute, format, context);
        }
        if self.kind == Kind::Recording {
            return engine::read_property(object, attribute).map_err(Error::php);
        }
        Ok(Value::Null)
    }

    fn set_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        value: Value,
        _: Option<&str>,
        context: &Context,
    ) -> Result<()> {
        match self.kind {
            Kind::Dummy | Kind::Collection | Kind::Anonymous => {
                engine::write_property(object, attribute, value).map_err(Error::php)
            }
            Kind::Recording => {
                let populate = context
                    .get_str(OBJECT_TO_POPULATE)
                    .cloned()
                    .unwrap_or(Value::Null);
                self.set_state_entry("objectsToPopulate", attribute, populate);
                Ok(())
            }
            Kind::WithMetadata | Kind::WithTypeExtractors => {
                if engine::property_exists(object, attribute) {
                    engine::write_property(object, attribute, value).map_err(Error::php)?;
                }
                Ok(())
            }
        }
    }
}

impl SupportedTypesInterface for TestNormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        match &self.hooks.supported_type {
            Some(class) => vec![(class.clone(), Some(true))],
            None => vec![("*".to_owned(), Some(false))],
        }
    }
}

impl NormalizerInterface for TestNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        object_fns::normalize(self, data, format, context)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        if let Some(hook) = &self.hooks.supports_normalization {
            return hook(self, data, format, context);
        }
        Ok(object_fns::supports_normalization(data))
    }
}

impl DenormalizerInterface for TestNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        object_fns::denormalize(self, data, ty, format, context)
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        object_fns::supports_denormalization(self, ty)
    }
}

impl SerializerAwareInterface for TestNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.inner.base.serializer.set(serializer);
    }
}

impl SerializerComponent for TestNormalizer {
    fn debug_type(&self) -> String {
        self.static_class().to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}

#[derive(Debug)]
/// `SerializerCollectionDummy`: the first of its normalizers that supports
/// the data denormalizes it.
struct SerializerCollectionDummy {
    normalizers: Vec<Component>,
}

impl SupportedTypesInterface for SerializerCollectionDummy {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![("*".to_owned(), Some(false))]
    }
}

impl DenormalizerInterface for SerializerCollectionDummy {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        for normalizer in &self.normalizers {
            if let Some(normalizer) = normalizer.as_denormalizer()
                && normalizer.supports_denormalization(&data, ty, format, context)?
            {
                return normalizer.denormalize(data, ty, format, context);
            }
        }
        Ok(Value::Null)
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        _: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(true)
    }
}

impl SerializerComponent for SerializerCollectionDummy {
    fn debug_type(&self) -> String {
        local("SerializerCollectionDummy")
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

/// `ArrayDenormalizerDummy`.
#[derive(Debug, Default)]
struct ArrayDenormalizerDummy {
    serializer: LinkSlot,
}

impl ArrayDenormalizerDummy {
    fn serializer(&self) -> Component {
        self.serializer.get().expect("a serializer")
    }
}

impl SupportedTypesInterface for ArrayDenormalizerDummy {
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        let serializer = self.serializer();
        let denormalizer = serializer.as_denormalizer().expect("a denormalizer");
        denormalizer.get_supported_types(format)
    }
}

impl DenormalizerInterface for ArrayDenormalizerDummy {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let serializer = self.serializer();
        let denormalizer = serializer.as_denormalizer().expect("a denormalizer");
        let ty = &ty[..ty.len() - 2];
        let Value::Array(mut data) = data else {
            return Ok(data);
        };
        for (key, value) in data.clone().iter() {
            data.insert(
                key.clone(),
                denormalizer.denormalize(value.clone(), ty, format, context)?,
            );
        }
        Ok(Value::Array(data))
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        let Some(item) = ty.strip_suffix("[]") else {
            return Ok(false);
        };
        let serializer = self.serializer();
        let denormalizer = serializer.as_denormalizer().expect("a denormalizer");
        denormalizer.supports_denormalization(data, item, format, context)
    }
}

impl SerializerAwareInterface for ArrayDenormalizerDummy {
    fn set_serializer(&self, serializer: Link) {
        self.serializer.set(serializer);
    }
}

impl SerializerComponent for ArrayDenormalizerDummy {
    fn debug_type(&self) -> String {
        local("ArrayDenormalizerDummy")
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}

/// `$this->createStub(PhpDocExtractor::class)` whose `getType()` gives
/// `$types` on the first calls and `null` after them.
struct TypeStub(Mutex<VecDeque<Option<Type>>>);

impl PropertyTypeExtractor for TypeStub {
    fn get_type(
        &self,
        _: &str,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> std::result::Result<Option<Type>, symfony_type_info::Exception> {
        Ok(self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .flatten())
    }
}

// --- Helpers ---

fn attribute_factory() -> Arc<ClassMetadataFactory> {
    Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )))
}

fn dummy() -> Arc<TestNormalizer> {
    TestNormalizer::new(Kind::Dummy, Args::default())
}

/// `new ObjectNormalizer($classMetadataFactory, new
/// MetadataAwareNameConverter($classMetadataFactory))`.
fn metadata_object_normalizer() -> ObjectNormalizer {
    declared::declare();
    let factory = attribute_factory();
    ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

fn snake_case_object_normalizer() -> ObjectNormalizer {
    declared::declare();
    ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(attribute_factory()),
        name_converter: Some(Arc::new(CamelCaseToSnakeCaseNameConverter::new(None, true))),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

fn object(value: &Value) -> &Object {
    value.as_object().expect("an object")
}

#[track_caller]
fn assert_instance_of(class: &str, value: &Value) {
    let object = object(value);
    assert!(
        php2rs_rustfony_serializer::php::instance_of(object, class),
        "{} is not a {class}",
        object.class()
    );
}

/// The full messages of the deprecations.
fn messages(deprecations: &[symfony_deprecation_contracts::Deprecation]) -> Vec<String> {
    deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect()
}

fn nested_data() -> PhpArray {
    php_array![
        "one" => php_array![
            "two" => php_array!["three" => "foo"],
            "four" => "quux",
        ],
        "foo" => "notfoo",
        "baz" => "baz",
    ]
}

fn extra_false() -> Context {
    php_array!["allow_extra_attributes" => false]
}

// --- Tests ---

#[test]
fn testDenormalize() {
    let normalizer = dummy();
    let data = normalizer
        .denormalize(
            php_array!["foo" => "foo", "bar" => "bar", "baz" => "baz"],
            &local("Dummy"),
        )
        .unwrap();
    let data = object(&data);
    assert_eq!(Value::from("foo"), declared::get(data, "foo"));
    assert_eq!(Value::Null, declared::get(data, "bar"));
    assert_eq!(Value::from("baz"), declared::get(data, "baz"));
}

#[test]
fn testInstantiateObjectDenormalizer() {
    let mut data = php_array!["foo" => "foo", "bar" => "bar", "baz" => "baz"];
    let class = local("Dummy");
    let mut context = ctx();
    let normalizer = dummy();
    let reflection = php2rs_rustfony_serializer::php::class_info(&class).unwrap();
    let object = normalizer
        .instantiate_object(
            &mut data,
            &class,
            &mut context,
            &reflection,
            &Some(Vec::new()),
            None,
        )
        .unwrap();
    assert!(php2rs_rustfony_serializer::php::instance_of(
        &object, &class
    ));
}

#[test]
fn testDenormalizeWithExtraAttribute() {
    let normalizer = TestNormalizer::new(
        Kind::Dummy,
        Args {
            class_metadata_factory: Some(attribute_factory()),
            ..Args::default()
        },
    );
    expect_error(
        normalizer.denormalize_with(
            php_array!["fooFoo" => "foo"],
            &local("Dummy"),
            Some("any"),
            &extra_false(),
        ),
        "ExtraAttributesException",
        Some("Extra attributes are not allowed (\"fooFoo\" is unknown)."),
    );
}

#[test]
fn testDenormalizeWithExtraAttributes() {
    let normalizer = TestNormalizer::new(
        Kind::Dummy,
        Args {
            class_metadata_factory: Some(attribute_factory()),
            ..Args::default()
        },
    );
    expect_error(
        normalizer.denormalize_with(
            php_array!["fooFoo" => "foo", "fooBar" => "bar"],
            &local("Dummy"),
            Some("any"),
            &extra_false(),
        ),
        "ExtraAttributesException",
        Some("Extra attributes are not allowed (\"fooFoo\", \"fooBar\" are unknown)."),
    );
}

#[test]
fn testDenormalizeWithExtraAttributesAndNoGroupsWithMetadataFactory() {
    let normalizer = TestNormalizer::with_metadata();
    expect_error(
        normalizer.denormalize_with(
            php_array!["fooFoo" => "foo", "fooBar" => "bar", "bar" => "bar"],
            &local("Dummy"),
            Some("any"),
            &extra_false(),
        ),
        "ExtraAttributesException",
        Some("Extra attributes are not allowed (\"fooFoo\", \"fooBar\" are unknown)."),
    );
}

#[test]
fn testDenormalizePlainObject() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let plain = StdClass::object(php_array!["foo" => "bar"]);
    let class = local("DummyWithPlainObject");
    let dummy = normalizer
        .denormalize(
            php_array!["plainObject" => plain].into(),
            &class,
            None,
            &ctx(),
        )
        .unwrap();
    assert_instance_of(&class, &dummy);
    let plain = declared::get(object(&dummy), "plainObject");
    assert_instance_of("stdClass", &plain);
    assert_eq!(Value::from("bar"), declared::get(object(&plain), "foo"));
}

#[test]
fn testDenormalizeWithDuplicateNestedAttributes() {
    let normalizer = TestNormalizer::with_metadata();
    expect_error(
        normalizer.denormalize_with(
            PhpArray::new(),
            &local("DuplicateValueNestedDummy"),
            Some("any"),
            &ctx(),
        ),
        "LogicException",
        Some(
            "Duplicate serialized path: \"one,two,three\" used for properties \"foo\" and \"bar\".",
        ),
    );
}

#[test]
fn testDenormalizeWithNestedAttributesWithoutMetadata() {
    let normalizer = dummy();
    let test = normalizer
        .denormalize_with(nested_data(), &local("NestedDummy"), Some("any"), &ctx())
        .unwrap();
    let test = object(&test);
    assert_eq!(Value::from("notfoo"), declared::get(test, "foo"));
    assert_eq!(Value::from("baz"), declared::get(test, "baz"));
    assert_eq!(Value::Null, declared::get(test, "notfoo"));
}

#[test]
fn testDenormalizeWithSnakeCaseNestedAttributes() {
    let normalizer = snake_case_object_normalizer();
    let test = normalizer
        .denormalize(
            php_array!["one" => php_array!["two_three" => "fooBar"]].into(),
            &local("SnakeCaseNestedDummy"),
            Some("any"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from("fooBar"),
        declared::get(object(&test), "fooBar")
    );
}

#[test]
fn testNormalizeWithSnakeCaseNestedAttributes() {
    let normalizer = snake_case_object_normalizer();
    let dummy = declared::new(&local("SnakeCaseNestedDummy"), &[]);
    engine::write_property(&dummy, "fooBar", "fooBar".into()).unwrap();
    let test = normalizer
        .normalize(&Value::Object(dummy), Some("any"), &ctx())
        .unwrap();
    assert_eq!(
        Value::from(php_array!["one" => php_array!["two_three" => "fooBar"]]),
        test
    );
}

#[test]
fn testDenormalizeWithNestedAttributes() {
    let normalizer = TestNormalizer::with_metadata();
    let test = normalizer
        .denormalize_with(nested_data(), &local("NestedDummy"), Some("any"), &ctx())
        .unwrap();
    let test = object(&test);
    assert_eq!(Value::from("baz"), declared::get(test, "baz"));
    assert_eq!(Value::from("foo"), declared::get(test, "foo"));
    assert_eq!(Value::from("quux"), declared::get(test, "quux"));
    assert_eq!(Value::from("notfoo"), declared::get(test, "notfoo"));
}

#[test]
fn testDenormalizeWithNestedAttributesDuplicateKeys() {
    let normalizer = TestNormalizer::with_metadata();
    expect_error(
        normalizer.denormalize_with(
            php_array!["one" => php_array!["four" => "quux"], "quux" => "notquux"],
            &local("DuplicateKeyNestedDummy"),
            Some("any"),
            &ctx(),
        ),
        "LogicException",
        Some(
            "Duplicate values for key \"quux\" found. One value is set via the SerializedPath attribute: \"one->four\", the other one is set via the SerializedName attribute: \"notquux\".",
        ),
    );
}

fn assert_prefers_serialized_name(class: &str) {
    let normalizer = TestNormalizer::with_metadata();
    let class = local(class);
    let object1 = normalizer
        .denormalize_with(
            php_array!["subproject" => "from raw key", "subproject_id" => "from serialized name"],
            &class,
            Some("any"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from("from serialized name"),
        declared::get(object(&object1), "subproject")
    );
    let object2 = normalizer
        .denormalize_with(
            php_array!["subproject_id" => "from serialized name", "subproject" => "from raw key"],
            &class,
            Some("any"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from("from serialized name"),
        declared::get(object(&object2), "subproject")
    );
}

#[test]
fn testDenormalizePrefersSerializedNameOverRawPropertyName() {
    assert_prefers_serialized_name("SerializedNameDuplicateRawKeyDummy");
}

#[test]
fn testDenormalizePrefersSerializedNameOverRawPropertyNameInConstructor() {
    assert_prefers_serialized_name("SerializedNameDuplicateRawKeyConstructorDummy");
}

#[test]
fn testDenormalizeReportsRawPropertyNameAsExtraAttribute() {
    let normalizer = TestNormalizer::with_metadata();
    expect_error(
        normalizer.denormalize_with(
            php_array!["subproject" => "from raw key", "subproject_id" => "from serialized name"],
            &local("SerializedNameDuplicateRawKeyDummy"),
            Some("any"),
            &extra_false(),
        ),
        "ExtraAttributesException",
        Some("Extra attributes are not allowed (\"subproject\" is unknown)."),
    );
}

#[test]
fn testDenormalizeUsingRawPropertyNameInsteadOfSerializedNameIsDeprecated() {
    let normalizer = TestNormalizer::with_metadata();
    let (result, deprecations) = collect(|| {
        normalizer.denormalize_with(
            php_array!["subproject" => "from raw key"],
            &local("SerializedNameDuplicateRawKeyDummy"),
            Some("any"),
            &ctx(),
        )
    });
    assert_eq!(
        vec![
            "Since symfony/serializer 8.2: Denormalizing the \"subproject\" property of class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\SerializedNameDuplicateRawKeyDummy\" from its PHP name is deprecated and the key will be ignored in 9.0, use the \"subproject_id\" key instead."
        ],
        messages(&deprecations)
    );
    assert_eq!(
        Value::from("from raw key"),
        declared::get(object(&result.unwrap()), "subproject")
    );
}

#[test]
fn testDenormalizeWithNestedAttributesInConstructor() {
    let normalizer = TestNormalizer::with_metadata();
    let test = normalizer
        .denormalize_with(
            nested_data(),
            &local("NestedDummyWithConstructor"),
            Some("any"),
            &ctx(),
        )
        .unwrap();
    let test = object(&test);
    assert_eq!(Value::from("foo"), declared::get(test, "foo"));
    assert_eq!(Value::from("quux"), declared::get(test, "quux"));
    assert_eq!(Value::from("notfoo"), declared::get(test, "notfoo"));
    assert_eq!(Value::from("baz"), declared::get(test, "baz"));
}

#[test]
fn testDenormalizeWithNestedAttributesInConstructorAndDiscriminatorMap() {
    let normalizer = TestNormalizer::with_metadata();
    let abstract_class = local("AbstractNestedDummyWithConstructorAndDiscriminator");

    let mut data1 = nested_data();
    data1.insert("type", Value::from("first"));
    let test1 = normalizer
        .denormalize_with(data1, &abstract_class, Some("any"), &ctx())
        .unwrap();
    assert_instance_of(
        &local("FirstNestedDummyWithConstructorAndDiscriminator"),
        &test1,
    );
    let test1 = object(&test1);
    assert_eq!(Value::from("foo"), declared::get(test1, "foo"));
    assert_eq!(Value::from("notfoo"), declared::get(test1, "notfoo"));
    assert_eq!(Value::from("baz"), declared::get(test1, "baz"));

    let mut data2 = nested_data();
    data2.insert("type", Value::from("second"));
    let test2 = normalizer
        .denormalize_with(data2, &abstract_class, Some("any"), &ctx())
        .unwrap();
    assert_instance_of(
        &local("SecondNestedDummyWithConstructorAndDiscriminator"),
        &test2,
    );
    let test2 = object(&test2);
    assert_eq!(Value::from("quux"), declared::get(test2, "quux"));
    assert_eq!(Value::from("notfoo"), declared::get(test2, "notfoo"));
    assert_eq!(Value::from("baz"), declared::get(test2, "baz"));
}

fn foo_bar(class: &str) -> Value {
    let foobar = declared::new(&local(class), &[]);
    engine::write_property(&foobar, "foo", "foo".into()).unwrap();
    engine::write_property(&foobar, "bar", "bar".into()).unwrap();
    Value::Object(foobar)
}

#[test]
fn testNormalizeWithNestedAttributesMixingArrayTypes() {
    let normalizer = metadata_object_normalizer();
    expect_error(
        normalizer.normalize(&foo_bar("AlreadyPopulatedNestedDummy"), Some("any"), &ctx()),
        "LogicException",
        Some("The element you are trying to set is already populated: \"[one][two]\""),
    );
}

#[test]
fn testNormalizeWithNestedAttributesElementAlreadySet() {
    let normalizer = metadata_object_normalizer();
    expect_error(
        normalizer.normalize(&foo_bar("DuplicateValueNestedDummy"), Some("any"), &ctx()),
        "LogicException",
        Some("The element you are trying to set is already populated: \"[one][two][three]\""),
    );
}

fn nested_dummy() -> Value {
    let foobar = declared::new(&local("NestedDummy"), &[]);
    for (name, value) in [
        ("foo", "foo"),
        ("quux", "quux"),
        ("baz", "baz"),
        ("notfoo", "notfoo"),
    ] {
        engine::write_property(&foobar, name, value.into()).unwrap();
    }
    Value::Object(foobar)
}

#[test]
fn testNormalizeWithNestedAttributes() {
    let normalizer = metadata_object_normalizer();
    let test = normalizer
        .normalize(&nested_dummy(), Some("any"), &ctx())
        .unwrap();
    assert_eq!(Value::from(nested_data()), test);
}

#[test]
fn testNormalizeWithNestedAttributesWithoutMetadata() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap();
    let test = normalizer
        .normalize(&nested_dummy(), Some("any"), &ctx())
        .unwrap();
    assert_eq!(
        Value::from(php_array![
            "foo" => "foo",
            "quux" => "quux",
            "notfoo" => "notfoo",
            "baz" => "baz",
        ]),
        test
    );
}

#[test]
fn testNormalizeWithNestedAttributesInConstructor() {
    let normalizer = metadata_object_normalizer();
    let dummy = declared::value(
        &local("NestedDummyWithConstructor"),
        &["foo".into(), "quux".into(), "notfoo".into(), "baz".into()],
    );
    let test = normalizer.normalize(&dummy, Some("any"), &ctx()).unwrap();
    assert_eq!(Value::from(nested_data()), test);
}

#[test]
fn testNormalizeWithNestedAttributesInConstructorAndDiscriminatorMap() {
    let normalizer = metadata_object_normalizer();

    let first = declared::value(
        &local("FirstNestedDummyWithConstructorAndDiscriminator"),
        &["foo".into(), "notfoo".into(), "baz".into()],
    );
    let test1 = normalizer.normalize(&first, Some("any"), &ctx()).unwrap();
    assert_eq!(
        Value::from(php_array![
            "type" => "first",
            "one" => php_array!["two" => php_array!["three" => "foo"]],
            "foo" => "notfoo",
            "baz" => "baz",
        ]),
        test1
    );

    let second = declared::value(
        &local("SecondNestedDummyWithConstructorAndDiscriminator"),
        &["quux".into(), "notfoo".into(), "baz".into()],
    );
    let test2 = normalizer.normalize(&second, Some("any"), &ctx()).unwrap();
    assert_eq!(
        Value::from(php_array![
            "type" => "second",
            "one" => php_array!["four" => "quux"],
            "foo" => "notfoo",
            "baz" => "baz",
        ]),
        test2
    );
}

/// `getDenormalizerForDummyCollection()` and
/// `getDenormalizerForStringCollection()`: the collection normalizer with
/// a type extractor stub that gives `$ty` once.
fn collection_denormalizer(ty: Type) -> Arc<TestNormalizer> {
    let extractor = Arc::new(TypeStub(Mutex::new(VecDeque::from([Some(ty), None]))));
    let denormalizer = TestNormalizer::new(
        Kind::Collection,
        Args {
            property_type_extractor: Some(extractor),
            ..Args::default()
        },
    );
    let array_denormalizer = Arc::new(ArrayDenormalizerDummy::default());
    let serializer: Component = Arc::new(SerializerCollectionDummy {
        normalizers: vec![array_denormalizer.clone(), denormalizer.clone()],
    });
    array_denormalizer.set_serializer(Link::Strong(serializer.clone()));
    denormalizer.set_serializer(Link::Strong(serializer));
    denormalizer
}

fn dummy_collection_denormalizer() -> Arc<TestNormalizer> {
    collection_denormalizer(Type::list(Some(Type::object_of(&local("DummyChild")))).unwrap())
}

fn string_collection_denormalizer() -> Arc<TestNormalizer> {
    collection_denormalizer(Type::list(Some(Type::string())).unwrap())
}

#[test]
fn testDenormalizeCollectionDecodedFromXmlWithOneChild() {
    let denormalizer = dummy_collection_denormalizer();
    let class = local("DummyCollection");
    let collection = denormalizer
        .denormalize_with(
            php_array!["children" => php_array!["bar" => "first"]],
            &class,
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_instance_of(&class, &collection);
    let Value::Array(children) = declared::get(object(&collection), "children") else {
        panic!("children is not an array");
    };
    assert_eq!(1, children.len());
    assert_instance_of(&local("DummyChild"), children.get(&Key::Int(0)).unwrap());
}

#[test]
fn testDenormalizeCollectionDecodedFromXmlWithTwoChildren() {
    let denormalizer = dummy_collection_denormalizer();
    let class = local("DummyCollection");
    let collection = denormalizer
        .denormalize_with(
            php_array!["children" => php_array![
                php_array!["bar" => "first"],
                php_array!["bar" => "second"],
            ]],
            &class,
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_instance_of(&class, &collection);
    let Value::Array(children) = declared::get(object(&collection), "children") else {
        panic!("children is not an array");
    };
    assert_eq!(2, children.len());
    assert_instance_of(&local("DummyChild"), children.get(&Key::Int(0)).unwrap());
    assert_instance_of(&local("DummyChild"), children.get(&Key::Int(1)).unwrap());
}

#[test]
fn testDenormalizeStringCollectionDecodedFromXmlWithOneChild() {
    let denormalizer = string_collection_denormalizer();
    let class = local("StringCollection");
    // if an xml-node can have children which should be deserialized as string[]
    // and only one child exists
    let collection = denormalizer
        .denormalize_with(php_array!["children" => "foo"], &class, Some("xml"), &ctx())
        .unwrap();
    assert_instance_of(&class, &collection);
    let Value::Array(children) = declared::get(object(&collection), "children") else {
        panic!("children is not an array");
    };
    assert_eq!(1, children.len());
    assert_equals("foo", children.get(&Key::Int(0)).unwrap());
}

#[test]
fn testDenormalizeStringCollectionDecodedFromXmlWithTwoChildren() {
    let denormalizer = string_collection_denormalizer();
    let class = local("StringCollection");
    let collection = denormalizer
        .denormalize_with(
            php_array!["children" => php_array!["foo", "bar"]],
            &class,
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_instance_of(&class, &collection);
    let Value::Array(children) = declared::get(object(&collection), "children") else {
        panic!("children is not an array");
    };
    assert_eq!(2, children.len());
    assert_equals("foo", children.get(&Key::Int(0)).unwrap());
    assert_equals("bar", children.get(&Key::Int(1)).unwrap());
}

fn deep_populate_context(object: &Object) -> Context {
    php_array![
        OBJECT_TO_POPULATE => Value::Object(object.clone()),
        DEEP_OBJECT_TO_POPULATE => true,
    ]
}

#[test]
fn testDenormalizeDeepObjectToPopulateWithoutPropertyTypeExtractorPassesTheCurrentValue() {
    let normalizer = TestNormalizer::new(Kind::Recording, Args::default());
    let object = declared::new(&local("Dummy"), &[]);
    let inner = StdClass::object(PhpArray::new());
    engine::write_property(&object, "foo", inner.clone()).unwrap();

    normalizer
        .denormalize_with(
            php_array!["foo" => php_array!["bar" => "baz"]],
            &local("Dummy"),
            None,
            &deep_populate_context(&object),
        )
        .unwrap();

    let recorded = normalizer.state("objectsToPopulate");
    let recorded = recorded.as_array().unwrap().get_str("foo").unwrap();
    assert!(
        Object::ptr_eq(self::object(&inner), self::object(recorded)),
        "not the same object"
    );
}

#[test]
fn testDenormalizeDeepObjectToPopulateWithPropertyTypeExtractorSkipsTheCurrentValueOfUntypedAttributes()
 {
    let normalizer = TestNormalizer::new(
        Kind::Recording,
        Args {
            property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
            ..Args::default()
        },
    );
    let object = declared::new(&local("Dummy"), &[]);
    engine::write_property(&object, "foo", StdClass::object(PhpArray::new())).unwrap();

    normalizer
        .denormalize_with(
            php_array!["foo" => php_array!["bar" => "baz"]],
            &local("Dummy"),
            None,
            &deep_populate_context(&object),
        )
        .unwrap();

    let recorded = normalizer.state("objectsToPopulate");
    assert_eq!(
        Some(&Value::Null),
        recorded.as_array().unwrap().get_str("foo")
    );
}

#[test]
fn testDenormalizeNotSerializableObjectToPopulate() {
    let normalizer = dummy();
    let context = php_array![OBJECT_TO_POPULATE => declared::value(&local("NotSerializable"), &[])];
    let data = normalizer
        .denormalize_with(php_array!["foo" => "foo"], &local("Dummy"), None, &context)
        .unwrap();
    assert_eq!(Value::from("foo"), declared::get(object(&data), "foo"));
}

// --- Discriminator maps ---

/// The `ClassMetadataFactoryInterface` mock that maps `AbstractDummy`
/// (`first`, `second`, and the default type).
struct LoaderMock {
    default_type: Option<&'static str>,
}

impl ClassMetadataFactoryInterface for LoaderMock {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        let abstract_dummy = fixture("Attributes\\AbstractDummy");
        if let ClassOrObject::Class(class) = value
            && class == abstract_dummy
        {
            return Ok(Arc::new(ClassMetadata::new(
                &abstract_dummy,
                Some(ClassDiscriminatorMapping::new(
                    "type",
                    vec![
                        (
                            "first".to_owned(),
                            fixture("Attributes\\AbstractDummyFirstChild"),
                        ),
                        (
                            "second".to_owned(),
                            fixture("Attributes\\AbstractDummySecondChild"),
                        ),
                    ],
                    self.default_type.map(str::to_owned),
                )),
            )));
        }
        if self.default_type.is_some() {
            return Err(Error::invalid_argument(format!(
                "\"{}\" is not handled.",
                value.class()
            )));
        }
        Err(Error::invalid_argument(""))
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        matches!(value, ClassOrObject::Class(class) if class == fixture("Attributes\\AbstractDummy"))
    }
}

/// `new AbstractObjectNormalizerDummy($factory, null, $extractor,
/// $discriminatorResolver)` with the loader mock behind the resolver and
/// `new Serializer([$normalizer])`.
fn discriminator_dummy(
    extractor: Arc<dyn PropertyTypeExtractor>,
    default_type: Option<&'static str>,
) -> Arc<TestNormalizer> {
    let resolver = Arc::new(ClassDiscriminatorFromClassMetadata::new(Arc::new(
        LoaderMock { default_type },
    )));
    let normalizer = TestNormalizer::new(
        Kind::Dummy,
        Args {
            class_metadata_factory: Some(attribute_factory()),
            property_type_extractor: Some(extractor),
            class_discriminator_resolver: Some(resolver),
            ..Args::default()
        },
    );
    serializer(vec![normalizer.clone()]);
    normalizer
}

/// `new class { public function __toString() { return 'first'; } }`.
fn to_string_object() -> Value {
    let name = declared::anonymous(FILE, 631);
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let info = ClassInfo::new(&name).method(declared::signature(&name, "__toString()"));
        declared::define(
            info,
            &[("__toString", |_, _| Ok(Value::from("first")))],
            ClassAttributes::default(),
        );
    }
    declared::value(&name, &[])
}

const FILE: &str =
    "/work/upstream/symfony/serializer/Tests/Normalizer/AbstractObjectNormalizerTest.php";

#[rstest]
#[case::array(|| Value::Array(PhpArray::new()), true)]
#[case::std_class(|| StdClass::object(PhpArray::new()), true)]
#[case::int(|| Value::Int(123), true)]
#[case::false_(|| Value::Bool(false), true)]
#[case::string(|| Value::from("first"), false)]
#[case::to_string(to_string_object, false)]
fn testDenormalizeWithDiscriminatorMapHandlesInvalidTypeValue(
    #[case] type_value: fn() -> Value,
    #[case] should_fail: bool,
) {
    let normalizer = discriminator_dummy(Arc::new(ReflectionExtractor::default()), None);
    let result = normalizer.denormalize(
        php_array![
            "foo" => "foo",
            "baz" => "baz",
            "quux" => php_array!["value" => "quux"],
            "type" => type_value(),
        ],
        &fixture("Attributes\\AbstractDummy"),
    );
    if should_fail {
        expect_error(
            result,
            "NotNormalizableValueException",
            Some(
                "The type property \"type\" for the abstract object \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes\\AbstractDummy\" must be a string or a stringable object.",
            ),
        );
        return;
    }
    let data = result.unwrap();
    assert_instance_of(
        &fixture("DummyFirstChildQuux"),
        &declared::get(object(&data), "quux"),
    );
}

#[test]
fn testDenormalizeWithDiscriminatorMapUsesCorrectClassname() {
    let normalizer = discriminator_dummy(Arc::new(PhpDocExtractor::default()), None);
    let data = normalizer
        .denormalize(
            php_array![
                "foo" => "foo",
                "baz" => "baz",
                "quux" => php_array!["value" => "quux"],
                "type" => "second",
            ],
            &fixture("Attributes\\AbstractDummy"),
        )
        .unwrap();
    assert_instance_of(
        &fixture("DummySecondChildQuux"),
        &declared::get(object(&data), "quux"),
    );
}

#[test]
fn testDenormalizeWithDiscriminatorMapUsesCorrectClassnameWithDefaultType() {
    let normalizer = discriminator_dummy(Arc::new(PhpDocExtractor::default()), Some("second"));
    let data = normalizer
        .denormalize(
            php_array![
                "foo" => "foo",
                "baz" => "baz",
                "quux" => php_array!["value" => "quux"],
            ],
            &fixture("Attributes\\AbstractDummy"),
        )
        .unwrap();
    assert_instance_of(
        &fixture("DummySecondChildQuux"),
        &declared::get(object(&data), "quux"),
    );
}

#[test]
fn testDenormalizeWithDiscriminatorMapAndObjectToPopulateUsesCorrectClassname() {
    let normalizer = discriminator_dummy(Arc::new(PhpDocExtractor::default()), None);
    let abstract_dummy = fixture("Attributes\\AbstractDummy");

    let mut data1 = php_array!["foo" => "foo", "quux" => php_array!["value" => "quux"]];
    data1.insert("bar", Value::from("bar"));
    let first = fixture("Attributes\\AbstractDummyFirstChild");
    let data1 = normalizer
        .denormalize_with(
            data1,
            &abstract_dummy,
            Some("any"),
            &php_array![
                OBJECT_TO_POPULATE => declared::value(&first, &["notfoo".into(), "notbar".into()]),
            ],
        )
        .unwrap();
    assert_instance_of(&first, &data1);
    let data1 = object(&data1);
    assert_eq!(Value::from("foo"), declared::get(data1, "foo"));
    assert_eq!(Value::from("notbar"), declared::get(data1, "bar"));
    let quux = declared::get(data1, "quux");
    assert_instance_of(&fixture("DummyFirstChildQuux"), &quux);
    assert_eq!(
        Value::from("quux"),
        declared::call(object(&quux), "getValue", &[])
    );

    let mut data2 = php_array!["foo" => "foo", "quux" => php_array!["value" => "quux"]];
    data2.insert("baz", Value::from("baz"));
    let second = fixture("Attributes\\AbstractDummySecondChild");
    let data2 = normalizer
        .denormalize_with(
            data2,
            &abstract_dummy,
            Some("any"),
            &php_array![
                OBJECT_TO_POPULATE => declared::value(&second, &["notfoo".into(), "notbaz".into()]),
            ],
        )
        .unwrap();
    assert_instance_of(&second, &data2);
    let data2 = object(&data2);
    assert_eq!(Value::from("foo"), declared::get(data2, "foo"));
    assert_eq!(Value::from("baz"), declared::get(data2, "baz"));
    let quux = declared::get(data2, "quux");
    assert_instance_of(&fixture("DummySecondChildQuux"), &quux);
    assert_eq!(
        Value::from("quux"),
        declared::call(object(&quux), "getValue", &[])
    );
}

/// The `ClassDiscriminatorResolverInterface` of
/// `testDenormalizeWithNestedDiscriminatorMap()`.
struct NestedResolver;

impl ClassDiscriminatorResolverInterface for NestedResolver {
    fn get_mapping_for_class(&self, class: &str) -> Result<Option<ClassDiscriminatorMapping>> {
        let first = fixture("Attributes\\AbstractDummyFirstChild");
        Ok(if class == fixture("Attributes\\AbstractDummy") {
            Some(ClassDiscriminatorMapping::new(
                "type",
                vec![("foo".to_owned(), first)],
                None,
            ))
        } else if class == first {
            Some(ClassDiscriminatorMapping::new(
                "nested_type",
                vec![(
                    "bar".to_owned(),
                    fixture("Attributes\\AbstractDummySecondChild"),
                )],
                None,
            ))
        } else {
            None
        })
    }

    fn get_mapping_for_mapped_object(
        &self,
        _: ClassOrObject<'_>,
    ) -> Result<Option<ClassDiscriminatorMapping>> {
        Ok(None)
    }

    fn get_type_for_mapped_object(&self, _: ClassOrObject<'_>) -> Result<Option<String>> {
        Ok(None)
    }
}

#[test]
fn testDenormalizeWithNestedDiscriminatorMap() {
    let normalizer = TestNormalizer::new(
        Kind::Dummy,
        Args {
            class_discriminator_resolver: Some(Arc::new(NestedResolver)),
            ..Args::default()
        },
    );
    let data = normalizer
        .denormalize(
            php_array!["type" => "foo", "nested_type" => "bar"],
            &fixture("Attributes\\AbstractDummy"),
        )
        .unwrap();
    assert_instance_of(&fixture("Attributes\\AbstractDummySecondChild"), &data);
}

// --- Type conversion ---

fn basic_properties_denormalizer() -> Arc<TestNormalizer> {
    let mut types: VecDeque<Option<Type>> = VecDeque::new();
    for _ in 0..4 {
        types.push_back(Some(Type::bool()));
    }
    for _ in 0..2 {
        types.push_back(Some(Type::int()));
    }
    for _ in 0..6 {
        types.push_back(Some(Type::float()));
    }
    let denormalizer = TestNormalizer::new(
        Kind::Collection,
        Args {
            property_type_extractor: Some(Arc::new(TypeStub(Mutex::new(types)))),
            ..Args::default()
        },
    );
    let array_denormalizer = Arc::new(ArrayDenormalizerDummy::default());
    let serializer: Component = Arc::new(SerializerCollectionDummy {
        normalizers: vec![array_denormalizer.clone(), denormalizer.clone()],
    });
    array_denormalizer.set_serializer(Link::Strong(serializer.clone()));
    denormalizer.set_serializer(Link::Strong(serializer));
    denormalizer
}

fn float_of(object: &Object, name: &str) -> f64 {
    match declared::get(object, name) {
        Value::Float(value) => value,
        other => panic!("{name} is not a float: {other:?}"),
    }
}

#[rstest]
#[case::xml("xml", PhpArray::new())]
#[case::csv("csv", PhpArray::new())]
#[case::other("other", php_array![ENABLE_TYPE_CONVERSION => true])]
fn testDenormalizeBasicTypePropertiesConversion(#[case] format: &str, #[case] context: PhpArray) {
    let denormalizer = basic_properties_denormalizer();
    let class = local("ObjectWithBasicProperties");
    let result = denormalizer
        .denormalize_with(
            php_array![
                "boolTrue1" => "true",
                "boolFalse1" => "false",
                "boolTrue2" => "1",
                "boolFalse2" => "0",
                "int1" => "4711",
                "int2" => "-4711",
                "float1" => "123.456",
                "float2" => "-1.2344e56",
                "float3" => "45E-6",
                "floatNaN" => "NaN",
                "floatInf" => "INF",
                "floatNegInf" => "-INF",
            ],
            &class,
            Some(format),
            &context,
        )
        .unwrap();
    assert_instance_of(&class, &result);
    let result = object(&result);

    // Bool Properties
    assert_eq!(Value::Bool(true), declared::get(result, "boolTrue1"));
    assert_eq!(Value::Bool(false), declared::get(result, "boolFalse1"));
    assert_eq!(Value::Bool(true), declared::get(result, "boolTrue2"));
    assert_eq!(Value::Bool(false), declared::get(result, "boolFalse2"));

    // Integer Properties
    assert_equals(4711, &declared::get(result, "int1"));
    assert_equals(-4711, &declared::get(result, "int2"));

    // Float Properties
    assert!((float_of(result, "float1") - 123.456).abs() <= 0.01);
    assert!((float_of(result, "float2") - -1.2344e56).abs() <= 1.0);
    assert!((float_of(result, "float3") - 45E-6).abs() <= 1.0);
    assert!(float_of(result, "floatNaN").is_nan());
    assert!(float_of(result, "floatInf").is_infinite());
    assert_equals(f64::NEG_INFINITY, &declared::get(result, "floatNegInf"));
}

#[test]
fn testDenormalizeBasicTypePropertiesThrowsWithoutTypeConversion() {
    let denormalizer = basic_properties_denormalizer();
    let error = expect_error(
        denormalizer.denormalize_with(
            php_array!["boolTrue1" => "true"],
            &local("ObjectWithBasicProperties"),
            Some("other"),
            &php_array![ENABLE_TYPE_CONVERSION => false],
        ),
        "NotNormalizableValueException",
        None,
    );
    assert!(
        error
            .get_message()
            .contains("must be one of \"bool\" (\"string\" given)"),
        "{}",
        error.get_message()
    );
}

/// Additional attributes throw an exception if no metadata factory is
/// specified.
#[test]
fn testExtraAttributesException() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap();
    expect_error(
        normalizer.denormalize(
            Value::Array(PhpArray::new()),
            "stdClass",
            Some("xml"),
            &extra_false(),
        ),
        "LogicException",
        Some(
            "A class metadata factory must be provided in the constructor when setting \"allow_extra_attributes\" to false.",
        ),
    );
}

#[test]
fn testNormalizeEmptyObject() {
    let normalizer = dummy();

    // This results in objects turning into arrays in some encoders
    let data = normalizer
        .normalize(&declared::value(&local("EmptyDummy"), &[]), None, &ctx())
        .unwrap();
    assert_equals(PhpArray::new(), &data);

    let data = normalizer
        .normalize(
            &declared::value(&local("EmptyDummy"), &[]),
            Some("any"),
            &php_array!["preserve_empty_objects" => true],
        )
        .unwrap();
    assert_equals(Value::new_object(ArrayObject::new(PhpArray::new())), &data);
}

#[test]
fn testDenormalizeRecursiveWithObjectAttributeWithStringValue() {
    declared::declare();
    let normalizer: Component = Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    );
    let serializer = serializer(vec![normalizer]);
    let obj = serializer
        .denormalize(
            php_array!["inner" => "foo"].into(),
            &features("ObjectOuter"),
            None,
            &ctx(),
        )
        .unwrap();
    assert_instance_of(
        &features("ObjectInner"),
        &declared::call(object(&obj), "getInner", &[]),
    );
}

/// `new PropertyInfoExtractor([], [new PhpDocExtractor(), new
/// ReflectionExtractor()])`.
fn phpdoc_reflection_extractor() -> Arc<PropertyInfoExtractor> {
    Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    ))
}

/// `new PropertyInfoExtractor([], [new ReflectionExtractor()])`.
fn reflection_info_extractor() -> Arc<PropertyInfoExtractor> {
    Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![Arc::new(ReflectionExtractor::default())],
        vec![],
        vec![],
        vec![],
    ))
}

fn context_object_normalizer() -> Component {
    declared::declare();
    let factory = attribute_factory();
    Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            class_metadata_factory: Some(factory.clone()),
            name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
            property_type_extractor: Some(phpdoc_reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    )
}

#[test]
fn testDenormalizeUsesContextAttributeForPropertiesInConstructorWithSeralizedName() {
    let normalizer = context_object_normalizer();
    let serializer = serializer(vec![
        Arc::new(DateTimeNormalizer::new(
            &php_array![DATETIME_FORMAT => "d-m-Y"],
        )),
        normalizer,
    ]);
    let obj = serializer
        .denormalize(
            php_array![
                "property_with_serialized_name" => "01-02-2022",
                "propertyWithoutSerializedName" => "01-02-2022",
            ]
            .into(),
            &features("ObjectDummyWithContextAttribute"),
            None,
            &ctx(),
        )
        .unwrap();
    let obj = object(&obj);
    let format = |name: &str| {
        declared::call(
            object(&declared::get(obj, name)),
            "format",
            &["Y-m-d".into()],
        )
    };
    assert_eq!(
        format("propertyWithSerializedName"),
        format("propertyWithoutSerializedName")
    );
}

#[test]
fn testNormalizeUsesContextAttributeForPropertiesInConstructorWithSerializedPath() {
    let normalizer = context_object_normalizer();
    let serializer = serializer(vec![Arc::new(DateTimeNormalizer::default()), normalizer]);
    // `new \DateTimeImmutable('22-02-2023')`: php-date does not parse the
    // dd-mm-yyyy text form, so the same midnight comes from its format.
    let date = Value::new_object(
        DateTimeImmutable::create_from_format("!d-m-Y", "22-02-2023", None).unwrap(),
    );
    let obj = declared::value(
        &local("ObjectDummyWithContextAttributeAndSerializedPath"),
        &[date],
    );
    let result = serializer.normalize(&obj, None, &ctx()).unwrap();
    assert_eq!(
        Value::from(php_array!["property" => php_array!["with_path" => "02-22-2023"]]),
        result
    );
}

#[test]
fn testNormalizeUsesContextAttributeForProperties() {
    let serializer = serializer(vec![context_object_normalizer()]);
    let obj = declared::value(&local("ObjectDummyWithContextAttributeSkipNullValues"), &[]);
    let data = serializer.normalize(&obj, None, &ctx()).unwrap();
    assert_eq!(
        Value::from(php_array!["propertyWithoutNullSkipNullValues" => "foo"]),
        data
    );
}

#[test]
fn testDefaultExcludeFromCacheKey() {
    let object = declared::new(&local("DummyChild"), &[]);
    engine::write_property(&object, "bar", "not called".into()).unwrap();

    let normalizer = TestNormalizer::with_hooks(
        Kind::Dummy,
        Args {
            default_context: php_array![EXCLUDE_FROM_CACHE_KEY => php_array!["foo"]],
            ..Args::default()
        },
        Hooks {
            class: Some(declared::anonymous(FILE, 1238)),
            supports_normalization: Some(Box::new(|this, data, _, _| {
                let excluded = this
                    .inner
                    .base
                    .default_context
                    .get_str(EXCLUDE_FROM_CACHE_KEY)
                    .cloned()
                    .unwrap_or(Value::Null);
                assert!(
                    php2rs_rustfony_serializer::php::in_array("foo", &excluded),
                    "{excluded:?}"
                );
                engine::write_property(self::object(data), "bar", "called".into()).unwrap();
                Ok(true)
            })),
            ..Hooks::default()
        },
    );

    let serializer = serializer(vec![normalizer]);
    serializer
        .normalize(&Value::Object(object.clone()), None, &ctx())
        .unwrap();

    assert_eq!(Value::from("called"), declared::get(&object, "bar"));
}

/// `EnumX::$case`.
fn enum_case(class: &str, case: &str) -> Value {
    declared::declare();
    let cases = php2rs_rustfony_serializer::php::enum_cases(&local(class)).expect("an enum");
    let case = cases
        .into_iter()
        .find(|c| engine::read_property(c, "name").ok() == Some(Value::from(case)))
        .expect("the case");
    Value::Object(case)
}

#[test]
fn testDenormalizeUnionOfEnums() {
    declared::declare();
    let serializer = serializer(vec![
        Arc::new(BackedEnumNormalizer),
        Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                class_metadata_factory: Some(attribute_factory()),
                property_type_extractor: Some(reflection_info_extractor()),
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
    ]);
    let class = local("DummyWithEnumUnion");

    for (enum_class, case) in [("EnumA", "A"), ("EnumB", "B")] {
        let dummy = declared::value(&class, &[enum_case(enum_class, case)]);
        let normalized = serializer.normalize(&dummy, None, &ctx()).unwrap();
        assert_equals(
            dummy,
            &serializer
                .denormalize(normalized, &class, None, &ctx())
                .unwrap(),
        );
    }
}

#[test]
fn testDenormalizeSelfConstructorPromotedParameter() {
    declared::declare();
    let serializer = serializer(vec![Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_type_extractor: Some(reflection_info_extractor()),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    )]);
    let class = local("DummyWithSelfConstructorPromotedParameter");
    let dummy = || {
        declared::value(
            &class,
            &["A".into(), declared::value(&class, &["B".into()])],
        )
    };
    let normalized = serializer.normalize(&dummy(), None, &ctx()).unwrap();
    assert_equals(
        dummy(),
        &serializer
            .denormalize(normalized, &class, None, &ctx())
            .unwrap(),
    );
}

fn denormalize_by_reflection(data: PhpArray, class: &str) -> Value {
    declared::declare();
    let serializer = serializer(vec![Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_type_extractor: Some(reflection_info_extractor()),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    )]);
    serializer
        .denormalize(data.into(), class, None, &ctx())
        .unwrap()
}

#[test]
fn testDenormalizeSelfConstructorPromotedParameterDeclaredByParentClass() {
    let class = local("DummyWithSelfConstructorPromotedParameterChild");
    let partner = declared::value(
        &local("DummyWithSelfConstructorPromotedParameter"),
        &["B".into()],
    );
    assert_equals(
        declared::value(&class, &["A".into(), partner]),
        &denormalize_by_reflection(
            php_array!["name" => "A", "partner" => php_array!["name" => "B"]],
            &class,
        ),
    );
}

#[test]
fn testDenormalizeParentConstructorParameterDeclaredByParentClass() {
    let class = local("DummyWithParentConstructorParameterChild");
    let origin = declared::value(
        &local("DummyWithSelfConstructorPromotedParameter"),
        &["B".into()],
    );
    assert_equals(
        declared::value(&class, &["A".into(), origin]),
        &denormalize_by_reflection(
            php_array!["name" => "A", "origin" => php_array!["name" => "B"]],
            &class,
        ),
    );
}

#[test]
fn testDenormalizeParametersWithTheSameNameOfDifferentConstructors() {
    declared::declare();
    let normalizer = TestNormalizer::with_hooks(
        Kind::Dummy,
        Args {
            property_type_extractor: Some(reflection_info_extractor()),
            ..Args::default()
        },
        Hooks {
            class: Some(declared::anonymous(FILE, 1443)),
            supported_type: Some(local("DummyWithNamedConstructors")),
            get_constructor: Some(Box::new(|context, class| {
                match context
                    .get_str("named_constructor")
                    .and_then(Value::as_string)
                {
                    Some(name) => class.get_method(&name.to_string_lossy()).cloned(),
                    None => class.constructor().cloned(),
                }
            })),
            ..Hooks::default()
        },
    );
    let serializer = serializer(vec![
        normalizer,
        Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()),
    ]);
    let class = local("DummyWithNamedConstructors");

    let result = serializer
        .denormalize(
            php_array!["value" => php_array!["bar" => "foo"]].into(),
            &class,
            None,
            &ctx(),
        )
        .unwrap();
    assert_equals(
        declared::value(&local("DummyChildWithConstructor"), &["foo".into()]),
        &declared::get(object(&result), "value"),
    );

    let result = serializer
        .denormalize(
            php_array!["value" => php_array!["value" => "foo"]].into(),
            &class,
            None,
            &php_array!["named_constructor" => "fromItem"],
        )
        .unwrap();
    assert_instance_of(
        &local("DummyDtoItem"),
        &declared::get(object(&result), "value"),
    );
}

/// The `PropertyTypeExtractorInterface` that answers `string` for every
/// property.
struct StringTypeExtractor;

impl PropertyTypeExtractor for StringTypeExtractor {
    fn get_type(
        &self,
        _: &str,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> std::result::Result<Option<Type>, symfony_type_info::Exception> {
        Ok(Some(Type::string()))
    }
}

#[test]
fn testDenormalizeUsesConstructorUnionTypeWhenExtractorIsLessPrecise() {
    declared::declare();
    let serializer = serializer(vec![Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_type_extractor: Some(Arc::new(StringTypeExtractor)),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    )]);
    let class = local("DummyWithIntOrString");
    assert_equals(
        declared::value(&class, &[Value::Int(1)]),
        &serializer
            .denormalize(php_array!["value" => 1].into(), &class, None, &ctx())
            .unwrap(),
    );
}

/// The entity denormalizer of
/// `testDenormalizeMixedConstructorParameterUsesExtractorType()`.
#[derive(Debug)]
struct EntityDenormalizer;

impl SupportedTypesInterface for EntityDenormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![(local("DummyEntity"), Some(true))]
    }
}

impl DenormalizerInterface for EntityDenormalizer {
    fn denormalize(&self, data: Value, _: &str, _: Option<&str>, _: &Context) -> Result<Value> {
        Ok(declared::value(
            &local("DummyEntity"),
            &[Value::Int(php2rs_compatibility_tools::value::ops::to_int(
                &data,
            ))],
        ))
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(local("DummyEntity") == ty)
    }
}

impl SerializerComponent for EntityDenormalizer {
    fn debug_type(&self) -> String {
        declared::anonymous(FILE, 1306)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

#[test]
fn testDenormalizeMixedConstructorParameterUsesExtractorType() {
    declared::declare();
    let serializer = serializer(vec![
        Arc::new(EntityDenormalizer),
        Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                property_type_extractor: Some(reflection_info_extractor()),
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
    ]);
    let class = local("DummyWithMixedConstructorParamAndEntityGetter");
    let result = serializer
        .denormalize(php_array!["entity" => 42].into(), &class, None, &ctx())
        .unwrap();
    assert_instance_of(&class, &result);
    let entity = declared::call(object(&result), "getEntity", &[]);
    assert_instance_of(&local("DummyEntity"), &entity);
    assert_eq!(Value::Int(42), declared::get(object(&entity), "id"));
}

/// `new ObjectNormalizer(null, null, null, new PropertyInfoExtractor([],
/// [new PhpDocExtractor(), new ReflectionExtractor()]))`.
fn info_object_normalizer() -> Component {
    declared::declare();
    Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_type_extractor: Some(phpdoc_reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    )
}

/// `array_map(static fn (DummyDtoItem $i) => $i->value,
/// iterator_to_array($items))`, each item checked to be a `DummyDtoItem`.
fn dto_values(items: &Value) -> Vec<Value> {
    php2rs_rustfony_serializer::php::iterate(items)
        .unwrap()
        .iter()
        .map(|(_, item)| {
            assert_instance_of(&local("DummyDtoItem"), item);
            declared::get(object(item), "value")
        })
        .collect()
}

fn denormalize_dto_items(class: &str) {
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        info_object_normalizer(),
    ]);
    let class = local(class);
    let result = serializer
        .denormalize(
            php_array!["items" => php_array![
                php_array!["value" => "foo"],
                php_array!["value" => "bar"],
            ]]
            .into(),
            &class,
            None,
            &ctx(),
        )
        .unwrap();
    assert_instance_of(&class, &result);
    assert_eq!(
        vec![Value::from("foo"), Value::from("bar")],
        dto_values(&declared::get(object(&result), "items"))
    );
}

#[test]
fn testDenormalizeIterableConstructorParameterDenormalizesItems() {
    denormalize_dto_items("DummyWithIterableOfDtos");
}

#[test]
fn testDenormalizeArrayObjectConstructorParameterDenormalizesItems() {
    denormalize_dto_items("DummyWithArrayObjectOfDtos");
}

/// `new Serializer([...$before, new ArrayDenormalizer(), new
/// ObjectNormalizer(null, null, null, new PropertyInfoExtractor([], [new
/// PhpDocExtractor(), new ReflectionExtractor()]))])`.
fn info_serializer(mut before: Vec<Component>) -> Arc<php2rs_rustfony_serializer::Serializer> {
    before.push(Arc::new(ArrayDenormalizer::default()));
    before.push(info_object_normalizer());
    serializer(before)
}

/// `['items' => [['value' => 'foo'], ['value' => 'bar']]]`.
fn dto_items() -> Value {
    php_array!["items" => php_array![
        php_array!["value" => "foo"],
        php_array!["value" => "bar"],
    ]]
    .into()
}

fn foo_and_bar() -> Vec<Value> {
    vec![Value::from("foo"), Value::from("bar")]
}

/// The `$items` of `$class` denormalized from [`dto_items`].
fn dto_items_of(serializer: &php2rs_rustfony_serializer::Serializer, class: &str) -> Value {
    let class = local(class);
    let result = serializer
        .denormalize(dto_items(), &class, None, &ctx())
        .unwrap();
    assert_instance_of(&class, &result);
    declared::get(object(&result), "items")
}

/// `DummyCollectionDenormalizer`.
#[derive(Debug, Default)]
struct DummyCollectionDenormalizer {
    denormalizer: LinkSlot,
}

impl SupportedTypesInterface for DummyCollectionDenormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![(local("DummyDtoCollectionInterface"), Some(true))]
    }
}

impl DenormalizerInterface for DummyCollectionDenormalizer {
    fn denormalize(
        &self,
        data: Value,
        _: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let value_type = match context.get_str("value_type") {
            Some(Value::Object(object)) => object
                .downcast_ref::<symfony_property_info::TypeValue>()
                .map(|ty| ty.0.clone()),
            _ => None,
        };
        let mut element = value_type.as_ref();
        while let Some(wrapped) = element.and_then(Type::get_wrapped_type) {
            element = Some(wrapped);
        }
        let element_class = element.and_then(Type::get_class_name);

        let mut collection = PhpArray::new();
        for (key, value) in data.as_array().expect("an array").iter() {
            let value = match element_class {
                Some(class) => {
                    let denormalizer = self.denormalizer.get().expect("a denormalizer");
                    denormalizer
                        .as_denormalizer()
                        .expect("a denormalizer")
                        .denormalize(value.clone(), class, format, context)?
                }
                None => value.clone(),
            };
            collection.insert(key.clone(), value);
        }
        Ok(declared::value(
            &local("DummyDtoCollection"),
            &[Value::Array(collection)],
        ))
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(php2rs_rustfony_serializer::php::is_a(
            ty,
            &local("DummyDtoCollectionInterface"),
        ))
    }
}

impl DenormalizerAwareInterface for DummyCollectionDenormalizer {
    fn set_denormalizer(&self, denormalizer: Link) {
        self.denormalizer.set(denormalizer);
    }
}

impl SerializerComponent for DummyCollectionDenormalizer {
    fn debug_type(&self) -> String {
        local("DummyCollectionDenormalizer")
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        Some(self)
    }
}

fn delegating_serializer() -> Arc<php2rs_rustfony_serializer::Serializer> {
    declared::declare();
    info_serializer(vec![Arc::new(DummyCollectionDenormalizer::default())])
}

#[test]
fn testDenormalizeCollectionOfObjectsIntoTheDeclaredCollectionClass() {
    let items = dto_items_of(&info_serializer(vec![]), "DummyWithDummyCollectionOfDtos");
    assert_instance_of(&local("DummyDtoCollection"), &items);
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionOfObjectsIntoAnInterfaceThroughADenormalizer() {
    let items = dto_items_of(
        &delegating_serializer(),
        "DummyWithDummyCollectionInterfaceOfDtos",
    );
    assert_instance_of(&local("DummyDtoCollection"), &items);
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionOfObjectsLeavesTheArrayToAnArrayConstructorParameter() {
    let items = dto_items_of(
        &info_serializer(vec![]),
        "DummyWithDummyCollectionOfDtosAndArrayConstructor",
    );
    assert_instance_of(&local("DummyDtoCollection"), &items);
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionUnionLeavesTheArrayToAnArrayConstructorParameter() {
    let items = dto_items_of(
        &info_serializer(vec![]),
        "DummyWithDummyCollectionUnionOfDtosAndArrayConstructor",
    );
    assert!(items.as_array().is_some());
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionUnionLeavesTheArrayToAnArrayProperty() {
    let items = dto_items_of(
        &info_serializer(vec![]),
        "DummyWithDummyCollectionUnionOfDtosAndArrayProperty",
    );
    assert!(items.as_array().is_some());
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionOfObjectsLeavesTheArrayToANullableArrayConstructorParameter() {
    let class = "DummyWithNullableDummyCollectionOfDtosAndNullableArrayConstructor";
    let serializer = info_serializer(vec![]);
    let items = dto_items_of(&serializer, class);
    assert_instance_of(&local("DummyDtoCollection"), &items);
    assert_eq!(foo_and_bar(), dto_values(&items));

    let result = serializer
        .denormalize(
            php_array!["items" => Value::Null].into(),
            &local(class),
            None,
            &ctx(),
        )
        .unwrap();
    assert_eq!(Value::Null, declared::get(object(&result), "items"));
}

#[test]
fn testDenormalizeCollectionClassWithObjectKeysIntoAnIterableProperty() {
    let result = info_serializer(vec![])
        .denormalize(
            php_array!["items" => php_array!["foo" => "bar"]].into(),
            &local("DummyWithIterableOfObjectKeyedCollection"),
            None,
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array!["foo" => "bar"]),
        declared::get(object(&result), "items")
    );
}

#[test]
fn testDenormalizeCollectionOfObjectsLeavesTheArrayToAnArraySetter() {
    let items = dto_items_of(
        &info_serializer(vec![]),
        "DummyWithDummyCollectionOfDtosAndArraySetter",
    );
    assert_instance_of(&local("DummyDtoCollection"), &items);
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionOfObjectsLeavesTheArrayToAnArraySetterOfGetSetMethodNormalizer() {
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        Arc::new(
            GetSetMethodNormalizer::new(GetSetMethodNormalizerArgs {
                property_type_extractor: Some(phpdoc_reflection_extractor()),
                ..GetSetMethodNormalizerArgs::default()
            })
            .unwrap(),
        ),
        info_object_normalizer(),
    ]);
    let items = dto_items_of(&serializer, "DummyWithDummyCollectionOfDtosAndArraySetter");
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionOfObjectsLeavesTheArrayToAnArrayPropertyOfPropertyNormalizer() {
    declared::declare();
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        Arc::new(
            PropertyNormalizer::new(PropertyNormalizerArgs {
                property_type_extractor: Some(phpdoc_reflection_extractor()),
                ..PropertyNormalizerArgs::default()
            })
            .unwrap(),
        ),
    ]);
    let items = dto_items_of(
        &serializer,
        "DummyWithArrayPropertyOfDtosDocumentedAsArrayObject",
    );
    assert!(items.as_array().is_some());
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionOfObjectsLeavesTheArrayToAnUntypedProperty() {
    let items = dto_items_of(
        &info_serializer(vec![]),
        "DummyWithUntypedDummyCollectionOfDtos",
    );
    assert!(items.as_array().is_some());
    assert_eq!(foo_and_bar(), dto_values(&items));
}

#[test]
fn testDenormalizeCollectionOfObjectsDoesNotDelegateAbstractCollectionClasses() {
    expect_error(
        delegating_serializer().denormalize(
            php_array!["items" => php_array![php_array!["value" => "foo"]]].into(),
            &local("DummyWithAbstractDummyCollectionOfDtos"),
            None,
            &ctx(),
        ),
        "NotNormalizableValueException",
        None,
    );
}

/// `iterator_to_array($items)` of a `DummyDtoCollection`.
fn collection_array(items: &Value) -> Value {
    assert_instance_of(&local("DummyDtoCollection"), items);
    declared::call(object(items), "getArrayCopy", &[])
}

#[test]
fn testDenormalizeDoesNotPassTheElementTypeOfAParentCollectionToNestedAttributes() {
    let result = delegating_serializer()
        .denormalize(
            php_array!["owners" => php_array![
                php_array!["items" => php_array!["foo", "bar"]],
            ]]
            .into(),
            &local("DummyWithListOfDummyCollectionOwners"),
            None,
            &ctx(),
        )
        .unwrap();
    let owners = declared::get(object(&result), "owners");
    let owner = owners.as_array().unwrap().get(&Key::Int(0)).unwrap();
    assert_eq!(
        Value::from(php_array!["foo", "bar"]),
        collection_array(&declared::get(object(owner), "items"))
    );
}

#[test]
fn testDenormalizeCollectionOfScalarsIntoAnInterfaceThroughADenormalizer() {
    let result = delegating_serializer()
        .denormalize(
            php_array!["items" => php_array!["foo", "bar"]].into(),
            &local("DummyWithDummyCollectionInterfaceOfScalars"),
            None,
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array!["foo", "bar"]),
        collection_array(&declared::get(object(&result), "items"))
    );
}

/// `new class { ... }` at `line`: public properties `(name, type,
/// attributes)`.
fn anon_class(line: u32, properties: &[(&str, Option<&str>, Vec<Attribute>)]) -> String {
    let name = declared::anonymous(FILE, line);
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let mut info = ClassInfo::new(&name);
        let mut attributes = ClassAttributes::default();
        for (property, ty, property_attributes) in properties {
            info = info.property(declared::declared_property(
                &name,
                property,
                Visibility::Public,
                *ty,
            ));
            attributes
                .properties
                .push(((*property).to_owned(), property_attributes.clone()));
        }
        declared::define(info, &[], attributes);
    }
    name
}

fn serialized_name(name: &str) -> Vec<Attribute> {
    vec![Attribute::new(
        "Symfony\\Component\\Serializer\\Attribute\\SerializedName",
        php_array![name],
    )]
}

fn serialized_path(path: &str) -> Vec<Attribute> {
    vec![Attribute::new(
        "Symfony\\Component\\Serializer\\Attribute\\SerializedPath",
        php_array![path],
    )]
}

/// `(new \ReflectionProperty($obj, $name))->isInitialized($obj)`.
fn is_initialized(object: &Object, name: &str) -> bool {
    engine::in_array_cast(object, name)
}

#[test]
fn testDenormalizeWithNumberAsSerializedNameAndNoArrayReindex() {
    let normalizer = TestNormalizer::with_metadata();
    let mut data = PhpArray::new();
    data.insert(Key::Int(1), Value::from("foo"));
    data.insert(Key::Int(99), Value::from("baz"));
    let class = anon_class(
        1386,
        &[
            ("foo", None, serialized_name("1")),
            ("baz", None, serialized_name("99")),
        ],
    );
    let test = normalizer.denormalize(data, &class).unwrap();
    assert_eq!(Value::from("foo"), declared::get(object(&test), "foo"));
    assert_eq!(Value::from("baz"), declared::get(object(&test), "baz"));
}

#[test]
fn testDenormalizeWithCorrectOrderOfAttributeAndProperty() {
    let normalizer = TestNormalizer::with_metadata();
    let class = anon_class(1410, &[("id", None, serialized_path("[data][id]"))]);
    let test = normalizer
        .denormalize(
            php_array!["id" => "root-level-id", "data" => php_array!["id" => "nested-id"]],
            &class,
        )
        .unwrap();
    assert_eq!(Value::from("nested-id"), declared::get(object(&test), "id"));
}

#[test]
fn testDenormalizeMissingAndNullNestedValues() {
    let normalizer = TestNormalizer::with_metadata();
    let class = anon_class(
        1429,
        &[
            ("foo", Some("?string"), serialized_path("[data][foo]")),
            ("bar", Some("?string"), serialized_path("[data][bar]")),
        ],
    );
    let test = normalizer
        .denormalize(
            php_array!["data" => php_array!["foo" => Value::Null]],
            &class,
        )
        .unwrap();
    let test = object(&test);
    assert_eq!(Value::Null, declared::get(test, "foo"));
    assert!(!is_initialized(test, "bar"));
}

#[test]
fn testDenormalizeNullCoalescingValues() {
    let normalizer = TestNormalizer::with_metadata();
    let class = anon_class(
        1457,
        &[
            ("foo", Some("?string"), serialized_path("[data][foo?]")),
            ("bar", Some("?string"), serialized_path("[data][bar?]")),
            (
                "nothing",
                Some("?string"),
                serialized_path("[empty_data?][nothing]"),
            ),
            (
                "notSet",
                Some("?string"),
                serialized_path("[not_set?][nothing]"),
            ),
            (
                "other",
                Some("?string"),
                serialized_path("[not_set?][other?]"),
            ),
        ],
    );
    let test = normalizer
        .denormalize(
            php_array!["data" => php_array!["foo" => "test"], "empty_data" => Value::Null],
            &class,
        )
        .unwrap();
    let test = object(&test);
    assert_eq!(Value::from("test"), declared::get(test, "foo"));
    assert!(!is_initialized(test, "bar"));
    assert_eq!(Value::Null, declared::get(test, "nothing"));
    assert!(!is_initialized(test, "notSet"));
    assert_eq!(Value::Null, declared::get(test, "other"));
}

/// `return $object->$attribute;`
fn read_attribute(
    _: &TestNormalizer,
    object: &Object,
    attribute: &str,
    _: Option<&str>,
    _: &Context,
) -> Result<Value> {
    engine::read_property(object, attribute).map_err(Error::php)
}

/// `return array_keys((array) $object);`
#[expect(clippy::unnecessary_wraps, reason = "a hook returns a Result")]
fn array_keys(
    _: &TestNormalizer,
    object: &Object,
    _: Option<&str>,
    _: &Context,
) -> Result<Vec<String>> {
    Ok(
        abstract_normalizer::to_array(&Value::Object(object.clone()))
            .iter()
            .map(|(key, _)| String::from_utf8_lossy(&key.bytes()).into_owned())
            .collect(),
    )
}

#[test]
fn testSerializedPathsOfSeveralObjectsWithTheSameNormalizer() {
    let normalizer = metadata_object_normalizer();
    let class = anon_class(
        1840,
        &[
            ("foo", Some("?string"), serialized_path("[data][foo]")),
            ("bar", Some("?string"), serialized_path("[data][bar]")),
        ],
    );
    let dummy = declared::new(&class, &[]);
    engine::write_property(&dummy, "bar", Value::Null).unwrap();

    for value in ["a", "b"] {
        engine::write_property(&dummy, "foo", value.into()).unwrap();
        let data = normalizer
            .normalize(&Value::Object(dummy.clone()), None, &ctx())
            .unwrap();
        let expected =
            Value::from(php_array!["data" => php_array!["foo" => value, "bar" => Value::Null]]);
        assert!(data.identical(&expected), "{data:?}");

        let test = normalizer
            .denormalize(
                php_array!["data" => php_array!["foo" => value]].into(),
                &class,
                None,
                &ctx(),
            )
            .unwrap();
        assert_eq!(Value::from(value), declared::get(object(&test), "foo"));
        assert_eq!(Value::Null, declared::get(object(&test), "bar"));
    }
}

#[test]
fn testNormalizeBasedOnAllowedAttributes() {
    let normalizer = TestNormalizer::with_hooks(
        Kind::Anonymous,
        Args::default(),
        Hooks {
            class: Some(declared::anonymous(FILE, 1480)),
            get_allowed_attributes: Some(Box::new(|_, _, _| {
                Ok(Some(vec![AttributeMetadata::new("foo")]))
            })),
            get_attribute_value: Some(Box::new(read_attribute)),
            ..Hooks::default()
        },
    );
    let object = declared::new(&local("Dummy"), &[]);
    engine::write_property(&object, "foo", "foo".into()).unwrap();
    engine::write_property(&object, "bar", "bar".into()).unwrap();
    assert_eq!(
        Value::from(php_array!["foo" => "foo"]),
        normalizer
            .normalize(&Value::Object(object), None, &ctx())
            .unwrap()
    );
}

#[test]
fn testDenormalizeUntypedFormat() {
    let serializer = serializer(vec![info_object_normalizer()]);
    let actual = serializer
        .denormalize(
            php_array!["value" => ""].into(),
            &fixture("DummyWithObjectOrNull"),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_equals(
        declared::value(&fixture("DummyWithObjectOrNull"), &[Value::Null]),
        &actual,
    );
}

#[test]
fn testDenormalizeUntypedFormatNotNormalizable() {
    let serializer = serializer(vec![
        Arc::new(CustomNormalizer::new()),
        info_object_normalizer(),
    ]);
    expect_error(
        serializer.denormalize(
            php_array!["value" => "test"].into(),
            &fixture("DummyWithNotNormalizable"),
            Some("xml"),
            &ctx(),
        ),
        "NotNormalizableValueException",
        Some("Custom exception message"),
    );
}

#[test]
fn testDenormalizeUntypedFormatMissingArg() {
    let serializer = serializer(vec![info_object_normalizer()]);
    expect_error(
        serializer.denormalize(
            php_array!["value" => "invalid"].into(),
            &fixture("DummyWithObjectOrNull"),
            Some("xml"),
            &ctx(),
        ),
        "MissingConstructorArgumentsException",
        None,
    );
}

#[test]
fn testDenormalizeUntypedFormatScalar() {
    let serializer = serializer(vec![info_object_normalizer()]);
    let actual = serializer
        .denormalize(
            php_array!["value" => "false"].into(),
            &fixture("DummyWithObjectOrBool"),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_equals(
        declared::value(&fixture("DummyWithObjectOrBool"), &[Value::Bool(false)]),
        &actual,
    );
}

#[test]
fn testDenormalizeUntypedStringObject() {
    let serializer = serializer(vec![
        Arc::new(CustomNormalizer::new()),
        info_object_normalizer(),
    ]);
    let actual = serializer
        .denormalize(
            php_array!["value" => ""].into(),
            &fixture("DummyWithStringObject"),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_equals(
        declared::value(
            &fixture("DummyWithStringObject"),
            &[declared::value(&fixture("DummyString"), &[])],
        ),
        &actual,
    );
    let value = declared::get(object(&actual), "value");
    assert_equals("", &declared::get(object(&value), "value"));
}

#[test]
fn testDenormalizeStringKeyedCollectionDecodedFromXml() {
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        Arc::new(BackedEnumNormalizer),
        info_object_normalizer(),
    ]);
    let actual = serializer
        .denormalize(
            php_array![
                "children" => php_array!["a" => php_array!["bar" => "first"]],
                "enums" => php_array!["a" => "a"],
                "strings" => php_array!["a" => "first"],
            ]
            .into(),
            &local("StringKeyedCollectionsDummy"),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    let actual = object(&actual);

    let child = declared::new(&local("DummyChild"), &[]);
    engine::write_property(&child, "bar", "first".into()).unwrap();
    assert_equals(
        php_array!["a" => Value::Object(child)],
        &declared::get(actual, "children"),
    );
    let enums = declared::get(actual, "enums");
    let enums = enums.as_array().unwrap();
    assert_eq!(1, enums.len());
    assert!(Object::ptr_eq(
        object(&enum_case("EnumA", "A")),
        object(enums.get_str("a").unwrap())
    ));
    assert_eq!(
        Value::from(php_array!["a" => "first"]),
        declared::get(actual, "strings")
    );
}

#[test]
fn testDenormalizeUnionOfCollectionAndScalarDecodedFromXml() {
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        info_object_normalizer(),
    ]);
    let actual = serializer
        .denormalize(
            php_array!["children" => "plain"].into(),
            &local("DummyWithChildrenOrString"),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from("plain"),
        declared::get(object(&actual), "children")
    );
}

#[test]
fn testDenormalizeObjectIntoListOfObjects() {
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        info_object_normalizer(),
    ]);
    let class = local("DummyWithListOfChildren");
    let child = local("DummyChildWithConstructor");

    let error = serializer
        .denormalize(
            php_array!["children" => Value::new_object(DateTimeImmutable::now())].into(),
            &class,
            None,
            &ctx(),
        )
        .expect_err("A NotNormalizableValueException should have been thrown.");
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException"));
    assert_eq!(
        format!(
            "The type of the \"children\" attribute for class \"{class}\" must be one of \"{child}[]\" (\"DateTimeImmutable\" given)."
        ),
        error.get_message()
    );

    let error = expect_error(
        serializer.denormalize(
            php_array!["children" => StdClass::object(php_array!["bar" => "first"])].into(),
            &class,
            None,
            &ctx(),
        ),
        "NotNormalizableValueException",
        None,
    );
    assert_eq!(
        format!(
            "The type of the \"children\" attribute for class \"{class}\" must be one of \"{child}[]\" (\"stdClass\" given)."
        ),
        error.get_message()
    );
}

#[test]
fn testDenormalizeObjectIntoObjectCollectionOfObjects() {
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        info_object_normalizer(),
    ]);
    let children = Value::new_object(ArrayObject::new(php_array![declared::value(
        &local("DummyChildWithConstructor"),
        &["first".into()],
    )]));
    let actual = serializer
        .denormalize(
            php_array!["children" => children.clone()].into(),
            &local("DummyWithArrayObjectOfChildren"),
            None,
            &ctx(),
        )
        .unwrap();
    assert!(Object::ptr_eq(
        object(&children),
        object(&declared::get(object(&actual), "children"))
    ));
}

#[test]
fn testDenormalizeArrayIntoListOfObjects() {
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        info_object_normalizer(),
    ]);
    let actual = serializer
        .denormalize(
            php_array!["children" => php_array![php_array!["bar" => "first"]]].into(),
            &local("DummyWithListOfChildren"),
            None,
            &ctx(),
        )
        .unwrap();
    assert_equals(
        php_array![declared::value(
            &local("DummyChildWithConstructor"),
            &["first".into()]
        )],
        &declared::get(object(&actual), "children"),
    );
}

/// `getDenormalizerForUnionsWithObjectType()`.
fn unions_with_object_type_denormalizer() -> Arc<php2rs_rustfony_serializer::Serializer> {
    declared::declare();
    let factory = attribute_factory();
    serializer(vec![
        Arc::new(BackedEnumNormalizer),
        Arc::new(DateTimeNormalizer::default()),
        Arc::new(CustomNormalizer::new()),
        Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                class_metadata_factory: Some(factory.clone()),
                name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
                property_type_extractor: Some(phpdoc_reflection_extractor()),
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
    ])
}

fn denormalize_union(
    attribute: &str,
    data: Value,
    format: Option<&str>,
    context: &Context,
) -> Result<Value> {
    let mut array = PhpArray::new();
    array.insert(attribute, data);
    unions_with_object_type_denormalizer().denormalize(
        Value::Array(array),
        &local("DummyWithObjectOrScalarUnion"),
        format,
        context,
    )
}

#[rstest]
#[case::int("int", || Value::Int(5), || Value::Int(5))]
#[case::int_from_phpdoc("docBlock", || Value::Int(5), || Value::Int(5))]
#[case::string("string", || Value::from("abc"), || Value::from("abc"))]
#[case::backed_enum("enum", || Value::from("a"), || enum_case("EnumA", "A"))]
fn testDenormalizeScalarIntoUnionWithObjectTypeTriesTheOtherTypes(
    #[case] attribute: &str,
    #[case] data: fn() -> Value,
    #[case] expected: fn() -> Value,
) {
    let actual = denormalize_union(attribute, data(), None, &ctx()).unwrap();
    let actual = declared::get(object(&actual), attribute);
    match (expected(), &actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            assert!(Object::ptr_eq(&expected, actual));
        }
        (expected, actual) => assert_eq!(&expected, actual),
    }
}

fn dummy_string_5() -> Value {
    let string = declared::new(&fixture("DummyString"), &[]);
    engine::write_property(&string, "value", Value::Int(5)).unwrap();
    Value::Object(string)
}

fn xml_scalar_5() -> Value {
    let xml = declared::new(&local("XmlScalarDummy"), &[]);
    engine::write_property(&xml, "value", "5".into()).unwrap();
    Value::Object(xml)
}

fn integer_backed_success() -> Value {
    declared::declare();
    let cases = php2rs_rustfony_serializer::php::enum_cases(&fixture("IntegerBackedEnumDummy"))
        .expect("an enum");
    Value::Object(
        cases
            .into_iter()
            .find(|c| engine::read_property(c, "name").ok() == Some(Value::from("SUCCESS")))
            .expect("SUCCESS"),
    )
}

#[rstest]
#[case::date(
    "date",
    || Value::from("2024-01-01T00:00:00+00:00"),
    || Value::new_object(DateTimeImmutable::new("2024-01-01T00:00:00+00:00", None).unwrap()),
    None
)]
#[case::backed_enum("enumOrString", || Value::Int(200), integer_backed_success, None)]
#[case::denormalizable("denormalizable", || Value::Int(5), dummy_string_5, None)]
#[case::xml("xml", || Value::from("5"), xml_scalar_5, Some("xml"))]
fn testDenormalizeScalarIntoUnionKeepsObjectTypesDenormalizedFromScalars(
    #[case] attribute: &str,
    #[case] data: fn() -> Value,
    #[case] expected: fn() -> Value,
    #[case] format: Option<&str>,
) {
    let actual = denormalize_union(attribute, data(), format, &ctx()).unwrap();
    assert_equals(expected(), &declared::get(object(&actual), attribute));
}

#[rstest]
#[case::string("int", || Value::from("abc"), "The type of the \"int\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\DummyWithObjectOrScalarUnion\" must be one of \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\DummyChild\", \"int\" (\"string\" given).")]
#[case::null("int", || Value::Null, "The type of the \"int\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\DummyWithObjectOrScalarUnion\" must be one of \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\DummyChild\", \"int\" (\"null\" given).")]
#[case::nullable("nullable", || Value::Int(5), "The type of the \"nullable\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\DummyWithObjectOrScalarUnion\" must be one of \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\DummyChild\", \"null\" (\"int\" given).")]
fn testDenormalizeScalarMatchingNoTypeOfUnionWithObjectType(
    #[case] attribute: &str,
    #[case] data: fn() -> Value,
    #[case] expected_message: &str,
) {
    expect_error(
        denormalize_union(attribute, data(), None, &ctx()),
        "NotNormalizableValueException",
        Some(expected_message),
    );
}

#[rstest]
#[case::string("docBlock", Value::from("abc"))]
#[case::nullable("nullableDocBlock", Value::Int(5))]
fn testDenormalizeScalarMatchingNoTypeOfUnionWithObjectTypeWithoutTypeEnforcement(
    #[case] attribute: &str,
    #[case] data: Value,
) {
    let actual = denormalize_union(
        attribute,
        data.clone(),
        None,
        &php_array![DISABLE_TYPE_ENFORCEMENT => true],
    )
    .unwrap();
    assert_eq!(data, declared::get(object(&actual), attribute));
}

#[test]
fn testDebugTraceIdDoesNotChangeContextCacheKey() {
    let normalizer = TestNormalizer::with_hooks(
        Kind::Dummy,
        Args::default(),
        Hooks {
            class: Some(declared::anonymous(FILE, 1676)),
            extract_attributes: Some(Box::new(|this, object, format, context| {
                let calls = php2rs_compatibility_tools::value::ops::to_int(
                    &this.state("extractAttributesCalls"),
                );
                this.set_state("extractAttributesCalls", Value::Int(calls + 1));
                array_keys(this, object, format, context)
            })),
            get_attribute_value: Some(Box::new(read_attribute)),
            ..Hooks::default()
        },
    );
    let serializer = serializer(vec![normalizer.clone()]);

    let dummy = declared::new(&local("Dummy"), &[]);
    engine::write_property(&dummy, "foo", "foo".into()).unwrap();
    let dummy = Value::Object(dummy);

    serializer
        .normalize(&dummy, None, &php_array![DEBUG_TRACE_ID => "first"])
        .unwrap();
    serializer
        .normalize(&dummy, None, &php_array![DEBUG_TRACE_ID => "second"])
        .unwrap();

    assert_eq!(Value::Int(1), normalizer.state("extractAttributesCalls"));
}

fn foobar_with_empty_foo() -> Value {
    let foobar = declared::new(&local("Dummy"), &[]);
    engine::write_property(&foobar, "foo", declared::value(&local("EmptyDummy"), &[])).unwrap();
    engine::write_property(&foobar, "bar", "bar".into()).unwrap();
    engine::write_property(&foobar, "baz", "baz".into()).unwrap();
    Value::Object(foobar)
}

/// The anonymous subclass at `line` whose `createChildContext()` records
/// the child's `cache_key` with `record`.
fn cache_key_recorder(line: u32, record: fn(&TestNormalizer, &str, Value)) -> Arc<TestNormalizer> {
    TestNormalizer::with_hooks(
        Kind::Dummy,
        Args::default(),
        Hooks {
            class: Some(declared::anonymous(FILE, line)),
            extract_attributes: Some(Box::new(array_keys)),
            get_attribute_value: Some(Box::new(read_attribute)),
            create_child_context: Some(Box::new(move |this, parent, attribute, format| {
                let child = this.parent_create_child_context(parent, attribute, format);
                record(
                    this,
                    attribute,
                    child.get_str("cache_key").cloned().unwrap_or(Value::Null),
                );
                Ok(child)
            })),
            ..Hooks::default()
        },
    )
}

#[test]
fn testResetClearsTheAttributesCache() {
    let normalizer = TestNormalizer::with_hooks(
        Kind::Dummy,
        Args::default(),
        Hooks {
            class: Some(declared::anonymous(FILE, 2085)),
            extract_attributes: Some(Box::new(|this, object, format, context| {
                let calls = php2rs_compatibility_tools::value::ops::to_int(
                    &this.state("extractAttributesCalls"),
                );
                this.set_state("extractAttributesCalls", Value::Int(calls + 1));
                array_keys(this, object, format, context)
            })),
            get_attribute_value: Some(Box::new(read_attribute)),
            ..Hooks::default()
        },
    );
    let serializer = serializer(vec![normalizer.clone()]);

    let dummy = declared::new(&local("Dummy"), &[]);
    engine::write_property(&dummy, "foo", "foo".into()).unwrap();
    let dummy = Value::Object(dummy);

    serializer.normalize(&dummy, None, &ctx()).unwrap();
    serializer.normalize(&dummy, None, &ctx()).unwrap();

    assert_eq!(Value::Int(1), normalizer.state("extractAttributesCalls"));

    normalizer.abstract_object_normalizer().reset();
    serializer.normalize(&dummy, None, &ctx()).unwrap();

    assert_eq!(Value::Int(2), normalizer.state("extractAttributesCalls"));
}

#[test]
fn testProvidingContextCacheKeyGeneratesSameChildContextCacheKey() {
    let foobar = foobar_with_empty_foo();
    let normalizer = cache_key_recorder(1710, |this, _, key| {
        this.set_state("childContextCacheKey", key);
    });
    let serializer = serializer(vec![normalizer.clone()]);

    serializer
        .normalize(
            &foobar,
            None,
            &php_array!["cache_key" => "hardcoded", "iri" => "/dummy/1"],
        )
        .unwrap();
    let first = normalizer.state("childContextCacheKey");

    serializer
        .normalize(
            &foobar,
            None,
            &php_array!["cache_key" => "hardcoded", "iri" => "/dummy/2"],
        )
        .unwrap();
    let second = normalizer.state("childContextCacheKey");

    assert_eq!(first, second);
}

#[test]
fn testChildContextChangesContextCacheKey() {
    let foobar = foobar_with_empty_foo();
    let normalizer = cache_key_recorder(1750, |this, attribute, key| {
        this.set_state_entry("childContextCacheKeys", attribute, key);
    });
    let serializer = serializer(vec![normalizer.clone()]);
    serializer
        .normalize(
            &foobar,
            None,
            &php_array!["cache_key" => "hardcoded", "iri" => "/dummy/1"],
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array![
            "foo" => "hardcoded-foo",
            "bar" => "hardcoded-bar",
            "baz" => "hardcoded-baz",
        ]),
        normalizer.state("childContextCacheKeys")
    );
}

#[test]
fn testChildContextCacheKeyStaysFalseWhenOriginalCacheKeyIsFalse() {
    let foobar = foobar_with_empty_foo();
    let normalizer = cache_key_recorder(1785, |this, _, key| {
        this.set_state("childContextCacheKey", key);
    });
    let serializer = serializer(vec![normalizer.clone()]);
    serializer
        .normalize(&foobar, None, &php_array!["cache_key" => false])
        .unwrap();
    assert_eq!(Value::Bool(false), normalizer.state("childContextCacheKey"));
}

/// The name converter of `testCollectionItemsShareTheSameCacheKey()`.
#[derive(Default)]
struct CacheKeyRecordingNameConverter {
    cache_keys: Mutex<PhpArray>,
}

impl NameConverterInterface for CacheKeyRecordingNameConverter {
    fn normalize(
        &self,
        property_name: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &Context,
    ) -> Result<String> {
        Ok(property_name.to_owned())
    }

    fn denormalize(
        &self,
        property_name: &str,
        _: Option<&str>,
        _: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        let key = context.get_str("cache_key").cloned().unwrap_or(Value::Null);
        let key = Key::from_value(&key).unwrap_or_else(|| Key::from(""));
        self.cache_keys
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Value::Bool(true));
        Ok(property_name.to_owned())
    }
}

#[test]
fn testCollectionItemsShareTheSameCacheKey() {
    declared::declare();
    let name_converter = Arc::new(CacheKeyRecordingNameConverter::default());
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                name_converter: Some(name_converter.clone()),
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
    ]);
    serializer
        .denormalize(
            php_array![
                "first" => php_array!["foo" => "a"],
                "second" => php_array!["foo" => "b"],
                "third" => php_array!["foo" => "c"],
            ]
            .into(),
            &format!("{}[]", local("Dummy")),
            None,
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        1,
        name_converter
            .cache_keys
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    );
}

#[test]
fn testNestedObjectsShareTheCachesOfTheNameConverter() {
    declared::declare();
    let factory = attribute_factory();
    let name_converter = Arc::new(MetadataAwareNameConverter::new(factory.clone(), None));
    let serializer = serializer(vec![Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            class_metadata_factory: Some(factory),
            name_converter: Some(name_converter.clone()),
            property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    )]);

    let mut data = php_array!["baz" => "foo0"];
    for i in 1..100 {
        data = php_array!["baz" => format!("foo{i}"), "child" => data];
    }

    let mut object = serializer
        .denormalize(
            data.into(),
            &fixture("Attributes\\SerializedNameDummy"),
            None,
            &ctx(),
        )
        .unwrap();

    for i in (0..100).rev() {
        let current = self::object(&object).clone();
        assert_eq!(
            Value::from(format!("foo{i}")),
            declared::get(&current, "foo")
        );
        object = declared::get(&current, "child");
    }

    assert_eq!(1, name_converter.denormalize_cache_len());
    assert_eq!(1, name_converter.attributes_metadata_cache_len());
}

#[test]
fn testAttributesCacheSizeLimit() {
    fn create_tree(depth: u32) -> Value {
        let node = declared::new(&local("Dummy"), &[]);
        if depth > 0 {
            engine::write_property(&node, "foo", create_tree(depth - 1)).unwrap();
            engine::write_property(&node, "bar", create_tree(depth - 1)).unwrap();
        }
        Value::Object(node)
    }

    declared::declare();
    let normalizer = Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap());
    let serializer = serializer(vec![normalizer.clone()]);

    let data = serializer
        .normalize(&create_tree(10), None, &ctx())
        .unwrap();

    let mut value = &data;
    for key in [
        "bar", "foo", "bar", "foo", "bar", "foo", "bar", "foo", "bar", "foo",
    ] {
        value = value.as_array().unwrap().get_str(key).unwrap();
    }
    assert_eq!(Some(&Value::Null), value.as_array().unwrap().get_str("bar"));

    assert!(
        normalizer
            .abstract_object_normalizer()
            .attributes_cache_len()
            <= 1001
    );
}

#[test]
fn testTypesCacheSizeLimit() {
    let name = declared::anonymous(FILE, 1888);
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let info = ClassInfo::new(&name).method(declared::signature(
            &name,
            "__set(string name, value): void",
        ));
        declared::define(
            info,
            &[("__set", |_, _| Ok(Value::Null))],
            ClassAttributes::default(),
        );
    }
    let object = declared::value(&name, &[]);
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();

    for i in 0..2000 {
        let mut data = PhpArray::new();
        data.insert(format!("attribute{i}").as_str(), Value::from("value"));
        normalizer
            .denormalize(
                Value::Array(data),
                &name,
                None,
                &php_array!["object_to_populate" => object.clone()],
            )
            .unwrap();
    }

    assert!(normalizer.abstract_object_normalizer().type_cache_len() <= 1001);
}

#[test]
fn testDenormalizeXmlScalar() {
    let normalizer = TestNormalizer::with_hooks(
        Kind::Anonymous,
        Args {
            name_converter: Some(Arc::new(MetadataAwareNameConverter::new(
                attribute_factory(),
                None,
            ))),
            ..Args::default()
        },
        Hooks {
            class: Some(declared::anonymous(FILE, 1906)),
            ..Hooks::default()
        },
    );
    let result = normalizer
        .denormalize_with("scalar", &local("XmlScalarDummy"), Some("xml"), &ctx())
        .unwrap();
    assert_eq!(
        Value::from("scalar"),
        declared::get(object(&result), "value")
    );
}

#[test]
fn testNormalizationWithMaxDepthOnStdclassObjectDoesNotThrowWarning() {
    declared::declare();
    let object = StdClass::object(php_array!["string" => "yes"]);
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(attribute_factory()),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let result = normalizer
        .normalize(&object, None, &php_array![ENABLE_MAX_DEPTH => true])
        .unwrap();
    assert_eq!(Value::from(php_array!["string" => "yes"]), result);
}

// --- AbstractObjectNormalizerWithMetadataAndPropertyTypeExtractors ---

fn typed() -> Arc<TestNormalizer> {
    TestNormalizer::with_type_extractors()
}

fn scalar_collections() -> String {
    local("ScalarCollectionsDummy")
}

#[test]
fn testDenormalizeCollectionOfScalarTypesPropertyWithPhpDocExtractor() {
    let normalizer = typed();
    let data = php_array![
        "type" => "foo",
        "values" => php_array![
            php_array!["1"],
            php_array!["2"],
            php_array!["3"],
            php_array!["4"],
            php_array!["5"],
        ],
    ];
    let class = local("ScalarCollectionDocBlockDummy");
    let expected = declared::value(
        &class,
        &[php_array![
            php_array![1],
            php_array![2],
            php_array![3],
            php_array![4],
            php_array![5],
        ]
        .into()],
    );
    assert_equals(expected, &normalizer.denormalize(data, &class).unwrap());
}

#[test]
fn testDenormalizeConvertsScalarCollectionElements() {
    let normalizer = typed();
    let dummy = normalizer
        .denormalize_with(
            php_array![
                "ints" => php_array!["1", "2"],
                "floats" => php_array!["1.5", Value::Null],
                "bools" => php_array!["name" => "true"],
            ],
            &scalar_collections(),
            None,
            &php_array![ENABLE_TYPE_CONVERSION => true],
        )
        .unwrap();
    let dummy = object(&dummy);
    assert_eq!(Value::from(php_array![1, 2]), declared::get(dummy, "ints"));
    assert_eq!(
        Value::from(php_array![1.5, Value::Null]),
        declared::get(dummy, "floats")
    );
    assert_eq!(
        Value::from(php_array!["name" => true]),
        declared::get(dummy, "bools")
    );
}

#[test]
fn testDenormalizeConvertsScalarCollectionElementsDecodedFromXml() {
    let normalizer = typed();
    let dummy = normalizer
        .denormalize_with(
            php_array!["ints" => php_array!["1", "2"]],
            &scalar_collections(),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array![1, 2]),
        declared::get(object(&dummy), "ints")
    );
}

#[test]
fn testDenormalizeNestedScalarCollectionDecodedFromXml() {
    let normalizer = typed();
    let episode0 = php_array!["@system" => "xmltv_ns", "#" => "3.4.0/1"];
    let episode1 = php_array!["@system" => "onscreen", "#" => "S04E05"];
    let all_episodes = php_array![episode0, episode1.clone()];
    let dummy = normalizer
        .denormalize_with(
            php_array!["stringMaps" => all_episodes.clone()],
            &scalar_collections(),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from(all_episodes),
        declared::get(object(&dummy), "stringMaps")
    );

    // a single node is decoded as the element itself instead of a list
    let dummy = normalizer
        .denormalize_with(
            php_array!["stringMaps" => episode1.clone()],
            &scalar_collections(),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array![episode1]),
        declared::get(object(&dummy), "stringMaps")
    );
}

#[test]
fn testDenormalizeStringKeyedScalarCollectionDecodedFromXml() {
    let normalizer = typed();
    let dummy = normalizer
        .denormalize_with(
            php_array![
                "bools" => php_array!["a" => "true"],
                "intsByName" => php_array!["a" => php_array!["1", "2"], "b" => "3"],
            ],
            &scalar_collections(),
            Some("xml"),
            &php_array![ENABLE_TYPE_CONVERSION => true],
        )
        .unwrap();
    let dummy = object(&dummy);
    assert_eq!(
        Value::from(php_array!["a" => true]),
        declared::get(dummy, "bools")
    );
    assert_eq!(
        Value::from(php_array!["a" => php_array![1, 2], "b" => php_array![3]]),
        declared::get(dummy, "intsByName")
    );
}

#[test]
fn testDenormalizeEnforcesScalarListElementTypeOnSingleNodeDecodedFromXml() {
    let normalizer = typed();
    let error = normalizer
        .denormalize_with(
            php_array!["ints" => php_array!["@id" => "1", "#" => "2"]],
            &scalar_collections(),
            Some("xml"),
            &ctx(),
        )
        .expect_err("A NotNormalizableValueException should have been thrown.");
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException"));
    assert_eq!(Some("ints[0]"), error.get_path());
}

#[test]
fn testDenormalizeEnforcesScalarCollectionElementType() {
    let normalizer = typed();
    let error = normalizer
        .denormalize_with(
            php_array!["ints" => php_array![1, "nope"]],
            &scalar_collections(),
            None,
            &php_array![ENABLE_TYPE_CONVERSION => true],
        )
        .expect_err("A NotNormalizableValueException should have been thrown.");
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException"));
    assert_eq!(
        format!(
            "The type of the \"ints\" attribute for class \"{}\" must be int (\"nope\" given).",
            scalar_collections()
        ),
        error.get_message()
    );
    assert_eq!(Some("ints[1]"), error.get_path());
}

#[test]
fn testDenormalizeEnforcesNestedScalarCollectionElementType() {
    let normalizer = typed();
    let error = normalizer
        .denormalize(
            php_array!["intsByName" => php_array!["a" => php_array![1, "nope"]]],
            &scalar_collections(),
        )
        .expect_err("A NotNormalizableValueException should have been thrown.");
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException"));
    assert_eq!(Some("intsByName[a][1]"), error.get_path());
}

#[test]
fn testDenormalizeConvertsNestedScalarCollectionElements() {
    let normalizer = typed();
    let dummy = normalizer
        .denormalize_with(
            php_array!["intsByName" => php_array!["a" => php_array!["1", "2"]]],
            &scalar_collections(),
            None,
            &php_array![ENABLE_TYPE_CONVERSION => true],
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array!["a" => php_array![1, 2]]),
        declared::get(object(&dummy), "intsByName")
    );
}

#[test]
fn testDenormalizeCollectsScalarCollectionElementErrors() {
    let serializer = serializer(vec![typed()]);
    let error = serializer
        .denormalize(
            php_array!["ints" => php_array!["nope", 2, php_array!["a" => 1]]].into(),
            &scalar_collections(),
            None,
            &php_array![COLLECT_DENORMALIZATION_ERRORS => true],
        )
        .expect_err("A PartialDenormalizationException should have been thrown.");
    let partial = error.partial().expect("a PartialDenormalizationException");
    let paths: Vec<Option<&str>> = partial
        .not_normalizable_errors
        .iter()
        .map(Error::get_path)
        .collect();
    assert_eq!(vec![Some("ints[0]"), Some("ints[2]")], paths);
    let mut expected = PhpArray::new();
    expected.insert(Key::Int(1), Value::Int(2));
    assert_eq!(
        Value::Array(expected),
        declared::get(object(&partial.data), "ints")
    );
}

#[test]
fn testDenormalizeCollectingErrorsKeepsUnionCollectionFallback() {
    let serializer = serializer(vec![typed()]);
    let dummy = serializer
        .denormalize(
            php_array!["intsOrStrings" => php_array!["nope"]].into(),
            &scalar_collections(),
            None,
            &php_array![COLLECT_DENORMALIZATION_ERRORS => true],
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array!["nope"]),
        declared::get(object(&dummy), "intsOrStrings")
    );
}

#[test]
fn testDenormalizeKeepsScalarCollectionElementsWhenTypeEnforcementIsDisabled() {
    let normalizer = typed();
    let dummy = normalizer
        .denormalize_with(
            php_array!["ints" => php_array![1, "nope"]],
            &scalar_collections(),
            None,
            &php_array![DISABLE_TYPE_ENFORCEMENT => true],
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array![1, "nope"]),
        declared::get(object(&dummy), "ints")
    );
}

/// `$context + [DISABLE_TYPE_ENFORCEMENT => true]`.
fn without_type_enforcement(mut context: PhpArray) -> PhpArray {
    if context.get_str(DISABLE_TYPE_ENFORCEMENT).is_none() {
        context.insert(DISABLE_TYPE_ENFORCEMENT, Value::Bool(true));
    }
    context
}

#[rstest]
#[case::xml("xml", PhpArray::new())]
#[case::csv("csv", PhpArray::new())]
#[case::other("other", php_array![ENABLE_TYPE_CONVERSION => true])]
fn testDenormalizeKeepsUnconvertibleScalarCollectionElementsWhenTypeEnforcementIsDisabled(
    #[case] format: &str,
    #[case] context: PhpArray,
) {
    let normalizer = typed();
    let dummy = normalizer
        .denormalize_with(
            php_array!["ints" => php_array!["1", "nope", ""]],
            &scalar_collections(),
            Some(format),
            &without_type_enforcement(context),
        )
        .unwrap();
    assert_eq!(
        Value::from(php_array![1, "nope", ""]),
        declared::get(object(&dummy), "ints")
    );
}

#[rstest]
#[case::xml("xml", PhpArray::new())]
#[case::csv("csv", PhpArray::new())]
#[case::other("other", php_array![ENABLE_TYPE_CONVERSION => true])]
fn testDenormalizeKeepsUnconvertibleBasicTypePropertiesWhenTypeEnforcementIsDisabled(
    #[case] format: &str,
    #[case] context: PhpArray,
) {
    let normalizer = typed();
    let object = normalizer
        .denormalize_with(
            php_array!["boolTrue1" => "maybe", "int1" => "nope", "float1" => "nope"],
            &local("ObjectWithBasicProperties"),
            Some(format),
            &without_type_enforcement(context),
        )
        .unwrap();
    let object = self::object(&object);
    assert_eq!(Value::from("maybe"), declared::get(object, "boolTrue1"));
    assert_eq!(Value::from("nope"), declared::get(object, "int1"));
    assert_eq!(Value::from("nope"), declared::get(object, "float1"));
}

#[test]
fn testDenormalizeCollectionOfUnionTypesPropertyWithPhpDocExtractor() {
    let normalizer = typed();
    let values1 = php_array!["foo" => "foo", "bar" => 222];
    let values2 = php_array!["baz" => "baz", "qux" => 333];
    let class = local("UnionCollectionDocBlockDummy");
    let expected = declared::new(&class, &[values1.clone().into()]);
    engine::write_property(&expected, "values2", values2.clone().into()).unwrap();
    assert_equals(
        Value::Object(expected),
        &normalizer
            .denormalize(
                php_array!["values1" => values1, "values2" => values2],
                &class,
            )
            .unwrap(),
    );
}

#[test]
fn testDenormalizeMixedProperty() {
    let normalizer = typed();
    let class = local("MixedPropertyDummy");
    let expected = declared::new(&class, &[]);
    engine::write_property(&expected, "foo", "bar".into()).unwrap();
    assert_equals(
        Value::Object(expected),
        &normalizer
            .denormalize(php_array!["foo" => "bar"], &class)
            .unwrap(),
    );
}

#[rstest]
#[case::false_property(true, "FalsePropertyDummy")]
#[case::true_property(false, "TruePropertyDummy")]
fn testDenormalizeBooleanTypesWithNotMatchingData(#[case] foo_value: bool, #[case] ty: &str) {
    let normalizer = typed();
    expect_error(
        normalizer.denormalize(php_array!["foo" => foo_value], &local(ty)),
        "NotNormalizableValueException",
        None,
    );
}

#[test]
fn testDeserializeAndSerializeConstructorAndIgnoreAndInterfacedObjectsWithTheClassMetadataDiscriminator()
 {
    declared::declare();
    let example = declared::value(&fixture("DummyMessageNumberFour"), &["Hello".into()]);
    let factory = attribute_factory();
    let normalizer = PropertyNormalizer::new(PropertyNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        property_type_extractor: Some(phpdoc_reflection_extractor()),
        class_discriminator_resolver: Some(Arc::new(ClassDiscriminatorFromClassMetadata::new(
            factory,
        ))),
        ..PropertyNormalizerArgs::default()
    })
    .unwrap();

    let serialized = normalizer
        .normalize(&example, Some("json"), &ctx())
        .unwrap();
    let deserialized = normalizer
        .denormalize(
            serialized,
            &fixture("DummyMessageInterface"),
            Some("json"),
            &ctx(),
        )
        .unwrap();
    assert_equals(example, &deserialized);
}

fn bool_property(format: Option<&str>, foo_value: Value) -> Value {
    let dummy = typed()
        .denormalize_with(
            php_array!["foo" => foo_value],
            &local("BoolPropertyDummy"),
            format,
            &php_array![FILTER_BOOL => true],
        )
        .unwrap();
    declared::get(object(&dummy), "foo")
}

fn expected_bool(expected: Option<bool>) -> Value {
    expected.map_or(Value::Null, Value::Bool)
}

#[rstest]
#[case(Value::from("true"), Some(true))]
#[case(Value::from("True"), Some(true))]
#[case(Value::from("TRUE"), Some(true))]
#[case(Value::from("1"), Some(true))]
#[case(Value::Int(1), Some(true))]
#[case(Value::from("yes"), Some(true))]
#[case(Value::from("Yes"), Some(true))]
#[case(Value::from("YES"), Some(true))]
#[case(Value::from("on"), Some(true))]
#[case(Value::from("On"), Some(true))]
#[case(Value::from("ON"), Some(true))]
#[case(Value::from("false"), Some(false))]
#[case(Value::from("False"), Some(false))]
#[case(Value::from("FALSE"), Some(false))]
#[case(Value::from("0"), Some(false))]
#[case(Value::Int(0), Some(false))]
#[case(Value::from("no"), Some(false))]
#[case(Value::from("No"), Some(false))]
#[case(Value::from("NO"), Some(false))]
#[case(Value::from("off"), Some(false))]
#[case(Value::from("Off"), Some(false))]
#[case(Value::from("OFF"), Some(false))]
#[case(Value::from(""), Some(false))]
#[case(Value::Null, None)]
#[case(Value::from("null"), None)]
#[case(Value::from("something"), None)]
#[case(Value::from("foo"), None)]
#[case(Value::Int(1_234_567_890), None)]
#[case(Value::Int(-1_234_567_890), None)]
fn testDenormalizeBooleanTypeWithFilterBool(
    #[case] foo_value: Value,
    #[case] expected: Option<bool>,
) {
    assert_eq!(expected_bool(expected), bool_property(None, foo_value));
}

#[rstest]
#[case(Value::from("true"), Some(true))]
#[case(Value::from("True"), Some(true))]
#[case(Value::from("TRUE"), Some(true))]
#[case(Value::from("1"), Some(true))]
#[case(Value::Int(1), Some(true))]
#[case(Value::from("yes"), Some(true))]
#[case(Value::from("Yes"), Some(true))]
#[case(Value::from("YES"), Some(true))]
#[case(Value::from("on"), Some(true))]
#[case(Value::from("On"), Some(true))]
#[case(Value::from("ON"), Some(true))]
#[case(Value::from("false"), Some(false))]
#[case(Value::from("False"), Some(false))]
#[case(Value::from("FALSE"), Some(false))]
#[case(Value::from("0"), Some(false))]
#[case(Value::Int(0), Some(false))]
#[case(Value::from("no"), Some(false))]
#[case(Value::from("No"), Some(false))]
#[case(Value::from("NO"), Some(false))]
#[case(Value::from("off"), Some(false))]
#[case(Value::from("Off"), Some(false))]
#[case(Value::from("OFF"), Some(false))]
#[case(Value::from(""), Some(false))]
#[case(Value::Null, None)]
#[case(Value::from("null"), None)]
#[case(Value::from("something"), None)]
#[case(Value::from("foo"), None)]
#[case(Value::Int(1_234_567_890), None)]
#[case(Value::Int(-1_234_567_890), None)]
fn testDenormalizeBooleanTypeWithFilterBoolForTypeConvertingFormats(
    #[case] foo_value: Value,
    #[case] expected: Option<bool>,
) {
    // FILTER_BOOL must keep working for the formats that convert scalar types (xml and csv):
    // the result is expected to be identical to using FILTER_BOOL alone.
    for format in ["xml", "csv"] {
        assert_eq!(
            expected_bool(expected),
            bool_property(Some(format), foo_value.clone()),
            "{format}"
        );
    }
}

fn filter_bool_foo(class: &str, format: Option<&str>, foo_value: Value) -> Value {
    let dummy = typed()
        .denormalize_with(
            php_array!["foo" => foo_value],
            &local(class),
            format,
            &php_array![FILTER_BOOL => true],
        )
        .unwrap();
    declared::get(object(&dummy), "foo")
}

#[test]
fn testDenormalizeUnionTypeWithFilterBool() {
    for format in [None, Some("xml"), Some("csv")] {
        assert_eq!(
            Value::from("publish"),
            filter_bool_foo("UnionBoolPropertyDummy", format, "publish".into())
        );
        assert_eq!(
            Value::Bool(true),
            filter_bool_foo("UnionBoolPropertyDummy", format, "on".into())
        );
    }
}

#[test]
fn testDenormalizeUnionTypeWithFilterBoolKeepsEmptyArray() {
    for format in ["xml", "csv"] {
        assert_eq!(
            Value::Array(PhpArray::new()),
            filter_bool_foo("UnionArrayBoolPropertyDummy", Some(format), "".into())
        );
    }
}

#[test]
fn testDenormalizeUnionTypeWithFilterBoolKeepsBackedEnum() {
    let normalizer = typed();
    serializer(vec![Arc::new(BackedEnumNormalizer), normalizer.clone()]);
    let dummy = normalizer
        .denormalize_with(
            php_array!["foo" => "on"],
            &local("UnionEnumBoolPropertyDummy"),
            None,
            &php_array![FILTER_BOOL => true],
        )
        .unwrap();
    assert!(Object::ptr_eq(
        object(&enum_case("SwitchEnum", "On")),
        object(&declared::get(object(&dummy), "foo"))
    ));
}

fn int_float_foo(format: &str, foo_value: Value) -> Value {
    let dummy = typed()
        .denormalize_with(
            php_array!["foo" => foo_value],
            &local("UnionIntFloatPropertyDummy"),
            Some(format),
            &ctx(),
        )
        .unwrap();
    declared::get(object(&dummy), "foo")
}

#[test]
fn testXmlAndCsvIntegerStaysIntWhenUnionAcceptsInt() {
    for format in ["xml", "csv"] {
        assert_eq!(Value::Int(50), int_float_foo(format, "50".into()));
        assert_eq!(Value::Int(-50), int_float_foo(format, "-50".into()));
        assert_eq!(Value::Float(1.5), int_float_foo(format, "1.5".into()));
        assert_eq!(Value::Float(50.0), int_float_foo(format, "50.0".into()));
        assert_eq!(
            Value::Float(1.0E20),
            int_float_foo(format, "100000000000000000000".into())
        );
    }

    assert_eq!(Value::Int(50), int_float_foo("xml", Value::Int(50)));
    assert_eq!(Value::Float(1.5), int_float_foo("xml", Value::Float(1.5)));
}

#[test]
fn testXmlFloatIsNotTruncatedToInt() {
    let normalizer = typed();
    let dummy = normalizer
        .denormalize_with(
            php_array!["foo" => 50],
            &local("IntPropertyDummy"),
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(Value::Int(50), declared::get(object(&dummy), "foo"));

    expect_error(
        normalizer.denormalize_with(
            php_array!["foo" => 1.5],
            &local("IntPropertyDummy"),
            Some("xml"),
            &ctx(),
        ),
        "NotNormalizableValueException",
        Some(
            "The type of the \"foo\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\IntPropertyDummy\" must be one of \"int\" (\"float\" given).",
        ),
    );
}

/// `new class(...) extends AbstractObjectNormalizerDummy` at `line` whose
/// `isAllowedAttribute()` returns `true`, with `new Serializer([...$before,
/// $normalizer])` given to it.
fn allowing_dummy(line: u32, args: Args, before: Vec<Component>) -> Arc<TestNormalizer> {
    let normalizer = TestNormalizer::with_hooks(
        Kind::Collection,
        args,
        Hooks {
            class: Some(declared::anonymous(FILE, line)),
            ..Hooks::default()
        },
    );
    let mut normalizers = before;
    normalizers.push(normalizer.clone());
    serializer(normalizers);
    normalizer
}

/// `new PropertyInfoExtractor([], [new PhpStanExtractor(), new
/// ReflectionExtractor()])`.
fn phpstan_reflection_extractor() -> Arc<PropertyInfoExtractor> {
    Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpStanExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    ))
}

#[test]
fn testDenormalizeArrayObject() {
    let normalizer = allowing_dummy(
        2304,
        Args {
            property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
            ..Args::default()
        },
        vec![],
    );
    let class = local("DummyWithArrayObject");
    let actual = normalizer
        .denormalize(
            php_array!["foo" => php_array!["array" => php_array!["key" => "value"]]],
            &class,
        )
        .unwrap();
    assert_instance_of(&class, &actual);
    let foo_value = declared::get(object(&actual), "foo");
    assert_instance_of("ArrayObject", &foo_value);
    assert_eq!(
        1,
        object(&foo_value)
            .downcast_ref::<ArrayObject>()
            .unwrap()
            .storage()
            .len()
    );
}

#[test]
fn testDenormalizeList() {
    let denormalizer = collection_denormalizer(Type::list(Some(Type::int())).unwrap());
    let result = denormalizer
        .denormalize(
            php_array!["list" => php_array![1, 2, 3]],
            &local("ListCollection"),
        )
        .unwrap();
    let list = declared::get(object(&result), "list");
    let list = list.as_array().unwrap();
    assert!(list.is_list());
    assert_eq!(3, list.len());
}

#[rstest]
#[case::list_int(Type::list(Some(Type::int())).unwrap())]
#[case::nullable_list_int(Type::nullable(Type::list(Some(Type::int())).unwrap()).unwrap())]
fn testDenormalizeListWithArray(#[case] ty: Type) {
    let denormalizer = collection_denormalizer(ty);
    let mut data = PhpArray::new();
    data.insert(Key::Int(1), Value::Int(1));
    data.insert(Key::Int(4), Value::Int(2));
    data.insert("foo", Value::Int(3));

    let (result, deprecations) =
        collect(|| denormalizer.denormalize(php_array!["list" => data], &local("ListCollection")));

    assert_eq!(
        vec![
            "Since symfony/serializer 8.2: Denormalizing an array that is not a list into the \"list\" property of class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\ListCollection\" is deprecated."
        ],
        messages(&deprecations)
    );
    let list = declared::get(object(&result.unwrap()), "list");
    let list = list.as_array().unwrap();
    assert!(!list.is_list());
    assert_eq!(3, list.len());
}

#[test]
fn testTemplateTypeWhenAnObjectIsPassedToDenormalize() {
    let normalizer = allowing_dummy(
        2327,
        Args {
            class_metadata_factory: Some(attribute_factory()),
            property_type_extractor: Some(phpstan_reflection_extractor()),
            ..Args::default()
        },
        vec![],
    );
    let wrapper = local("DummyGenericsValueWrapper");
    let data = normalizer
        .denormalize(
            php_array!["value" => declared::value(&local("DummyGenericsValue"), &[])],
            &wrapper,
        )
        .unwrap();
    assert_instance_of(&wrapper, &data);
    let value = declared::get(object(&data), "value");
    assert_instance_of(&local("DummyGenericsValue"), &value);
    assert_eq!(Value::from("dummy"), declared::get(object(&value), "type"));
}

#[test]
fn testDenormalizeTemplateType() {
    let normalizer = allowing_dummy(
        2346,
        Args {
            class_metadata_factory: Some(attribute_factory()),
            property_type_extractor: Some(phpstan_reflection_extractor()),
            ..Args::default()
        },
        vec![Arc::new(ArrayDenormalizer::default())],
    );
    let wrapper = local("DummyGenericsValueWrapper");
    let data = normalizer
        .denormalize(
            php_array![
                "value" => php_array!["type" => "dummy"],
                "values" => php_array![php_array!["type" => "dummy"]],
            ],
            &wrapper,
        )
        .unwrap();
    assert_instance_of(&wrapper, &data);
    let data = object(&data);
    let value = declared::get(data, "value");
    assert_instance_of(&local("DummyGenericsValue"), &value);
    let values = declared::get(data, "values");
    let values = values.as_array().unwrap();
    for item in values.values() {
        assert_instance_of(&local("DummyGenericsValue"), item);
    }
    assert_eq!(1, values.len());
    assert_eq!(Value::from("dummy"), declared::get(object(&value), "type"));
    assert_eq!(
        Value::from("dummy"),
        declared::get(object(values.get(&Key::Int(0)).unwrap()), "type")
    );
}

/// `createGenericTypeSerializer()`.
fn generic_type_serializer() -> Arc<php2rs_rustfony_serializer::Serializer> {
    declared::declare();
    serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                class_metadata_factory: Some(attribute_factory()),
                property_type_extractor: Some(phpstan_reflection_extractor()),
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
    ])
}

/// `$serializer->denormalize($data, GenericDrawing::class)`.
fn drawing(data: PhpArray) -> Value {
    let class = local("GenericDrawing");
    let result = generic_type_serializer()
        .denormalize(data.into(), &class, None, &ctx())
        .unwrap();
    assert_instance_of(&class, &result);
    result
}

/// `$value->a->b[0]` for the path `a.b.0`.
fn at(value: &Value, path: &str) -> Value {
    path.split('.')
        .fold(value.clone(), |value, step| match &value {
            Value::Array(array) => {
                let key = Key::from_value(&step.into()).unwrap();
                array.get(&key).cloned().unwrap_or(Value::Null)
            }
            other => declared::get(object(other), step),
        })
}

#[track_caller]
fn assert_at(value: &Value, path: &str, expected: impl Into<Value>) {
    let actual = at(value, path);
    let expected = expected.into();
    assert!(actual.identical(&expected), "{path}: {actual:?}");
}

/// A `GenericCircle` with `$radius` at the path.
#[track_caller]
fn assert_circle(value: &Value, path: &str, radius: f64) {
    assert_instance_of(&local("GenericCircle"), &at(value, path));
    assert_at(value, &format!("{path}.radius"), radius);
}

#[test]
fn testDenormalizeGenericType() {
    let result = drawing(
        php_array!["box" => php_array!["item" => php_array!["kind" => "circle", "radius" => 2.0]]],
    );
    assert_instance_of(&local("GenericBox"), &at(&result, "box"));
    assert_instance_of(&local("GenericCircle"), &at(&result, "box.item"));
    assert_at(&result, "box.item.kind", "circle");
    assert_at(&result, "box.item.radius", 2.0);
}

#[test]
fn testDenormalizeGenericTypeWithUnboundedTemplate() {
    let result = drawing(
        php_array!["unboundedBox" => php_array!["item" => php_array!["kind" => "circle", "radius" => 2.0]]],
    );
    assert_circle(&result, "unboundedBox.item", 2.0);
}

#[test]
fn testDenormalizeGenericTypeInCollections() {
    let result = drawing(
        php_array!["box" => php_array!["items" => php_array![php_array!["kind" => "circle", "radius" => 1.0], php_array!["kind" => "circle", "radius" => 2.0]]],
"boxes" => php_array![php_array!["item" => php_array!["kind" => "circle", "radius" => 3.0]], php_array!["item" => php_array!["kind" => "circle", "radius" => 4.0]]],
"boxesByName" => php_array!["small" => php_array!["item" => php_array!["kind" => "circle", "radius" => 5.0]]]],
    );
    assert_eq!(2, at(&result, "box.items").as_array().unwrap().len());
    assert_circle(&result, "box.items.0", 1.0);
    assert_circle(&result, "box.items.1", 2.0);
    assert_eq!(2, at(&result, "boxes").as_array().unwrap().len());
    assert_instance_of(&local("GenericBox"), &at(&result, "boxes.0"));
    assert_instance_of(&local("GenericBox"), &at(&result, "boxes.1"));
    assert_instance_of(&local("GenericCircle"), &at(&result, "boxes.0.item"));
    assert_circle(&result, "boxes.1.item", 4.0);
    assert_instance_of(&local("GenericBox"), &at(&result, "boxesByName.small"));
    assert_circle(&result, "boxesByName.small.item", 5.0);
}

#[test]
fn testDenormalizeGenericTypeWithNullableTemplate() {
    let result = drawing(php_array![
    "box" => php_array!["optionalItem" => Value::Null],
    "nullableBox" => Value::Null,
    ]);
    assert_at(&result, "box.optionalItem", Value::Null);
    assert_at(&result, "nullableBox", Value::Null);

    let result = drawing(php_array![
    "box" => php_array!["optionalItem" => php_array!["kind" => "circle", "radius" => 1.0]],
    "nullableBox" => php_array!["item" => php_array!["kind" => "circle", "radius" => 2.0]],
    ]);
    assert_circle(&result, "box.optionalItem", 1.0);
    assert_instance_of(&local("GenericBox"), &at(&result, "nullableBox"));
    assert_circle(&result, "nullableBox.item", 2.0);
}

#[test]
fn testDenormalizeGenericTypeInUnionType() {
    let result = drawing(
        php_array!["unboundedBox" => php_array!["itemOrLabel" => php_array!["kind" => "circle", "radius" => 2.0]]],
    );
    assert_circle(&result, "unboundedBox.itemOrLabel", 2.0);
}

#[test]
fn testDenormalizeGenericTypeWithMixedVariableType() {
    let result = drawing(
        php_array!["mixedBox" => php_array!["item" => php_array!["kind" => "circle"], "itemOrLabel" => php_array!["kind" => "circle"]]],
    );
    assert_at(&result, "mixedBox.item", php_array!["kind" => "circle"]);
    assert_at(
        &result,
        "mixedBox.itemOrLabel",
        php_array!["kind" => "circle"],
    );
}

#[test]
fn testDenormalizeNestedGenericType() {
    let result = drawing(
        php_array!["nestedBox" => php_array!["item" => php_array!["item" => php_array!["kind" => "circle", "radius" => 2.0]]]],
    );
    assert_instance_of(&local("GenericUnboundedBox"), &at(&result, "nestedBox"));
    assert_instance_of(
        &local("GenericUnboundedBox"),
        &at(&result, "nestedBox.item"),
    );
    assert_circle(&result, "nestedBox.item.item", 2.0);
}

#[test]
fn testDenormalizeGenericTypeWithSeveralTemplates() {
    let result = drawing(
        php_array!["pair" => php_array!["first" => php_array!["kind" => "circle", "radius" => 1.0], "second" => php_array!["kind" => "square", "side" => 2.0]]],
    );
    assert_circle(&result, "pair.first", 1.0);
    assert_instance_of(&local("GenericSquare"), &at(&result, "pair.second"));
    assert_at(&result, "pair.second.side", 2.0);
}

#[test]
fn testDenormalizeGenericTypeKeepsTemplatesWithoutVariableType() {
    let result = drawing(
        php_array!["partialPair" => php_array!["first" => php_array!["kind" => "circle", "radius" => 1.0], "second" => php_array!["kind" => "square", "side" => 2.0]]],
    );
    assert_instance_of(&local("GenericCircle"), &at(&result, "partialPair.first"));
    // "V" has no variable type, so it falls back to its bound, which is "mixed"
    assert_at(
        &result,
        "partialPair.second",
        php_array!["kind" => "square", "side" => 2.0],
    );
}

#[test]
fn testDenormalizeGenericTypeInConstructor() {
    let result = drawing(
        php_array!["constructedBox" => php_array!["item" => php_array!["kind" => "circle", "radius" => 2.0], "label" => "round"]],
    );
    assert_instance_of(
        &local("GenericBoxWithConstructor"),
        &at(&result, "constructedBox"),
    );
    assert_circle(&result, "constructedBox.item", 2.0);
    assert_at(&result, "constructedBox.label", "round");
}

#[test]
fn testDenormalizeGenericTypeWithDiscriminatorMap() {
    let result = drawing(
        php_array!["mappedBox" => php_array!["type" => "gift", "item" => php_array!["kind" => "circle", "radius" => 2.0], "wrapping" => php_array!["kind" => "circle"]]],
    );
    assert_instance_of(&local("GenericGiftBox"), &at(&result, "mappedBox"));
    assert_circle(&result, "mappedBox.item", 2.0);
    // the variable type is given for "T" of the declared class, while "U" belongs to the mapped one
    assert_at(
        &result,
        "mappedBox.wrapping",
        php_array!["kind" => "circle"],
    );
}

#[test]
fn testDenormalizeGenericTypeWithDiscriminatorMapToGenericClass() {
    let result = drawing(
        php_array!["mappedBox" => php_array!["type" => "bag", "item" => php_array!["kind" => "circle", "radius" => 1.0], "spares" => php_array![php_array!["kind" => "circle", "radius" => 2.0]]]],
    );
    assert_instance_of(&local("GenericGiftBag"), &at(&result, "mappedBox"));
    assert_instance_of(&local("GenericCircle"), &at(&result, "mappedBox.item"));
    assert_eq!(1, at(&result, "mappedBox.spares").as_array().unwrap().len());
    assert_circle(&result, "mappedBox.spares.0", 2.0);
}

#[test]
fn testDenormalizeGenericTypeWithDiscriminatorMapToSeveralClasses() {
    let result = drawing(php_array!["mappedBoxes" => php_array![
    php_array!["type" => "gift", "item" => php_array!["kind" => "circle", "radius" => 1.0]],
    php_array!["type" => "bag", "item" => php_array!["kind" => "circle", "radius" => 2.0], "spares" => php_array![php_array!["kind" => "circle", "radius" => 3.0]]],
    ]]);
    assert_instance_of(&local("GenericGiftBox"), &at(&result, "mappedBoxes.0"));
    assert_instance_of(&local("GenericCircle"), &at(&result, "mappedBoxes.0.item"));
    assert_instance_of(&local("GenericGiftBag"), &at(&result, "mappedBoxes.1"));
    assert_instance_of(&local("GenericCircle"), &at(&result, "mappedBoxes.1.item"));
    assert_eq!(
        1,
        at(&result, "mappedBoxes.1.spares")
            .as_array()
            .unwrap()
            .len()
    );
    assert_circle(&result, "mappedBoxes.1.spares.0", 3.0);
}

#[test]
fn testDenormalizeGenericTypeOfParentClasses() {
    let result = drawing(
        php_array!["envelope" => php_array!["extra" => 1, "data" => php_array!["kind" => "circle", "radius" => 2.0]],
"deepEnvelope" => php_array!["extra" => 3, "data" => php_array!["kind" => "circle", "radius" => 4.0]]],
    );
    assert_at(&result, "envelope.extra", 1);
    assert_circle(&result, "envelope.data", 2.0);
    assert_at(&result, "deepEnvelope.extra", 3);
    assert_circle(&result, "deepEnvelope.data", 4.0);
}

#[test]
fn testDenormalizeGenericTypeOfParentClassesOfNonGenericClass() {
    let envelope = generic_type_serializer()
        .denormalize(
            php_array!["data" => php_array!["kind" => "circle", "radius" => 2.0]].into(),
            &local("GenericCircleEnvelope"),
            None,
            &ctx(),
        )
        .unwrap();
    assert_circle(&envelope, "data", 2.0);

    let result = drawing(
        php_array!["circleEnvelopes" => php_array![php_array!["data" => php_array!["kind" => "circle", "radius" => 3.0]]]],
    );
    assert_circle(&result, "circleEnvelopes.0.data", 3.0);
}

#[test]
fn testDenormalizeGenericTypeOfParentClassesWithoutExtendsTag() {
    let result = drawing(
        php_array!["sameNameEnvelope" => php_array!["data" => php_array!["kind" => "circle", "radius" => 2.0]]],
    );
    assert_circle(&result, "sameNameEnvelope.data", 2.0);
}

#[test]
fn testDenormalizeGenericTypeOfParentAccessors() {
    let result = drawing(
        php_array!["accessorEnvelope" => php_array!["extra" => 1, "data" => php_array!["kind" => "circle", "radius" => 2.0]]],
    );
    assert_at(&result, "accessorEnvelope.extra", 1);
    let data = get(&at(&result, "accessorEnvelope"), "getData");
    assert_instance_of(&local("GenericCircle"), &data);
    assert_at(&data, "radius", 2.0);
}

#[test]
fn testDenormalizeGenericTypeOfParentConstructor() {
    let result = drawing(
        php_array!["constructedEnvelope" => php_array!["extra" => 1, "data" => php_array!["kind" => "circle", "radius" => 2.0]]],
    );
    assert_at(&result, "constructedEnvelope.extra", 1);
    assert_circle(&result, "constructedEnvelope.data", 2.0);
}

#[test]
fn testDenormalizeGenericTypeWithDiscriminatorMapOnInterface() {
    let result = drawing(
        php_array!["shapeHolder" => php_array!["type" => "holder", "shape" => php_array!["kind" => "circle", "radius" => 2.0]]],
    );
    assert_instance_of(&local("GenericShapeHolder"), &at(&result, "shapeHolder"));
    assert_circle(&result, "shapeHolder.shape", 2.0);
}

#[test]
fn testDenormalizeGenericTypeWithDiscriminatorMapOnInterfaceWithoutImplementsTag() {
    let result = drawing(
        php_array!["shapeHolder" => php_array!["type" => "untagged", "shape" => php_array!["kind" => "circle", "radius" => 2.0]],
"otherShapeHolder" => php_array!["type" => "untagged_child", "shape" => php_array!["kind" => "circle", "radius" => 3.0]]],
    );
    assert_instance_of(
        &local("GenericUntaggedShapeHolder"),
        &at(&result, "shapeHolder"),
    );
    assert_circle(&result, "shapeHolder.shape", 2.0);
    assert_instance_of(
        &local("GenericUntaggedChildShapeHolder"),
        &at(&result, "otherShapeHolder"),
    );
    assert_circle(&result, "otherShapeHolder.shape", 3.0);
}

#[test]
fn testDenormalizeGenericTypeOfTraitProperties() {
    let result = drawing(
        php_array!["traitUser" => php_array!["extra" => 1, "item" => php_array!["kind" => "circle", "radius" => 2.0]]],
    );
    assert_at(&result, "traitUser.extra", 1);
    assert_circle(&result, "traitUser.item", 2.0);
}

#[test]
fn testDenormalizeGenericTypeDoesNotLeakToNestedObjects() {
    let result = drawing(
        php_array!["box" => php_array!["inner" => php_array!["item" => php_array!["kind" => "circle", "radius" => 2.0]]]],
    );
    assert_instance_of(&local("GenericUnboundedBox"), &at(&result, "box.inner"));
    // the inner box is not declared as a generic type, so its template keeps its "mixed" bound
    assert_at(
        &result,
        "box.inner.item",
        php_array!["kind" => "circle", "radius" => 2.0],
    );
}

#[test]
fn testDenormalizeGenericTypeWithoutVariableTypesFallsBackToBound() {
    expect_error(
generic_type_serializer().denormalize(
php_array!["plainBox" => php_array!["item" => php_array!["kind" => "circle", "radius" => 2.0]]].into(),
&local("GenericDrawing"), None, &ctx()),
"NotNormalizableValueException",
Some(&format!("Failed to create object because the class \"{}\" is not instantiable.", local("GenericShape"))),
);
}

/// `new Serializer([new ObjectNormalizer(propertyAccessor:
/// PropertyAccess::createPropertyAccessor())])`.
fn property_access_serializer() -> Arc<php2rs_rustfony_serializer::Serializer> {
    declared::declare();
    serializer(vec![Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap(),
    )])
}

fn current_type(error: &Error) -> Option<&str> {
    error.not_normalizable_value()?.current_type.as_deref()
}

#[test]
fn testNotNormalizableValueExceptionCurrentTypeUsesAttributeValue() {
    let serializer = property_access_serializer();
    let error = expect_error(
        serializer.denormalize(
            php_array!["field" => php_array!["value"]].into(),
            &local("DummyBoolField"),
            None,
            &ctx(),
        ),
        "NotNormalizableValueException",
        Some("bool"),
    );
    assert_eq!(Some("array"), current_type(&error));
}

#[test]
fn testNotNormalizableValueExceptionCurrentTypeUsesSetterValueAfterCallbacks() {
    let serializer = property_access_serializer();
    let callback = php2rs_rustfony_serializer::php::Callback::object(|_| Ok(Value::Null));
    let error = expect_error(
        serializer.denormalize(
            php_array!["field" => "123"].into(),
            &local("DummyIntField"),
            None,
            &php_array![CALLBACKS => php_array!["field" => callback]],
        ),
        "NotNormalizableValueException",
        None,
    );
    assert_eq!(Some("null"), current_type(&error));
}

fn reflection_allowing_dummy(line: u32) -> Arc<TestNormalizer> {
    allowing_dummy(
        line,
        Args {
            class_metadata_factory: Some(attribute_factory()),
            property_type_extractor: Some(reflection_info_extractor()),
            ..Args::default()
        },
        vec![],
    )
}

/// `$normalizer->normalize($object, null, ['groups' => $groups])` and
/// back through `denormalize()`.
fn normalize_groups(normalizer: &ObjectNormalizer, object: &Object, group: &str) -> Value {
    normalizer
        .normalize(
            &Value::Object(object.clone()),
            None,
            &php_array!["groups" => php_array![group]],
        )
        .unwrap()
}

fn denormalize_groups(
    normalizer: &ObjectNormalizer,
    data: Value,
    class: &str,
    group: &str,
) -> Value {
    normalizer
        .denormalize(
            data,
            class,
            None,
            &php_array!["groups" => php_array![group]],
        )
        .unwrap()
}

/// `new SerializedPathPerGroupDummy()` with `$eleven = 'ELEVEN'`.
fn eleven() -> Object {
    let object = declared::new(&fixture("Attributes\\SerializedPathPerGroupDummy"), &[]);
    engine::write_property(&object, "eleven", "ELEVEN".into()).unwrap();
    object
}

#[test]
fn testSerializedPathPerGroupIsUsedWhenNormalizing() {
    let normalizer = metadata_object_normalizer();
    let object = eleven();
    assert_eq!(
        Value::from(php_array!["six" => php_array!["five" => "ELEVEN"]]),
        normalize_groups(&normalizer, &object, "a")
    );
    assert_eq!(
        Value::from(php_array!["five" => php_array!["six" => "ELEVEN"]]),
        normalize_groups(&normalizer, &object, "b")
    );
}

#[test]
fn testSerializedPathPerGroupIsUsedWhenDenormalizing() {
    let normalizer = metadata_object_normalizer();
    let class = fixture("Attributes\\SerializedPathPerGroupDummy");
    for (data, group) in [
        (php_array!["six" => php_array!["five" => "ELEVEN"]], "a"),
        (php_array!["five" => php_array!["six" => "ELEVEN"]], "b"),
    ] {
        let result = denormalize_groups(&normalizer, data.into(), &class, group);
        assert_eq!(
            Value::from("ELEVEN"),
            declared::get(object(&result), "eleven")
        );
    }
}

#[test]
fn testSerializedPathPerGroupRoundTrips() {
    let normalizer = metadata_object_normalizer();
    let class = fixture("Attributes\\SerializedPathPerGroupDummy");
    let dummy = eleven();
    for group in ["a", "b"] {
        let data = normalize_groups(&normalizer, &dummy, group);
        let result = denormalize_groups(&normalizer, data, &class, group);
        assert_eq!(
            Value::from("ELEVEN"),
            declared::get(object(&result), "eleven")
        );
    }
}

#[test]
fn testSerializedPerGroupIgnoresTheGroupsOfPerAttributeContexts() {
    let normalizer = metadata_object_normalizer();
    let class = fixture("Attributes\\SerializedPerGroupWithContextDummy");
    let dummy = declared::new(&class, &[]);
    engine::write_property(&dummy, "name", "NAME".into()).unwrap();
    engine::write_property(&dummy, "path", "PATH".into()).unwrap();

    let data = normalize_groups(&normalizer, &dummy, "a");

    let expected = Value::from(php_array!["inA" => "NAME", "in" => php_array!["a" => "PATH"]]);
    assert!(data.identical(&expected), "{data:?}");

    let result = denormalize_groups(&normalizer, data, &class, "a");

    assert_eq!(Value::from("NAME"), declared::get(object(&result), "name"));
    assert_eq!(Value::from("PATH"), declared::get(object(&result), "path"));
}

#[test]
fn testDenormalizeIntersectionTypes() {
    let normalizer = reflection_allowing_dummy(2402);
    let class = local("DummyWithIntersectionTypes");
    let both = declared::value(&local("DummyImplementingBothInterfaces"), &[]);

    let result = normalizer
        .denormalize(
            php_array![
                "intersection" => both.clone(),
                "nullable" => both.clone(),
                "value" => both.clone(),
            ],
            &class,
        )
        .unwrap();
    for name in ["intersection", "nullable", "value"] {
        assert!(Object::ptr_eq(
            object(&both),
            object(&declared::get(object(&result), name))
        ));
    }

    let result = normalizer
        .denormalize(
            php_array!["nullable" => Value::Null, "value" => "hello"],
            &class,
        )
        .unwrap();
    assert_eq!(Value::Null, declared::get(object(&result), "nullable"));
    assert_eq!(
        Value::from("hello"),
        declared::get(object(&result), "value")
    );

    expect_error(
        normalizer.denormalize(
            php_array!["intersection" => php_array!["foo" => "bar"]],
            &class,
        ),
        "NotNormalizableValueException",
        Some(&format!(
            "The type of the \"intersection\" attribute for class \"{class}\" must be one of \"{}&{}\" (\"array\" given).",
            local("DummyDnfInterfaceA"),
            local("DummyDnfInterfaceB")
        )),
    );
}

#[test]
fn testDenormalizeIntersectionTypesCollectsErrors() {
    let normalizer = reflection_allowing_dummy(2430);
    let serializer = serializer(vec![normalizer]);
    let class = local("DummyWithIntersectionTypes");
    let intersection = format!(
        "{}&{}",
        local("DummyDnfInterfaceA"),
        local("DummyDnfInterfaceB")
    );

    let error = serializer
        .denormalize(
            php_array![
                "intersection" => PhpArray::new(),
                "nullable" => PhpArray::new(),
                "value" => PhpArray::new(),
            ]
            .into(),
            &class,
            None,
            &php_array![COLLECT_DENORMALIZATION_ERRORS => true],
        )
        .expect_err("A PartialDenormalizationException should have been thrown.");
    let partial = error.partial().expect("a PartialDenormalizationException");
    let actual: Vec<(Option<String>, Option<Vec<String>>, String)> = partial
        .not_normalizable_errors
        .iter()
        .map(|e| {
            let details = e.not_normalizable_value();
            (
                e.get_path().map(str::to_owned),
                details.and_then(|d| d.expected_types.clone()),
                e.get_message().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        vec![
            (
                Some("intersection".to_owned()),
                Some(vec![intersection.clone()]),
                format!(
                    "The type of the \"intersection\" attribute for class \"{class}\" must be one of \"{intersection}\" (\"array\" given)."
                ),
            ),
            (
                Some("nullable".to_owned()),
                Some(vec![intersection.clone(), "null".to_owned()]),
                format!(
                    "The type of the \"nullable\" attribute for class \"{class}\" must be one of \"{intersection}\", \"null\" (\"array\" given)."
                ),
            ),
            (
                Some("value".to_owned()),
                Some(vec![intersection.clone(), "string".to_owned()]),
                format!(
                    "The type of the \"value\" attribute for class \"{class}\" must be one of \"{intersection}\", \"string\" (\"array\" given)."
                ),
            ),
        ],
        actual
    );
}

#[test]
fn testDenormalizeUnionBoundTemplateType() {
    let normalizer = allowing_dummy(
        2455,
        Args {
            class_metadata_factory: Some(attribute_factory()),
            property_type_extractor: Some(phpstan_reflection_extractor()),
            ..Args::default()
        },
        vec![],
    );
    let class = local("DummyWithUnionBoundTemplate");

    let result = normalizer
        .denormalize(
            php_array!["value" => 42, "nullableValue" => Value::Null],
            &class,
        )
        .unwrap();
    assert_eq!(Value::Int(42), declared::get(object(&result), "value"));
    assert_eq!(Value::Null, declared::get(object(&result), "nullableValue"));

    let result = normalizer
        .denormalize(
            php_array!["value" => "hello", "nullableValue" => "world"],
            &class,
        )
        .unwrap();
    assert_eq!(
        Value::from("hello"),
        declared::get(object(&result), "value")
    );
    assert_eq!(
        Value::from("world"),
        declared::get(object(&result), "nullableValue")
    );

    let result = normalizer
        .denormalize_with(
            php_array!["value" => "abc", "nullableValue" => "42"],
            &class,
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert_eq!(Value::from("abc"), declared::get(object(&result), "value"));
    assert_eq!(
        Value::Int(42),
        declared::get(object(&result), "nullableValue")
    );

    expect_error(
        normalizer.denormalize(php_array!["value" => php_array!["invalid"]], &class),
        "NotNormalizableValueException",
        None,
    );
}

// --- provideDiscriminatorAwareNormalizers / provideNormalizersWithObjectClassResolver ---

/// The normalizer of a provider case.
#[derive(Clone, Copy, Debug)]
enum Provided {
    Object,
    Property,
    GetSetMethod,
}

/// `$objectClassResolver` of `provideNormalizersWithObjectClassResolver()`.
fn object_class_resolver() -> Value {
    php2rs_rustfony_serializer::php::Callback::object(|args| {
        let object = args[0].as_object().expect("an object");
        Ok(Value::from(
            if object.instance_of(&local("RestrictedDiscriminatorChildWithWritableRole")) {
                local("RestrictedDiscriminatorChild")
            } else if object.instance_of(&local("OpenDiscriminatorChild")) {
                "stdClass".to_owned()
            } else {
                object.class().to_owned()
            },
        ))
    })
}

/// The provider's normalizer, with the object class resolver or not.
fn provided(which: Provided, object_class_resolver: Option<Value>) -> Component {
    declared::declare();
    let factory = attribute_factory();
    let discriminator: Arc<dyn ClassDiscriminatorResolverInterface> =
        Arc::new(ClassDiscriminatorFromClassMetadata::new(factory.clone()));
    let extractor = phpdoc_reflection_extractor();
    match which {
        Provided::Object => Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                class_metadata_factory: Some(factory),
                property_type_extractor: Some(extractor),
                class_discriminator_resolver: Some(discriminator),
                object_class_resolver,
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
        Provided::Property => Arc::new(
            PropertyNormalizer::new(PropertyNormalizerArgs {
                class_metadata_factory: Some(factory),
                property_type_extractor: Some(extractor),
                class_discriminator_resolver: Some(discriminator),
                object_class_resolver,
                ..PropertyNormalizerArgs::default()
            })
            .unwrap(),
        ),
        Provided::GetSetMethod => Arc::new(
            GetSetMethodNormalizer::new(GetSetMethodNormalizerArgs {
                class_metadata_factory: Some(factory),
                property_type_extractor: Some(extractor),
                class_discriminator_resolver: Some(discriminator),
                object_class_resolver,
                ..GetSetMethodNormalizerArgs::default()
            })
            .unwrap(),
        ),
    }
}

fn denorm_with(
    normalizer: &Component,
    data: PhpArray,
    ty: &str,
    context: &Context,
) -> Result<Value> {
    crate::normalizer::support::denormalize(normalizer, data, ty, None, context)
}

fn get(object: &Value, method: &str) -> Value {
    declared::call(object.as_object().unwrap(), method, &[])
}

fn is_instance(object: &Value, class: &str) -> bool {
    object.as_object().is_some_and(|o| o.instance_of(class))
}

fn same(expected: &Object, actual: &Value) -> bool {
    actual
        .as_object()
        .is_some_and(|o| Object::ptr_eq(o, expected))
}

#[rstest]
fn testDenormalizeDiscriminatorMapRespectsIgnoreOnTheMappedClass(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let data = php_array!["type" => "restricted", "name" => "foo", "verified" => true, "secret" => "leaked"];

    let object = denorm_with(
        &normalizer,
        data.clone(),
        &local("RestrictedDiscriminatorBase"),
        &ctx(),
    )
    .unwrap();

    assert!(is_instance(&object, &local("RestrictedDiscriminatorChild")));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
    assert_eq!(Value::Bool(false), get(&object, "getVerified"));
    assert_eq!(Value::from("default"), get(&object, "getSecret"));

    let error = expect_error(
        denorm_with(
            &normalizer,
            data,
            &local("RestrictedDiscriminatorBase"),
            &php_array!["allow_extra_attributes" => false],
        ),
        "ExtraAttributesException",
        None,
    );
    let mut extra = error.get_extra_attributes().unwrap().to_vec();
    extra.sort();
    assert_eq!(vec!["secret".to_owned(), "verified".to_owned()], extra);
}

#[rstest]
fn testDenormalizeDiscriminatorMapRespectsGroupsOfTheMappedClass(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let context = php_array!["groups" => php_array!["write"]];

    let restricted = denorm_with(
        &normalizer,
        php_array!["type" => "restricted", "name" => "foo", "role" => "admin"],
        &local("RestrictedDiscriminatorBase"),
        &context,
    )
    .unwrap();

    assert!(is_instance(
        &restricted,
        &local("RestrictedDiscriminatorChild")
    ));
    assert_eq!(Value::from("foo"), get(&restricted, "getName"));
    assert_eq!(Value::from("user"), get(&restricted, "getRole"));

    let open = denorm_with(
        &normalizer,
        php_array!["type" => "open", "name" => "foo", "role" => "admin"],
        &local("RestrictedDiscriminatorBase"),
        &context,
    )
    .unwrap();

    assert!(is_instance(&open, &local("OpenDiscriminatorChild")));
    assert_eq!(Value::from("admin"), get(&open, "getRole"));
}

#[rstest]
fn testDenormalizeObjectToPopulateRespectsIgnoreOnItsClass(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let child = declared::new(&local("RestrictedDiscriminatorChild"), &[]);
    let object = denorm_with(
        &normalizer,
        php_array!["name" => "foo", "verified" => true],
        &local("RestrictedDiscriminatorBase"),
        &php_array![OBJECT_TO_POPULATE => Value::Object(child.clone())],
    )
    .unwrap();

    assert!(same(&child, &object));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
    assert_eq!(Value::Bool(false), get(&object, "getVerified"));

    let child = declared::new(&local("UnmappedChildWithIgnoredAttribute"), &[]);
    let object = denorm_with(
        &normalizer,
        php_array!["verified" => true],
        &local("UnmappedParent"),
        &php_array![OBJECT_TO_POPULATE => Value::Object(child.clone())],
    )
    .unwrap();

    assert!(same(&child, &object));
    assert_eq!(Value::Bool(false), get(&object, "getVerified"));
}

#[rstest]
fn testDenormalizeNestedDiscriminatorMapRespectsIgnoreOnTheMappedClass(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let data = php_array!["type" => "middle", "nested_type" => "leaf", "name" => "foo", "verified" => true];

    let object = denorm_with(
        &normalizer,
        data,
        &local("NestedRestrictedDiscriminatorBase"),
        &ctx(),
    )
    .unwrap();

    assert!(is_instance(
        &object,
        &local("NestedRestrictedDiscriminatorLeaf")
    ));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
    assert_eq!(Value::Bool(false), get(&object, "getVerified"));

    let object = denorm_with(
        &normalizer,
        php_array!["type" => "middle", "nested_type" => "leaf", "name" => "foo"],
        &local("NestedRestrictedDiscriminatorBase"),
        &php_array!["allow_extra_attributes" => false],
    )
    .unwrap();

    assert!(is_instance(
        &object,
        &local("NestedRestrictedDiscriminatorLeaf")
    ));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
}

#[rstest]
fn testDenormalizeConcreteDiscriminatorMapRootIgnoresAttributesOfOtherMappedClasses(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let root = denorm_with(
        &normalizer,
        php_array!["type" => "root", "role" => "admin"],
        &local("ConcreteRestrictedDiscriminatorRoot"),
        &ctx(),
    )
    .unwrap();

    assert!(is_instance(
        &root,
        &local("ConcreteRestrictedDiscriminatorRoot")
    ));
    assert_eq!(Value::from("user"), get(&root, "getRole"));

    let other = denorm_with(
        &normalizer,
        php_array!["type" => "other", "role" => "admin"],
        &local("ConcreteRestrictedDiscriminatorRoot"),
        &ctx(),
    )
    .unwrap();

    assert!(is_instance(
        &other,
        &local("ConcreteRestrictedDiscriminatorOther")
    ));
    assert_eq!(Value::from("admin"), get(&other, "getRole"));
}

#[rstest]
fn testDenormalizeDeepObjectToPopulateRespectsIgnoreOnItsClass(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    serializer(vec![normalizer.clone()]);
    let holder = declared::new(&local("RestrictedDiscriminatorHolder"), &[]);
    let child = declared::new(&local("RestrictedDiscriminatorChild"), &[]);
    declared::call(&holder, "setNotification", &[Value::Object(child.clone())]);

    denorm_with(
        &normalizer,
        php_array!["notification" => php_array!["name" => "foo", "verified" => true]],
        &local("RestrictedDiscriminatorHolder"),
        &php_array![
            OBJECT_TO_POPULATE => Value::Object(holder.clone()),
            DEEP_OBJECT_TO_POPULATE => true,
        ],
    )
    .unwrap();

    assert!(same(
        &child,
        &declared::call(&holder, "getNotification", &[])
    ));
    assert_eq!(Value::from("foo"), declared::call(&child, "getName", &[]));
    assert_eq!(
        Value::Bool(false),
        declared::call(&child, "getVerified", &[])
    );
}

/// `return $this->__isInitialized__;`
fn proxy_is_initialized(
    this: &declared::This<'_>,
    _: &[Value],
) -> std::result::Result<Value, php2rs_compatibility_tools::value::Thrown> {
    this.get("__isInitialized__")
}

/// `new class extends RestrictedDiscriminatorChild implements Proxy` at
/// line 916.
fn restricted_child_proxy() -> String {
    let name = declared::anonymous(FILE, 916);
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let parent =
            php2rs_rustfony_serializer::php::class_info(&local("RestrictedDiscriminatorChild"))
                .expect("RestrictedDiscriminatorChild");
        let public = |property: &str, default: Value| {
            declared::declared_property(&name, property, Visibility::Public, None)
                .default_value(default)
        };
        let info = ClassInfo::new(&name)
            .property(public("__initializer__", Value::Null))
            .property(public("__cloner__", Value::Null))
            .property(public("__isInitialized__", Value::Bool(false)))
            .method(declared::signature(&name, "__load(): void"))
            .method(declared::signature(&name, "__isInitialized(): bool"))
            .extends(&parent)
            .implements("Doctrine\\Persistence\\Proxy");
        declared::define(
            info,
            &[("__isInitialized", proxy_is_initialized)],
            ClassAttributes::default(),
        );
    }
    name
}

#[rstest]
fn testDenormalizeObjectToPopulateIgnoresThePropertiesOfDoctrineProxies(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let proxy = declared::new(&restricted_child_proxy(), &[]);

    let object = denorm_with(
        &normalizer,
        php_array![
            "name" => "foo",
            "__initializer__" => "bar",
            "__cloner__" => "bar",
            "__isInitialized__" => true,
        ],
        &local("RestrictedDiscriminatorBase"),
        &php_array![OBJECT_TO_POPULATE => Value::Object(proxy.clone())],
    )
    .unwrap();

    assert!(same(&proxy, &object));
    assert_eq!(Value::from("foo"), declared::call(&proxy, "getName", &[]));
    assert_eq!(Value::Null, declared::get(&proxy, "__initializer__"));
    assert_eq!(Value::Null, declared::get(&proxy, "__cloner__"));
    assert_eq!(
        Value::Bool(false),
        declared::get(&proxy, "__isInitialized__")
    );
}

#[rstest]
fn testDenormalizeObjectToPopulateComputesTheAllowedAttributesForTheResolvedClass(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, Some(object_class_resolver()));
    let child = declared::new(&local("RestrictedDiscriminatorChildWithWritableRole"), &[]);
    let object = denorm_with(
        &normalizer,
        php_array!["name" => "foo", "role" => "admin"],
        &local("RestrictedDiscriminatorBase"),
        &php_array![
            "groups" => php_array!["write"],
            OBJECT_TO_POPULATE => Value::Object(child.clone()),
        ],
    )
    .unwrap();

    assert!(same(&child, &object));
    assert_eq!(Value::from("foo"), declared::call(&child, "getName", &[]));
    assert_eq!(Value::from("user"), declared::call(&child, "getRole", &[]));
}

#[rstest]
fn testDenormalizeObjectToPopulateIgnoresAResolvedClassItIsNotAnInstanceOf(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, Some(object_class_resolver()));
    let child = declared::new(&local("OpenDiscriminatorChild"), &[]);
    let object = denorm_with(
        &normalizer,
        php_array!["name" => "foo"],
        &local("RestrictedDiscriminatorBase"),
        &php_array![OBJECT_TO_POPULATE => Value::Object(child.clone())],
    )
    .unwrap();

    assert!(same(&child, &object));
}

#[rstest]
fn testDenormalizeNestedDiscriminatorMapPassesTheTypePropertiesToTheConstructor(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let data = php_array!["type" => "middle", "nested_type" => "leaf", "name" => "foo"];

    let object = denorm_with(
        &normalizer,
        data.clone(),
        &local("NestedConstructorDiscriminatorBase"),
        &php_array!["groups" => php_array!["write"]],
    )
    .unwrap();

    assert!(is_instance(
        &object,
        &local("NestedConstructorDiscriminatorLeaf")
    ));
    assert_eq!(Value::from("middle"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));

    let object = denorm_with(
        &normalizer,
        data,
        &local("NestedConstructorDiscriminatorBase"),
        &php_array!["allow_extra_attributes" => false],
    )
    .unwrap();

    assert_eq!(Value::from("middle"), get(&object, "getType"));
}

#[rstest]
fn testDenormalizeIntoAMappedClassIgnoresTheTypePropertiesOfOuterMaps(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let object = denorm_with(
        &normalizer,
        php_array!["type" => "client", "name" => "foo"],
        &local("NestedRestrictedDiscriminatorLeafWithIgnoredType"),
        &ctx(),
    )
    .unwrap();

    assert_eq!(Value::from("server"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
}

#[rstest]
fn testDenormalizeDiscriminatorMapDoesNotWriteAnIgnoredTypeProperty(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let object = denorm_with(
        &normalizer,
        php_array!["type" => "middle", "nested_type" => "leaf_with_ignored_type", "name" => "foo"],
        &local("NestedRestrictedDiscriminatorBase"),
        &ctx(),
    )
    .unwrap();

    assert!(is_instance(
        &object,
        &local("NestedRestrictedDiscriminatorLeafWithIgnoredType")
    ));
    assert_eq!(Value::from("server"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));

    let leaf = declared::new(
        &local("NestedRestrictedDiscriminatorLeafWithIgnoredType"),
        &[],
    );
    let object = denorm_with(
        &normalizer,
        php_array!["type" => "client", "name" => "foo"],
        &local("NestedRestrictedDiscriminatorBase"),
        &php_array![OBJECT_TO_POPULATE => Value::Object(leaf.clone())],
    )
    .unwrap();

    assert!(same(&leaf, &object));
    assert_eq!(Value::from("server"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
}

#[rstest]
fn testDenormalizeDiscriminatorMapDoesNotWriteATypePropertyOfOtherGroups(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let data = php_array!["type" => "admin_type", "name" => "foo"];
    let context = php_array!["groups" => php_array!["write"], "allow_extra_attributes" => false];

    let object = denorm_with(
        &normalizer,
        data.clone(),
        &local("RestrictedDiscriminatorBase"),
        &context,
    )
    .unwrap();

    assert!(is_instance(&object, &local("AdminTypeDiscriminatorChild")));
    assert_eq!(Value::from("server"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));

    let admin = plus(
        php_array!["groups" => php_array!["write", "admin"]],
        &context,
    );
    let object = denorm_with(
        &normalizer,
        data,
        &local("RestrictedDiscriminatorBase"),
        &admin,
    )
    .unwrap();

    assert_eq!(Value::from("admin_type"), get(&object, "getType"));
}

/// `$first + $second` of two arrays.
fn plus(mut first: PhpArray, second: &PhpArray) -> PhpArray {
    for (key, value) in second.iter() {
        if !first.contains_key(key) {
            first.insert(key.clone(), value.clone());
        }
    }
    first
}

#[rstest]
fn testDenormalizeDiscriminatorMapDoesNotWriteATypePropertyOfIgnoredGroups(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let base = local("RestrictedDiscriminatorBase");
    let data = php_array!["type" => "admin_type", "name" => "foo"];
    let context = php_array![
        "ignored_groups" => php_array!["admin"],
        "allow_extra_attributes" => false,
    ];

    let object = denorm_with(&normalizer, data.clone(), &base, &context).unwrap();
    assert!(is_instance(&object, &local("AdminTypeDiscriminatorChild")));
    assert_eq!(Value::from("server"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));

    let groups = php_array!["groups" => php_array!["write", "admin"]];
    let object = denorm_with(&normalizer, data.clone(), &base, &plus(groups, &context)).unwrap();
    assert_eq!(Value::from("server"), get(&object, "getType"));

    let object = denorm_with(
        &normalizer,
        php_array!["type" => "client", "name" => "foo"],
        &local("AdminTypeDiscriminatorChild"),
        &context,
    )
    .unwrap();
    assert_eq!(Value::from("server"), get(&object, "getType"));

    let other = php_array!["ignored_groups" => php_array!["other"]];
    let object = denorm_with(&normalizer, data, &base, &plus(other, &context)).unwrap();
    assert_eq!(Value::from("admin_type"), get(&object, "getType"));
}

#[rstest]
fn testDenormalizeDiscriminatorMapDoesNotWriteAnUngroupedTypePropertyOfIgnoredDefaultGroups(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let base = local("RestrictedDiscriminatorBase");
    let data = php_array!["type" => "ungrouped_type", "name" => "foo"];
    let context = php_array!["enable_default_groups" => true, "allow_extra_attributes" => false];

    for ignored_group in ["Default", "UngroupedTypeDiscriminatorChild"] {
        let ignored = php_array!["ignored_groups" => php_array![ignored_group]];
        let object =
            denorm_with(&normalizer, data.clone(), &base, &plus(ignored, &context)).unwrap();
        assert!(is_instance(
            &object,
            &local("UngroupedTypeDiscriminatorChild")
        ));
        assert_eq!(Value::from("server"), get(&object, "getType"));
        assert_eq!(Value::from("foo"), get(&object, "getName"));
    }

    let ignored = php_array![
        "ignored_groups" => php_array!["Default"],
        "enable_default_groups" => false,
    ];
    let object = denorm_with(&normalizer, data, &base, &plus(ignored, &context)).unwrap();
    assert_eq!(Value::from("ungrouped_type"), get(&object, "getType"));
}

#[rstest]
fn testDenormalizeDiscriminatorMapAppliesTheDefaultGroupsToTheTypeProperty(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let base = local("RestrictedDiscriminatorBase");
    let data = php_array!["type" => "ungrouped_type", "name" => "foo"];
    let context = php_array![
        "groups" => php_array!["write"],
        "enable_default_groups" => true,
        "allow_extra_attributes" => false,
    ];

    let object = denorm_with(&normalizer, data.clone(), &base, &context).unwrap();
    assert!(is_instance(
        &object,
        &local("UngroupedTypeDiscriminatorChild")
    ));
    assert_eq!(Value::from("server"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));

    for group in ["Default", "UngroupedTypeDiscriminatorChild"] {
        let groups = php_array!["groups" => php_array!["write", group]];
        let object =
            denorm_with(&normalizer, data.clone(), &base, &plus(groups, &context)).unwrap();
        assert_eq!(Value::from("ungrouped_type"), get(&object, "getType"));
    }

    let disabled = php_array!["enable_default_groups" => false];
    let object = denorm_with(&normalizer, data, &base, &plus(disabled, &context)).unwrap();
    assert_eq!(Value::from("ungrouped_type"), get(&object, "getType"));

    let data = php_array!["type" => "default_group_type", "name" => "foo"];

    let object = denorm_with(&normalizer, data.clone(), &base, &context).unwrap();
    assert!(is_instance(
        &object,
        &local("DefaultGroupTypeDiscriminatorChild")
    ));
    assert_eq!(Value::from("server"), get(&object, "getType"));

    let groups = php_array![
        "groups" => php_array!["write", "DefaultGroupTypeDiscriminatorChild"],
    ];
    let object = denorm_with(&normalizer, data, &base, &plus(groups, &context)).unwrap();
    assert_eq!(Value::from("default_group_type"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
}

/// `$normalizer->normalize($object, null, $context)`.
fn norm_with(normalizer: &Component, object: &Object, context: &Context) -> Value {
    crate::normalizer::support::normalize(normalizer, &Value::Object(object.clone()), None, context)
        .unwrap()
}

/// `new $class()` with the name "foo".
fn named_foo(class: &str) -> Object {
    let object = declared::new(&local(class), &[]);
    declared::call(&object, "setName", &["foo".into()]);
    object
}

#[rstest]
fn testDenormalizeDiscriminatorMapAcceptsATypePropertyThatTheContextLeavesOut(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
    #[values(
        ("attributes", "name"),
        ("ignored_attributes", "type")
    )]
    option: (&str, &str),
) {
    let normalizer = provided(which, None);
    let child = named_foo("AdminTypeDiscriminatorChild");
    let context = php_array![
        option.0 => php_array![option.1],
        "allow_extra_attributes" => false,
    ];
    let data = norm_with(&normalizer, &child, &context);

    let expected = Value::from(php_array!["name" => "foo", "type" => "admin_type"]);
    assert!(data.identical(&expected), "{data:?}");

    let object = denorm_with(
        &normalizer,
        data.as_array().unwrap().clone(),
        &local("RestrictedDiscriminatorBase"),
        &context,
    )
    .unwrap();

    assert!(is_instance(&object, &local("AdminTypeDiscriminatorChild")));
    assert_eq!(Value::from("server"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));

    let object = denorm_with(
        &normalizer,
        php_array!["type" => "middle", "nested_type" => "leaf", "name" => "foo"],
        &local("NestedRestrictedDiscriminatorBase"),
        &context,
    )
    .unwrap();

    assert!(is_instance(
        &object,
        &local("NestedRestrictedDiscriminatorLeaf")
    ));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
}

#[rstest]
fn testNormalizeNestedDiscriminatorMapWritesTheTypePropertyOfEachMap(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let strict = php_array!["allow_extra_attributes" => false];
    let check = |leaf: &Object, nested_type: &str, context: &Context, classes: &[&str]| {
        let data = norm_with(&normalizer, leaf, context);
        let expected = Value::from(
            php_array!["name" => "foo", "type" => "middle", "nested_type" => nested_type],
        );
        assert!(data.identical(&expected), "{data:?}");
        for class in classes {
            let object = denorm_with(
                &normalizer,
                data.as_array().unwrap().clone(),
                &local(class),
                context,
            );
            assert_equals(Value::Object(leaf.clone()), &object.unwrap());
        }
    };

    let leaf = named_foo("NestedRestrictedDiscriminatorLeaf");
    check(
        &leaf,
        "leaf",
        &ctx(),
        &["NestedRestrictedDiscriminatorBase"],
    );
    check(
        &leaf,
        "leaf",
        &strict,
        &[
            "NestedRestrictedDiscriminatorBase",
            "NestedRestrictedDiscriminatorMiddle",
            "NestedRestrictedDiscriminatorLeaf",
        ],
    );
    check(
        &named_foo("NestedRestrictedDiscriminatorLeafWithIgnoredType"),
        "leaf_with_ignored_type",
        &strict,
        &[
            "NestedRestrictedDiscriminatorBase",
            "NestedRestrictedDiscriminatorLeafWithIgnoredType",
        ],
    );
}

/// `new $normalizerClass($classMetadataFactory)`, with a type extractor
/// where a test gives one.
fn with_metadata(which: Provided, extractor: Option<Arc<dyn PropertyTypeExtractor>>) -> Component {
    declared::declare();
    let class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>> =
        Some(attribute_factory());
    match which {
        Provided::Object => Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                class_metadata_factory,
                property_type_extractor: extractor,
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
        Provided::Property => Arc::new(
            PropertyNormalizer::new(PropertyNormalizerArgs {
                class_metadata_factory,
                property_type_extractor: extractor,
                ..PropertyNormalizerArgs::default()
            })
            .unwrap(),
        ),
        Provided::GetSetMethod => Arc::new(
            GetSetMethodNormalizer::new(GetSetMethodNormalizerArgs {
                class_metadata_factory,
                property_type_extractor: extractor,
                ..GetSetMethodNormalizerArgs::default()
            })
            .unwrap(),
        ),
    }
}

#[rstest]
fn testAttributeContextIsPartOfTheCacheKeyOfChildren(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let parent = |class: &str, name: &str, email: &str| {
        let child = declared::value(&local("ChildWithGroups"), &[name.into(), email.into()]);
        declared::value(&local(class), &[child])
    };
    let context = php_array!["groups" => php_array!["public"]];
    let widening = parent("ParentWideningChildGroups", "Alice", "alice@example.com");
    let plain = parent("ParentKeepingChildGroups", "Bob", "bob@example.com");
    let alice = php_array![
        "child" => php_array!["name" => "Alice", "email" => "alice@example.com"]
    ];
    let bob = php_array!["child" => php_array!["name" => "Bob"]];

    for (data, expected) in [
        (
            php_array![widening.clone(), plain.clone()],
            php_array![alice.clone(), bob.clone()],
        ),
        (php_array![plain, widening], php_array![bob, alice]),
    ] {
        let serializer = serializer(vec![with_metadata(which, None)]);
        let actual = serializer.normalize(&data.into(), None, &context).unwrap();
        assert!(actual.identical(&expected.into()), "{actual:?}");
    }
}

#[rstest]
fn testAttributeContextAppliesToOtherSpellingsOfTheAttribute(
    #[values(Provided::Object, Provided::GetSetMethod)] which: Provided,
    #[values("customer", "Customer", "CUSTOMER")] key: &str,
) {
    let extractor = Arc::new(ReflectionExtractor::default());
    let serializer = serializer(vec![with_metadata(which, Some(extractor))]);

    let order = serializer
        .denormalize(
            php_array![key => php_array!["name" => "Alice", "vip" => true]].into(),
            &local("OrderWithCustomerContext"),
            None,
            &ctx(),
        )
        .unwrap();
    let customer = get(&order, "getCustomer");

    assert_eq!(Value::from("Alice"), get(&customer, "getName"));
    assert_eq!(Value::Bool(false), get(&customer, "isVip"));
}

#[rstest]
fn testDeserializationPathKeepsTheSpellingOfTheKey(
    #[values(Provided::Object, Provided::GetSetMethod)] which: Provided,
    #[values("customer", "Customer", "CUSTOMER")] key: &str,
) {
    let extractor = Arc::new(ReflectionExtractor::default());
    let serializer = serializer(vec![with_metadata(which, Some(extractor))]);

    let error = expect_error(
        serializer.denormalize(
            php_array![key => php_array!["name" => PhpArray::new()]].into(),
            &local("OrderWithCustomerContext"),
            None,
            &ctx(),
        ),
        "NotNormalizableValueException",
        None,
    );

    assert_eq!(Some(format!("{key}.name")), path_of(&error));
}

/// `$e->getPath()`.
fn path_of(error: &Error) -> Option<String> {
    error.not_normalizable_value()?.path.clone()
}

/// `provideNormalizersWritingOtherSpellingsOfName()`.
#[rstest]
#[case(Provided::Object, &["name", "Name", "na_me"])]
#[case(Provided::GetSetMethod, &["name", "Name"])]
fn testCallbacksApplyToOtherSpellingsOfTheAttribute(
    #[case] which: Provided,
    #[case] keys: &[&str],
) {
    declared::declare();
    let normalizer: Component = match which {
        Provided::GetSetMethod => {
            Arc::new(GetSetMethodNormalizer::new(GetSetMethodNormalizerArgs::default()).unwrap())
        }
        _ => Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()),
    };
    let lower = php2rs_rustfony_serializer::php::Callback::object(|args| {
        let name = args[0].to_php_string().unwrap_or_default();
        Ok(Value::from(name.to_string_lossy().to_ascii_lowercase()))
    });
    let context = php_array![CALLBACKS => php_array!["name" => lower]];

    for key in keys {
        let customer = denorm_with(
            &normalizer,
            php_array![*key => "ALICE"],
            &local("CustomerWithWriteGroups"),
            &context,
        )
        .unwrap();

        assert_eq!(Value::from("alice"), get(&customer, "getName"), "{key}");
    }
}

#[test]
fn testDenormalizeStopsCollectingScalarCollectionElementErrorsOnceEnoughAreCollected() {
    let normalizer: Component = typed();
    let serializer = serializer(vec![normalizer]);

    let error = expect_error(
        serializer.denormalize(
            php_array!["ints" => PhpArray::list(vec![Value::from("nope"); 10])].into(),
            &scalar_collections(),
            None,
            &php_array![
                COLLECT_DENORMALIZATION_ERRORS => true,
                "_max_collected_denormalization_errors" => 3,
            ],
        ),
        "PartialDenormalizationException",
        None,
    );

    let paths: Vec<_> = error
        .partial()
        .unwrap()
        .not_normalizable_errors
        .iter()
        .filter_map(path_of)
        .collect();
    assert_eq!(vec!["ints[0]", "ints[1]", "ints[2]"], paths);
}

#[rstest]
fn testDenormalizeWritesATypePropertyWithoutGroupsToNewObjectsOnly(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
) {
    let normalizer = provided(which, None);
    let context = php_array!["groups" => php_array!["write"], "allow_extra_attributes" => false];

    let object = denorm_with(
        &normalizer,
        php_array!["type" => "ungrouped_type", "name" => "foo"],
        &local("RestrictedDiscriminatorBase"),
        &context,
    )
    .unwrap();

    assert!(is_instance(
        &object,
        &local("UngroupedTypeDiscriminatorChild")
    ));
    assert_eq!(Value::from("ungrouped_type"), get(&object, "getType"));

    let child = declared::new(&local("UngroupedTypeDiscriminatorChild"), &[]);
    let mut populate = context;
    populate.insert(OBJECT_TO_POPULATE, Value::Object(child.clone()));
    let object = denorm_with(
        &normalizer,
        php_array!["type" => "open", "name" => "foo"],
        &local("RestrictedDiscriminatorBase"),
        &populate,
    )
    .unwrap();

    assert!(same(&child, &object));
    assert_eq!(Value::from("server"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
}

#[rstest]
fn testDenormalizeWritesAnAllowedTypePropertyToExistingObjects(
    #[values(Provided::Object, Provided::Property, Provided::GetSetMethod)] which: Provided,
    #[values(
        ("UngroupedTypeDiscriminatorChild", [].as_slice()),
        ("UngroupedTypeDiscriminatorChild", ["*"].as_slice()),
        ("AdminTypeDiscriminatorChild", ["write", "admin"].as_slice())
    )]
    child_and_groups: (&str, &[&str]),
) {
    let (child, groups) = child_and_groups;
    let normalizer = provided(which, None);
    let object = denorm_with(
        &normalizer,
        php_array!["type" => "open", "name" => "foo"],
        &local("RestrictedDiscriminatorBase"),
        &php_array![
            OBJECT_TO_POPULATE => Value::Object(declared::new(&local(child), &[])),
            "groups" => PhpArray::list(groups.iter().map(|group| Value::from(*group))),
        ],
    )
    .unwrap();

    assert_eq!(Value::from("open"), get(&object, "getType"));
    assert_eq!(Value::from("foo"), get(&object, "getName"));
}

#[rstest]
#[case::strings("StringCollection")]
#[case::objects("DummyCollection")]
#[case::objects_with_a_required_constructor_argument("DummyWithListOfChildren")]
fn testDenormalizeEmptyCollectionDecodedFromXml(#[case] class: &str) {
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        info_object_normalizer(),
    ]);

    let collection = serializer
        .denormalize(
            php_array!["children" => ""].into(),
            &local(class),
            Some("xml"),
            &ctx(),
        )
        .unwrap();

    assert_eq!(
        Value::from(PhpArray::new()),
        declared::get(object(&collection), "children")
    );
}

#[test]
fn testEmptyCollectionRoundTripInXml() {
    use php2rs_rustfony_serializer::SerializerInterface as _;

    let serializer = php2rs_rustfony_serializer::Serializer::new(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            info_object_normalizer(),
        ],
        vec![Arc::new(
            php2rs_rustfony_serializer::encoder::xml_encoder::XmlEncoder::default(),
        )],
        PhpArray::new(),
    )
    .unwrap();
    let class = local("DummyWithListOfChildren");
    let object = declared::value(&class, &[PhpArray::new().into()]);

    let xml = serializer.serialize(&object, "xml", &ctx()).unwrap();

    assert_equals(
        object,
        &serializer
            .deserialize(&Value::String(xml), &class, "xml", &ctx())
            .unwrap(),
    );
}

#[rstest]
fn testDenormalizeEmptyXmlElementIntoNullableObject(
    #[values("nullable", "nullableDocBlock", "nullableXml")] attribute: &str,
) {
    let actual = denormalize_union(attribute, "".into(), Some("xml"), &ctx()).unwrap();

    assert_eq!(Value::Null, declared::get(object(&actual), attribute));
}

#[test]
fn testDenormalizeEmptyXmlElementIntoObject() {
    let actual = unions_with_object_type_denormalizer()
        .denormalize(
            php_array!["int" => "", "nullableXml" => "5"].into(),
            &local("DummyWithObjectOrScalarUnion"),
            Some("xml"),
            &ctx(),
        )
        .unwrap();

    assert_equals(
        declared::value(&local("DummyChild"), &[]),
        &declared::get(object(&actual), "int"),
    );
    let nullable_xml = declared::get(object(&actual), "nullableXml");
    assert_eq!(
        Value::from("5"),
        declared::get(object(&nullable_xml), "value")
    );
}

#[rstest]
fn testRejectOutOfRangeInteger(
    #[values("xml", "csv")] format: &str,
    #[values("92233720368547758070", "-92233720368547758080")] value: &str,
) {
    expect_error(
        typed().denormalize_with(
            php_array!["foo" => value],
            &local("IntPropertyDummy"),
            Some(format),
            &ctx(),
        ),
        "NotNormalizableValueException",
        None,
    );
}
