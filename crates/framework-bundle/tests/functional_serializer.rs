//! The classes of the `Serializer` functional test case: the fixtures
//! its configuration names (`CircularReferenceHandler`,
//! `MaxDepthHandler`, `AutowiredNestedNormalizer`), and what
//! `SerializerTest.php` declares (`SerializerKernel`'s compiler pass,
//! `Foo`, `Bar`) with `TranslatableBackedEnum`.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SerializerTest.php Tests/Fixtures/Serializer/AutowiredNestedNormalizer.php Tests/Fixtures/Serializer/CircularReferenceHandler.php Tests/Fixtures/Serializer/MaxDepthHandler.php Tests/Fixtures/TranslatableBackedEnum.php

use std::sync::{Arc, Mutex, Once, PoisonError};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, PropertyInfo, PropertyStore,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_serializer::component_object::ComponentObject;
use symfony_serializer::normalizer::{
    NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Component, SerializerComponent};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};

/// `SerializerKernel::class`.
pub const SERIALIZER_KERNEL: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SerializerKernel";

/// `Foo::class`.
pub const FOO: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Foo";

/// `Bar::class`.
pub const BAR: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bar";

/// `TranslatableBackedEnum::class`.
pub const TRANSLATABLE_BACKED_ENUM: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\TranslatableBackedEnum";

const FIXTURES: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Serializer\\";

/// `AutowiredNestedNormalizer::class`.
const AUTOWIRED_NESTED_NORMALIZER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Serializer\\AutowiredNestedNormalizer";

/// `SerializerKernel::process()`: the parameter
/// `serializer_test.normalizers_and_encoders`, the aliases of the
/// normalizers and encoders whose constructor takes `array
/// $defaultContext`.
pub struct SerializerKernelPass;

impl CompilerPassInterface for SerializerKernelPass {
    fn class(&self) -> &str {
        SERIALIZER_KERNEL
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        // Special case as this normalizer isn't tagged
        let mut normalizers_and_encoders =
            vec![Value::from("serializer.normalizer.property.alias")];

        let mut services: Vec<String> = container
            .find_tagged_service_ids("serializer.normalizer", false)?
            .keys()
            .map(str::to_owned)
            .collect();
        for id in container
            .find_tagged_service_ids("serializer.encoder", false)?
            .keys()
        {
            if !services.iter().any(|s| s == id) {
                services.push(id.to_owned());
            }
        }
        let registry = container.class_registry();
        for service_id in services {
            let class = container.get_definition(&service_id)?.class();
            let Some(class) = class.as_deref().and_then(|c| registry.class(c)) else {
                continue;
            };
            let Some((_, constructor)) = registry.find_method(&class, "__construct") else {
                continue;
            };
            if constructor.parameters.iter().any(|parameter| {
                parameter.type_.as_deref() == Some("array") && parameter.name == "defaultContext"
            }) {
                normalizers_and_encoders.push(Value::from(format!("{service_id}.alias")));
            }
        }

        container.set_parameter(
            "serializer_test.normalizers_and_encoders",
            Value::Array(PhpArray::list(normalizers_and_encoders)),
        )
    }
}

/// `AutowiredNestedNormalizer`: `public readonly NormalizerInterface
/// $normalizer`, which `normalize()` calls; it supports nothing.
#[derive(Debug)]
struct AutowiredNestedNormalizer {
    normalizer: Value,
}

impl SupportedTypesInterface for AutowiredNestedNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        Vec::new()
    }
}

impl NormalizerInterface for AutowiredNestedNormalizer {
    fn normalize(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &PhpArray,
    ) -> symfony_serializer::Result<Value> {
        let normalizer = ComponentObject::of(&self.normalizer)
            .and_then(|c| c.as_normalizer().map(|_| Arc::clone(&c)));
        match normalizer {
            Some(component) => component
                .as_normalizer()
                .map_or(Ok(Value::Null), |n| n.normalize(data, format, context)),
            None => Ok(Value::Null),
        }
    }

    fn supports_normalization(
        &self,
        _data: &Value,
        _format: Option<&str>,
        _context: &PhpArray,
    ) -> symfony_serializer::Result<bool> {
        Ok(false)
    }
}

impl SerializerComponent for AutowiredNestedNormalizer {
    fn debug_type(&self) -> String {
        AUTOWIRED_NESTED_NORMALIZER.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

/// The `AutowiredNestedNormalizer`s made, with their `$normalizer`: the
/// tests read the property of a service (PHP's public property).
static NESTED: Mutex<Vec<(Component, Value)>> = Mutex::new(Vec::new());

/// `$normalizer->normalizer` of an `AutowiredNestedNormalizer` service.
pub fn nested_normalizer(service: &Value) -> Option<Value> {
    let component = ComponentObject::of(service)?;
    NESTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(made, _)| Arc::ptr_eq(made, &component))
        .map(|(_, normalizer)| normalizer.clone())
}

/// The constructors of the fixture classes the configuration names.
pub fn register_services(registry: &mut ClassRegistry) {
    for handler in ["CircularReferenceHandler", "MaxDepthHandler"] {
        let class = format!("{FIXTURES}{handler}");
        registry.add_implementation(ClassMetadata::class(&class).with_constructor(move |_| {
            Ok(Value::new_object(Handler {
                info: ClassInfo::new(&class).method(MethodInfo::new("__invoke")),
            }))
        }));
    }
    registry.add_implementation(
        ClassMetadata::class(AUTOWIRED_NESTED_NORMALIZER).with_constructor(|arguments| {
            let normalizer = arguments
                .get(&php2rs_compatibility_tools::value::Key::Int(0))
                .or_else(|| {
                    arguments.get(&php2rs_compatibility_tools::value::Key::from("normalizer"))
                })
                .cloned()
                .unwrap_or(Value::Null);
            let component: Component = Arc::new(AutowiredNestedNormalizer {
                normalizer: normalizer.clone(),
            });
            NESTED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((Arc::clone(&component), normalizer));
            Ok(ComponentObject::value(component))
        }),
    );
}

/// A `CircularReferenceHandler` or a `MaxDepthHandler`: `public function
/// __invoke()`, which returns nothing.
#[derive(Debug)]
struct Handler {
    info: ClassInfo,
}

impl PhpObject for Handler {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke")
            .then_some(Ok(Value::Null))
    }
}

/// A `Foo` or a `Bar`: its class and its properties.
#[derive(Debug)]
struct Plain {
    class: &'static str,
    properties: PropertyStore,
}

impl PhpObject for Plain {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        self.properties.to_array()
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.properties.get_bytes(name)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.properties)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        None
    }
}

/// `new $class()` with the properties `properties`.
pub fn plain(class: &'static str, properties: PhpArray) -> Value {
    Value::new_object(Plain {
        class,
        properties: PropertyStore::from_array(properties),
    })
}

/// Declares `class Foo { /** @var Bar[] */ public $bars; }`, `class Bar
/// { /** @var int */ public $id; }` and `enum TranslatableBackedEnum:
/// string implements TranslatableInterface { case Get = 'GET'; }`, once.
pub fn declare() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        for (class, property, doc) in [
            (FOO, "bars", "/**\n     * @var Bar[]\n     */"),
            (BAR, "id", "/**\n     * @var int\n     */"),
        ] {
            let mut info = PropertyInfo::new(property);
            class.clone_into(&mut info.class);
            let source = ClassSource {
                property_doc_comments: vec![(property.to_owned(), doc.to_owned())],
                ..ClassSource::default()
            };
            class_table::declare_with_source(
                ClassInfo::new(class).property(info),
                ClassKind::Class,
                source,
            );
            symfony_serializer::php::register_class(
                class,
                Arc::new(move || {
                    let mut properties = PhpArray::new();
                    properties.insert(property, Value::Null);
                    Arc::new(Plain {
                        class,
                        properties: PropertyStore::from_array(properties),
                    }) as Object
                }),
            );
        }
        symfony_serializer::php::register_enum(
            TRANSLATABLE_BACKED_ENUM,
            &[("Get".to_owned(), Some(Value::string("GET")))],
            &["Symfony\\Contracts\\Translation\\TranslatableInterface"],
        );
    });
}
