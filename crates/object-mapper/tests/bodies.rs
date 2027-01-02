//! The bodies of the fixture methods that are more than plain statements,
//! written in Rust from upstream's PHP (`Tests/Fixtures`).
//!
//! Upstream: none

use std::cell::Cell;
use std::collections::HashMap;

use php2rs_compatibility_tools::value::datetime::{DateTime, DateTimeImmutable, Fields, TimeZone};
use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_object_mapper::Target;
use php2rs_rustfony_object_mapper::object_mapper_interface::mapper_of;
use php2rs_rustfony_object_mapper::php::{self, Body, This};

use crate::declared::{FIXTURES, std_object, try_new};

fn object_arg(arguments: &[Value], index: usize) -> Result<Object, Thrown> {
    match arguments.get(index) {
        Some(Value::Object(object)) => Ok(object.clone()),
        other => Err(Thrown::new(
            "TypeError",
            format!("argument #{} must be an object, {other:?} given", index + 1),
            0,
        )),
    }
}

fn read(object: &Object, name: &str) -> Result<Value, Thrown> {
    engine::read_property(object, name)
}

fn text(value: &Value) -> String {
    value
        .to_php_string_or_stringable()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

fn new_value(class: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    try_new(&format!("{FIXTURES}{class}"), arguments).map(Value::Object)
}

/// `$this->$property = new $class();`.
fn construct_with(this: &This<'_>, pairs: &[(&str, &str)]) -> Result<Value, Thrown> {
    for (property, class) in pairs {
        this.set(property, new_value(class, &[])?)?;
    }
    Ok(Value::Null)
}

/// `withObjectMapper()`: a clone whose `$objectMapper` is the argument.
fn with_object_mapper() -> Body {
    Body::rust(|this, args| {
        let clone = php::clone_object(&this.object()?)?;
        if let Some(store) = clone.property_store() {
            store.set("objectMapper", args[0].clone());
        }
        Ok(Value::Object(clone))
    })
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "PHP's (int) cast truncates"
)]
fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        Value::Float(f) => *f as i64,
        other => text(other).parse().unwrap_or(0),
    }
}

/// The Rust bodies, by lower-case `class::method`; a property hook is
/// `class::$property::get` or `::set`.
pub fn bodies() -> HashMap<String, Body> {
    let mut map: HashMap<String, Body> = HashMap::new();
    let mut add = |class: &str, method: &str, body: Body| {
        map.insert(
            format!("{FIXTURES}{class}::{method}").to_ascii_lowercase(),
            body,
        );
    };
    general(&mut add);
    class_map(&mut add);
    class_transforms(&mut add);
    getter_only_source(&mut add);
    constructor_parameter_type(&mut add);
    enum_getters(&mut add);
    nested_merge(&mut add);
    proxies(&mut add);
    direct_access(&mut add);
    enum_mapping(&mut add);
    repeated_map(&mut add);
    map
}

type Add<'a> = &'a mut dyn FnMut(&str, &str, Body);

#[expect(clippy::too_many_lines, reason = "one entry per fixture method")]
fn general(add: Add<'_>) {
    add(
        "A",
        "concatFn",
        Body::rust(|_, args| {
            let object = object_arg(args, 1)?;
            Ok(Value::string(format!(
                "{}{}{}",
                text(&args[0]),
                text(&read(&object, "foo")?),
                text(&read(&object, "baz")?)
            )))
        }),
    );
    add(
        "ClassMap\\AutoNestedOuterSource",
        "__construct",
        Body::rust(|this, _| construct_with(this, &[("child", "ClassMap\\AutoNestedInnerSource")])),
    );
    for class in ["ClassMap\\BasePaymentView", "ClassMap\\PaymentView"] {
        let self_class = class.to_owned();
        add(
            class,
            "fromPayment",
            Body::rust(move |_, args| {
                let source = object_arg(args, 1)?;
                let amount = read(&source, "amount")?;
                let cents = read(
                    amount
                        .as_object()
                        .ok_or_else(|| Thrown::new("Error", "amount", 0))?,
                    "cents",
                )?;
                new_value(&self_class, &[cents])
            }),
        );
    }
    for class in [
        "ClassMap\\ExtensibleTargetParent",
        "ClassMap\\SharedTargetWithTransform",
    ] {
        add(
            class,
            "double",
            Body::rust(|_, args| Ok(Value::Int(int(&args[0]) * 2))),
        );
    }
    for (method, currency) in [("isEuro", "EUR"), ("isDollar", "USD")] {
        add(
            "ClassMap\\InvoiceView",
            method,
            Body::rust(move |_, args| {
                let source = object_arg(args, 1)?;
                Ok(Value::Bool(text(&read(&source, "currency")?) == currency))
            }),
        );
    }
    for (method, currency) in [("fromEuro", "EUR"), ("fromDollar", "USD")] {
        add(
            "ClassMap\\InvoiceView",
            method,
            Body::rust(move |_, args| {
                let source = object_arg(args, 1)?;
                let label = format!("{} {currency}", text(&read(&source, "total")?));
                new_value("ClassMap\\InvoiceView", &[Value::string(label)])
            }),
        );
    }
    add(
        "ClassMap\\TalkView",
        "toList",
        Body::rust(|_, args| {
            let items: Vec<Value> = match &args[0] {
                Value::Array(array) => array.values().cloned().collect(),
                Value::Object(object) => object
                    .traverse()
                    .unwrap_or_else(|| Ok(Vec::new()))?
                    .into_iter()
                    .map(|(_, v)| v)
                    .collect(),
                _ => Vec::new(),
            };
            Ok(Value::Array(PhpArray::list(items)))
        }),
    );
    add(
        "ConditionalSourceMap\\User",
        "__construct",
        Body::rust(|this, _| construct_with(this, &[("address", "ConditionalSourceMap\\Address")])),
    );
    add(
        "DefaultValueStdClass\\TargetDto",
        "isDefined",
        Body::rust(|_, args| Ok(Value::Bool(!args[0].is_null()))),
    );
    add(
        "EmbeddedMapping\\User",
        "__construct",
        Body::rust(|this, _| construct_with(this, &[("address", "EmbeddedMapping\\Address")])),
    );
    add(
        "ExplicitSource\\NestedSource",
        "__construct",
        Body::rust(|this, _| construct_with(this, &[("reason", "ExplicitSource\\Reason")])),
    );
    for (method, property) in [("getFirstName", "firstName"), ("getLastName", "lastName")] {
        add(
            "Flatten\\UserProfile",
            method,
            Body::rust(move |_, args| read(&object_arg(args, 0)?, property)),
        );
    }
    add(
        "InitializedConstructor\\D",
        "__construct",
        Body::rust(|this, args| {
            this.set(
                "barUpperCase",
                Value::string(text(&args[0]).to_ascii_uppercase()),
            )?;
            Ok(Value::Null)
        }),
    );
    add(
        "InstanceCallbackWithArguments\\B",
        "newInstance",
        Body::rust(|_, args| {
            let b = try_new(&format!("{FIXTURES}InstanceCallbackWithArguments\\B"), &[])?;
            engine::write_property(&b, "transformValue", args[0].clone())?;
            engine::write_property(&b, "transformSource", args[1].clone())?;
            Ok(Value::Object(b))
        }),
    );
    add(
        "InstanceCallback\\B",
        "newInstance",
        Body::rust(|_, _| new_value("InstanceCallback\\B", &[Value::Int(1)])),
    );
    add(
        "MagicGet\\MagicGetUser",
        "__get",
        Body::rust(|this, args| this.get(&text(&args[0]))),
    );
    add(
        "MagicGet\\MagicGetUser",
        "__isset",
        Body::rust(|this, args| Ok(Value::Bool(this.isset(&text(&args[0]))?))),
    );
    add(
        "MapExistingObject\\NestedExistingTagTransformer",
        "withObjectMapper",
        with_object_mapper(),
    );
    add(
        "MapExistingObject\\NestedExistingTagTransformer",
        "__invoke",
        Body::rust(|this, args| {
            let mapper = mapper_of(&this.get("objectMapper")?).ok_or_else(|| {
                Thrown::new("Error", "Call to a member function map() on null", 0)
            })?;
            let existing = this.get("existingTag")?;
            let source = object_arg(args, 0)?;
            mapper
                .map(&source, Target::from_value(&existing))
                .map(Value::Object)
                .map_err(Into::into)
        }),
    );
    add(
        "MapExistingObject\\PostDto",
        "__construct",
        Body::rust(|this, _| construct_with(this, &[("tag", "MapExistingObject\\TagDto")])),
    );
    add(
        "MapExistingObject\\Tag",
        "__construct",
        Body::rust(|this, _| {
            let calls = this.get("constructorCalls")?;
            this.set("constructorCalls", Value::Int(int(&calls) + 1))?;
            Ok(Value::Null)
        }),
    );
    add(
        "MapStruct\\AToBMapper",
        "map",
        Body::rust(|this, args| {
            let mapper = mapper_of(&this.get("objectMapper")?).ok_or_else(|| {
                Thrown::new("Error", "Call to a member function map() on null", 0)
            })?;
            let source = object_arg(args, 0)?;
            mapper
                .map(&source, Target::from_value(&args[1]))
                .map(Value::Object)
                .map_err(Into::into)
        }),
    );
    for class in [
        "MultipleTargetsWithTransform\\TransformedTarget",
        "SubclassTargetWithTransform\\ChildTarget",
    ] {
        let self_class = class.to_owned();
        add(
            class,
            "transform",
            Body::rust(move |_, _| new_value(&self_class, &[])),
        );
    }
    add(
        "NestedClassTransform\\Dog",
        "transform",
        Body::rust(|_, args| {
            let target = try_new(&format!("{FIXTURES}NestedClassTransform\\Dog"), &[])?;
            engine::write_property(&target, "name", read(&object_arg(args, 0)?, "name")?)?;
            Ok(Value::Object(target))
        }),
    );
    add(
        "NestedClassTransform\\KennelSource",
        "__construct",
        Body::rust(|this, _| construct_with(this, &[("pet", "NestedClassTransform\\Pet")])),
    );
    add(
        "NestedConstructedTarget\\InnerMapped",
        "__construct",
        Body::rust(|this, args| {
            this.set("slug", Value::string(format!("slug-of-{}", text(&args[0]))))?;
            Ok(Value::Null)
        }),
    );
    add(
        "NestedMappingWithClassTransformer\\ChildWithClassTransformTarget",
        "createFromSource",
        Body::rust(|_, args| {
            let target = try_new(
                &format!(
                    "{FIXTURES}NestedMappingWithClassTransformer\\ChildWithClassTransformTarget"
                ),
                &[],
            )?;
            engine::write_property(&target, "name", read(&object_arg(args, 0)?, "name")?)?;
            engine::write_property(&target, "classTransformed", Value::Bool(true))?;
            Ok(Value::Object(target))
        }),
    );
    add(
        "NestedMappingWithClassTransformer\\ParentSource",
        "__construct",
        Body::rust(|this, _| {
            construct_with(
                this,
                &[
                    (
                        "childWithClassTransformer",
                        "NestedMappingWithClassTransformer\\ChildWithClassTransformSource",
                    ),
                    (
                        "childWithoutClassTransformer",
                        "NestedMappingWithClassTransformer\\ChildWithoutClassTransformerSource",
                    ),
                    (
                        "childWithBothTransformers",
                        "NestedMappingWithClassTransformer\\ChildWithClassTransformSource",
                    ),
                ],
            )
        }),
    );
    add(
        "NestedMappingWithClassTransformer\\ParentTarget",
        "createFromSource",
        Body::rust(|_, args| {
            let value = object_arg(args, 0)?;
            engine::write_property(&value, "transformed", Value::Bool(true))?;
            Ok(Value::Object(value))
        }),
    );
    add(
        "NestedMappingWithClassTransformer\\ParentTarget",
        "childPropertyTransformer",
        Body::rust(|_, _| {
            let target = try_new(
                &format!(
                    "{FIXTURES}NestedMappingWithClassTransformer\\ChildWithoutClassTransformerTarget"
                ),
                &[],
            )?;
            engine::write_property(&target, "name", Value::string("child"))?;
            engine::write_property(&target, "propertyTransformed", Value::Bool(true))?;
            Ok(Value::Object(target))
        }),
    );
    add(
        "NestedMappingWithClassTransformer\\ParentTarget",
        "childBothTransformer",
        Body::rust(|_, args| {
            let value = object_arg(args, 0)?;
            engine::write_property(&value, "name", Value::string("both"))?;
            Ok(Value::Object(value))
        }),
    );
    for class in [
        "NestedMultiTarget\\OuterSource",
        "NestedMultiTarget\\OuterSourceWithRenamedProperty",
    ] {
        add(
            class,
            "__construct",
            Body::rust(|this, _| {
                construct_with(this, &[("inner", "NestedMultiTarget\\InnerSource")])
            }),
        );
    }
    add(
        "NestedValueOfPropertyType\\OuterSource",
        "__construct",
        Body::rust(|this, _| {
            construct_with(this, &[("inner", "NestedValueOfPropertyType\\InnerSource")])
        }),
    );
    add(
        "ServiceLoadedValue\\LoadedValueService",
        "load",
        Body::rust(|this, _| {
            this.set(
                "value",
                new_value(
                    "ServiceLoadedValue\\LoadedValue",
                    &[Value::string("loaded")],
                )?,
            )?;
            Ok(Value::Null)
        }),
    );
    add(
        "ServiceLoadedValue\\ServiceLoadedValueTransformer",
        "__invoke",
        Body::rust(|this, args| {
            let factory = this.get("metadata")?;
            let factory = factory
                .as_object()
                .and_then(|o| o.downcast_ref::<crate::object_mapper_test::FactoryObject>())
                .ok_or_else(|| Thrown::new("Error", "metadata factory", 0))?
                .0
                .clone();
            let value = object_arg(args, 0)?;
            let metadata = factory
                .create(&value, None, &PhpArray::new())
                .map_err(Thrown::from)?;
            if metadata.len() != 1 {
                return Err(Thrown::new(
                    "LogicException",
                    "Exactly one metadata should be returned.",
                    0,
                ));
            }
            let loaded = format!("{FIXTURES}ServiceLoadedValue\\LoadedValue");
            if metadata[0].target.as_deref() != Some(loaded.as_str()) {
                return Err(Thrown::new(
                    "LogicException",
                    format!("The target should be {loaded}."),
                    0,
                ));
            }
            let service = this.get("serviceLoadedValue")?;
            engine::call(
                service
                    .as_object()
                    .ok_or_else(|| Thrown::new("Error", "service", 0))?,
                "get",
                &[],
            )
        }),
    );
    add(
        "ServiceLocator\\ConditionCallable",
        "__invoke",
        Body::rust(|_, args| {
            Ok(Value::Bool(
                matches!(&args[0], Value::String(s) if s.as_bytes() == b"ok"),
            ))
        }),
    );
    add(
        "ServiceLocator\\TransformCallable",
        "__invoke",
        Body::rust(|_, args| Ok(Value::string(format!("transformed{}", text(&args[0]))))),
    );
    add(
        "SourceCarriesMetadata\\Lead",
        "__construct",
        Body::rust(|this, _| construct_with(this, &[("type", "SourceCarriesMetadata\\Type")])),
    );
    add(
        "SourceCarriesMetadata\\ToTypeDto",
        "transform",
        Body::rust(|_, args| {
            let value = object_arg(args, 0)?;
            new_value(
                "SourceCarriesMetadata\\TypeDto",
                &[read(&value, "id")?, read(&value, "name")?],
            )
        }),
    );
    add(
        "TargetTransform\\TargetDto",
        "t",
        Body::rust(|_, args| {
            let value = object_arg(args, 0)?;
            engine::write_property(&value, "transformed", Value::Bool(true))?;
            Ok(Value::Object(value))
        }),
    );
    add(
        "Transform\\TransformToStdClass",
        "__invoke",
        Body::rust(|_, _| php::new_instance_without_constructor("stdClass").map(Value::Object)),
    );
    // Written as Rust objects in the tests (MapStructMapperMetadataFactory
    // is a metadata factory).
    for method in ["__construct", "create"] {
        add(
            "MapStruct\\MapStructMapperMetadataFactory",
            method,
            Body::rust(|_, _| {
                Err(Thrown::new(
                    "Error",
                    "MapStructMapperMetadataFactory is a Rust object in the tests",
                    0,
                ))
            }),
        );
    }
}

thread_local! {
    /// `NestedMergeRead\ExpensiveSource::$reads`.
    pub static READS: Cell<u32> = const { Cell::new(0) };
    /// `TargetDeclaredMapping\TransformedTarget::$transforms`.
    pub static TRANSFORMS: Cell<u32> = const { Cell::new(0) };
}

/// `new \DateTimeImmutable($text)` for a `Y-m-d` text.
pub fn date(text: &str) -> Value {
    let mut parts = text.split('-').map(|p| p.parse().expect("a number"));
    let mut next = || parts.next().expect("a date");
    DateTimeImmutable::from_fields(
        Fields {
            year: next(),
            month: next(),
            day: next(),
            ..Fields::default()
        },
        TimeZone::Utc,
    )
    .object()
}

/// `$date->format('Y-m-d')`.
pub fn date_text(date: &Value) -> String {
    let object = date.as_object().expect("a date");
    (&**object as &dyn PhpObject)
        .downcast_ref::<DateTimeImmutable>()
        .expect("a DateTimeImmutable")
        .format("Y-m-d")
}

/// A static factory: `return new $class(...$arguments);`.
fn factory(class: &str, arguments: Vec<Value>) -> Body {
    let class = class.to_owned();
    Body::rust(move |_, _| new_value(&class, &arguments))
}

fn throws(message: &'static str) -> Body {
    Body::rust(move |_, _| Err(Thrown::new("LogicException", message, 0)))
}

/// A constructor that sets properties to new objects.
fn constructor(pairs: &'static [(&'static str, &'static str)]) -> Body {
    Body::rust(move |this, _| construct_with(this, pairs))
}

fn class_map(add: Add<'_>) {
    add(
        "ClassMap\\Article",
        "__construct",
        Body::rust(|this, _| {
            let address = std_object(&[("city", Value::string("Paris"))]);
            this.set("address", Value::Object(address))?;
            Ok(Value::Null)
        }),
    );
    add(
        "ClassMap\\Article",
        "cityName",
        Body::rust(|_, args| {
            let city = read(&object_arg(args, 0)?, "city")?;
            Ok(Value::string(text(&city).to_ascii_uppercase()))
        }),
    );
    add(
        "ClassMap\\BankAccount",
        "mask",
        Body::rust(|_, args| {
            let iban = text(&args[0]);
            let hidden = iban.len().saturating_sub(4);
            Ok(Value::string(format!(
                "{}{}",
                "*".repeat(hidden),
                &iban[hidden..]
            )))
        }),
    );
    add(
        "ClassMap\\Event",
        "formatDate",
        Body::rust(|_, args| {
            Ok(match &args[0] {
                Value::Null => Value::Null,
                value => Value::string(date_text(value)),
            })
        }),
    );
    for class in ["ClassMap\\EventView", "ClassMap\\EventWithSourceView"] {
        add(
            class,
            "toDate",
            Body::rust(|_, args| {
                Ok(match &args[0] {
                    Value::Null => Value::Null,
                    value => date(&text(value)),
                })
            }),
        );
    }
    add(
        "ClassMap\\ParcelSummary",
        "create",
        Body::rust(|_, _| {
            let summary = try_new(&format!("{FIXTURES}ClassMap\\ParcelSummary"), &[])?;
            engine::write_property(&summary, "created", Value::Bool(true))?;
            Ok(Value::Object(summary))
        }),
    );
    add(
        "ClassMap\\ParcelView",
        "create",
        factory("ClassMap\\ParcelView", vec![]),
    );
    add(
        "TargetDeclaredMapping\\TransformedTarget",
        "transform",
        Body::rust(|_, args| {
            TRANSFORMS.set(TRANSFORMS.get() + 1);
            Ok(Value::string(text(&args[0]).to_ascii_uppercase()))
        }),
    );
}

fn class_transforms(add: Add<'_>) {
    for (method, origin) in [("fromApi", "api"), ("fromForm", "form")] {
        add(
            "MultipleSourcesWithTransform\\Target",
            method,
            Body::rust(move |_, args| {
                engine::write_property(&object_arg(args, 0)?, "origin", Value::string(origin))?;
                Ok(args[0].clone())
            }),
        );
    }
    add(
        "OutgoingTransform\\View",
        "create",
        factory("OutgoingTransform\\View", vec![]),
    );
    for class in [
        "PassThroughTransform\\Event",
        "PromotedPropertiesWithInstanceHook\\Event",
        "NestedMergeConstructor\\Schedule",
    ] {
        add(
            class,
            "__construct",
            Body::rust(|this, args| {
                this.set("startsAt", date(&text(&args[0])))?;
                Ok(Value::Null)
            }),
        );
    }
    add(
        "PassThroughTransform\\PreparedOrder",
        "prepare",
        Body::rust(|_, args| {
            engine::write_property(&object_arg(args, 0)?, "quantity", Value::Int(5))?;
            Ok(args[0].clone())
        }),
    );
    for (class, arguments) in [
        ("Event", &["2026-01-01"][..]),
        ("Target", &["factory-id", "factory-name", "factory-role"]),
        ("TargetWithOwnTransform", &["guest"]),
        ("TargetWithSetter", &["factory-nickname"]),
        ("Profile", &["unknown"]),
    ] {
        let class = format!("PromotedPropertiesWithInstanceHook\\{class}");
        let arguments = arguments.iter().map(|a| Value::string(*a)).collect();
        add(&class, "create", factory(&class, arguments));
    }
    add(
        "PromotedPropertiesWithInstanceHook\\Profile",
        "__construct",
        Body::rust(|this, args| {
            this.set("fullName", args[0].clone())?;
            let nickname = match &args[1] {
                Value::Null => Value::string("none"),
                nickname => nickname.clone(),
            };
            this.set("nickname", nickname)?;
            Ok(Value::Null)
        }),
    );
    add(
        "NestedMultiTarget\\MapToInnerTargetB",
        "withObjectMapper",
        with_object_mapper(),
    );
    add(
        "NestedMultiTarget\\MapToInnerTargetB",
        "__invoke",
        Body::rust(|this, args| {
            let mapper = mapper_of(&this.get("objectMapper")?).ok_or_else(|| {
                Thrown::new("Error", "Call to a member function map() on null", 0)
            })?;
            let target = Target::Class(format!("{FIXTURES}NestedMultiTarget\\InnerTargetB"));
            mapper
                .map(&object_arg(args, 0)?, target)
                .map(Value::Object)
                .map_err(Into::into)
        }),
    );
}

/// `new Address()` of `$namespace` with the city `$city`.
fn address(namespace: &str, city: impl Into<String>) -> Result<Value, Thrown> {
    let address = new_value(&format!("{namespace}\\Address"), &[])?;
    let city = Value::from(city.into());
    engine::write_property(
        &object_arg(std::slice::from_ref(&address), 0)?,
        "city",
        city,
    )?;
    Ok(address)
}

/// `strtoupper($address->city)`.
fn upper_city(address: &Object) -> Result<String, Thrown> {
    Ok(text(&read(address, "city")?).to_ascii_uppercase())
}

fn constructor_parameter_type(add: Add<'_>) {
    const NAMESPACE: &str = "ConstructorParameterType";
    let mut add = |class: &str, method: &str, body: Body| {
        add(&format!("{NAMESPACE}\\{class}"), method, body);
    };
    for (class, property) in [
        ("Delivery", "destination"),
        ("Shipment", "address"),
        ("ShipmentWithUntypedAddress", "address"),
        ("ShipmentWithAddressTransform", "address"),
    ] {
        add(
            class,
            "__construct",
            Body::rust(move |this, args| {
                let city = upper_city(&object_arg(args, 0)?)?;
                this.set(property, address(NAMESPACE, city)?)?;
                Ok(Value::Null)
            }),
        );
    }
    add(
        "ShipmentWithAddressTransform",
        "toAddress",
        Body::rust(|_, args| address(NAMESPACE, upper_city(&object_arg(args, 0)?)?)),
    );
    for class in ["DeliveryInput", "ShipmentRenamedInput"] {
        let pairs = &[("origin", "ConstructorParameterType\\AddressInput")];
        add(class, "__construct", constructor(pairs));
    }
    for class in ["ShipmentInput", "ShipmentPlainInput"] {
        let pairs = &[("address", "ConstructorParameterType\\AddressInput")];
        add(class, "__construct", constructor(pairs));
    }
    let pairs = &[("coordinates", "ConstructorParameterType\\CoordinatesInput")];
    add("PinInput", "__construct", constructor(pairs));
    add(
        "ParcelInput",
        "getAddress",
        factory("ConstructorParameterType\\AddressInput", vec![]),
    );
}

fn enum_getters(add: Add<'_>) {
    let mut add = |class: &str, method: &str, body: Body| {
        add(&format!("EnumMapping\\{class}"), method, body);
    };
    let status = || format!("{FIXTURES}EnumMapping\\StringStatus");
    add(
        "ComputedStatusSource",
        "getStatus",
        Body::rust(move |this, _| {
            let value = if this.get("active")?.is_truthy() {
                "active"
            } else {
                "inactive"
            };
            php::enum_from(&status(), &Value::string(value)).map(Value::Object)
        }),
    );
    for class in ["EnumSetterStatusTarget", "UntypedEnumGetterStatusSource"] {
        add(
            class,
            "getStatus",
            Body::rust(move |this, _| {
                php::enum_from(&status(), &this.get("status")?).map(Value::Object)
            }),
        );
    }
    add(
        "EnumSetterStatusTarget",
        "setStatus",
        Body::rust(|this, args| {
            this.set("status", read(&object_arg(args, 0)?, "value")?)?;
            Ok(Value::Null)
        }),
    );
    for class in [
        "ScalarGetterStatusSource",
        "UntypedScalarGetterStatusSource",
    ] {
        add(
            class,
            "getStatus",
            Body::rust(|this, _| {
                let status = this.get("status")?;
                read(&object_arg(&[status], 0)?, "value")
            }),
        );
    }
    add(
        "ScalarSetterStatusTarget",
        "setStatus",
        Body::rust(move |this, args| {
            let case = php::enum_from(&status(), &args[0])?;
            this.set("status", Value::Object(case))?;
            Ok(Value::Null)
        }),
    );
    add(
        "UnionSetterStatusTarget",
        "setStatus",
        Body::rust(move |this, args| {
            let case = match &args[0] {
                value @ Value::String(_) => php::enum_from(&status(), value)
                    .or_else(|_| php::enum_from(&status(), &Value::string("inactive")))
                    .map(Value::Object)?,
                case => case.clone(),
            };
            this.set("status", case)?;
            Ok(Value::Null)
        }),
    );
}

fn getter_only_source(add: Add<'_>) {
    let mut add = |class: &str, method: &str, body: Body| {
        add(&format!("GetterOnlySource\\{class}"), method, body);
    };
    let unknown = || vec![Value::string("unknown")];
    add(
        "Customer",
        "create",
        factory("GetterOnlySource\\Customer", vec![]),
    );
    for class in ["DeliverySource", "Shopper"] {
        let source = factory("GetterOnlySource\\AddressSource", vec![]);
        add(class, "getAddress", source);
    }
    add(
        "Delivery",
        "__construct",
        Body::rust(|this, args| {
            let city = match args.first() {
                Some(Value::Object(source)) => text(&read(source, "city")?),
                _ => String::new(),
            };
            this.set("address", address("GetterOnlySource", city)?)?;
            Ok(Value::Null)
        }),
    );
    add(
        "Account",
        "create",
        factory(
            "GetterOnlySource\\Account",
            vec![Value::Int(42), Value::string(""), Value::string("ACC-42")],
        ),
    );
    add("Card", "create", factory("GetterOnlySource\\Card", vec![]));
    for class in ["ChildContact", "Contact", "SecretContact"] {
        add(
            class,
            "create",
            factory(&format!("GetterOnlySource\\{class}"), unknown()),
        );
    }
    for class in ["AnonymousPerson", "NamedPerson", "SecretPerson"] {
        add(class, "getFullName", throws("The getter is not used."));
    }
    for (class, method) in [
        ("MagicAccount", "__get"),
        ("UnsavedAccount", "getId"),
        ("UnsavedAccount", "getReference"),
    ] {
        add(class, method, throws("The account is not saved yet."));
    }
    add(
        "MagicAccount",
        "__isset",
        Body::rust(|_, args| Ok(Value::Bool(text(&args[0]) == "reference"))),
    );
    add(
        "Owner",
        "getContact",
        factory("GetterOnlySource\\Person", vec![]),
    );
    add(
        "UninitializedPerson",
        "getFullName",
        Body::rust(|this, _| {
            Ok(if this.isset("fullName")? {
                this.get("fullName")?
            } else {
                Value::string("Ana Novak")
            })
        }),
    );
}

/// `return '' === $value ? '' : 'City of '.$value;`.
fn city_set_hook() -> Body {
    Body::rust(|this, args| {
        let city = match text(&args[0]) {
            city if city.is_empty() => city,
            city => format!("City of {city}"),
        };
        this.set("city", Value::string(city))?;
        Ok(Value::Null)
    })
}

fn nested_merge(add: Add<'_>) {
    nested_merge_constructor(add);
    hooks_and_reads(add);
}

fn nested_merge_constructor(add: Add<'_>) {
    for class in [
        "ChildDeliverySource",
        "DeliverySource",
        "DeliveryWithCitySource",
        "GetHookDeliverySource",
        "RejectedCityDeliverySource",
        "RenamedCityDeliverySource",
        "RequiredCityDeliverySource",
        "SetHookDeliverySource",
    ] {
        add(
            &format!("NestedMergeConstructor\\{class}"),
            "__construct",
            constructor(&[("address", "NestedMergeConstructor\\DeliveryAddress")]),
        );
    }
    add(
        "NestedMergeConstructor\\DeliveryWrapperSource",
        "__construct",
        constructor(&[("delivery", "NestedMergeConstructor\\DeliverySource")]),
    );
    add(
        "NestedMergeConstructor\\ScheduleSource",
        "__construct",
        constructor(&[("dates", "NestedMergeConstructor\\ScheduleDates")]),
    );
    add(
        "NestedMergeConstructor\\ScheduleDates",
        "__construct",
        Body::rust(|this, _| {
            this.set("startsAt", date("2026-12-24"))?;
            Ok(Value::Null)
        }),
    );
    add(
        "NestedMergeConstructor\\GetHookDelivery",
        "$city::get",
        Body::rust(|this, _| {
            Ok(Value::string(format!(
                "City of {}",
                text(&this.get("city")?)
            )))
        }),
    );
    for class in ["RedeclaredSetHookDelivery", "SetHookDelivery"] {
        add(
            &format!("NestedMergeConstructor\\{class}"),
            "$city::set",
            city_set_hook(),
        );
    }
}

fn hooks_and_reads(add: Add<'_>) {
    add(
        "NestedLazyGhost\\ParentSource",
        "__construct",
        constructor(&[
            ("arrayObject", "NestedLazyGhost\\ArrayObjectSource"),
            ("stdClass", "NestedLazyGhost\\StdClassSource"),
        ]),
    );
    add(
        "NestedMergeRead\\HookSource",
        "$address::get",
        Body::rust(|this, _| {
            if !this.isset("address")? {
                construct_with(this, &[("address", "NestedMergeRead\\Address")])?;
            }
            this.get("address")
        }),
    );
    add(
        "NestedMergeRead\\ExpensiveSource",
        "__construct",
        constructor(&[
            ("plain", "NestedMergeRead\\Plain"),
            ("other", "NestedMergeRead\\OtherMapped"),
            ("timestamp", "NestedMergeRead\\Timestamp"),
            ("collection", "NestedMergeRead\\Plain"),
        ]),
    );
    for property in [
        "suit",
        "report",
        "note",
        "plain",
        "other",
        "timestamp",
        "collection",
        "unset",
    ] {
        add(
            "NestedMergeRead\\ExpensiveSource",
            &format!("get{property}"),
            Body::rust(move |this, _| {
                READS.set(READS.get() + 1);
                if property == "report" && !this.isset("report")? {
                    let report = PhpArray::list([Value::string("expensive")]);
                    this.set("report", Value::Array(report))?;
                }
                this.get(property)
            }),
        );
    }
    add(
        "UnwritableTargetProperty\\AsymmetricVisibilityTarget",
        "$virtual::get",
        Body::rust(|_, _| Ok(Value::string("target"))),
    );
    add(
        "WriteOnlyVirtualProperty\\Source",
        "$nickname::set",
        Body::rust(|this, args| {
            this.set("backing", Value::string(text(&args[0])))?;
            Ok(Value::Null)
        }),
    );
}

/// The virtual proxies: `unset()` properties read from the real instance.
fn proxies(add: Add<'_>) {
    fn real(this: &This<'_>) -> Result<Object, Thrown> {
        object_arg(&[this.call("initializeLazyObject", &[])?], 0)
    }
    for (class, country, unset) in [
        (
            "ProxiedSource\\CountryVirtualProxy",
            "ProxiedSource\\Country",
            &["name"][..],
        ),
        (
            "VirtualProxySource\\CountryProxy",
            "VirtualProxySource\\Country",
            &["name", "code", "region"],
        ),
    ] {
        add(
            class,
            "__construct",
            Body::rust(move |this, _| {
                let object = this.object()?;
                let store = object
                    .property_store()
                    .ok_or_else(|| Thrown::new("Error", "properties", 0))?;
                for name in unset {
                    store.unset(name);
                }
                Ok(Value::Null)
            }),
        );
        add(
            class,
            "__get",
            Body::rust(|this, args| read(&real(this)?, &text(&args[0]))),
        );
        add(
            class,
            "__isset",
            Body::rust(|this, args| {
                engine::isset_property(&real(this)?, &text(&args[0])).map(Value::Bool)
            }),
        );
        add(
            class,
            "isLazyObjectInitialized",
            Body::rust(|this, _| Ok(Value::Bool(this.isset("realInstance")?))),
        );
        add(
            class,
            "initializeLazyObject",
            Body::rust(move |this, _| {
                if !this.isset("realInstance")? {
                    construct_with(this, &[("realInstance", country)])?;
                }
                this.get("realInstance")
            }),
        );
    }
}

/// `unset($this->$name);`.
fn unsetting(name: &'static str) -> Body {
    Body::rust(move |this, _| {
        if let Some(store) = this.object()?.property_store() {
            store.unset(name);
        }
        Ok(Value::Null)
    })
}

/// `$this->name = strtoupper($name);`.
fn upper_case_name() -> Body {
    Body::rust(|this, args| {
        this.set("name", Value::string(text(&args[0]).to_ascii_uppercase()))?;
        Ok(Value::Null)
    })
}

fn push(this: &This<'_>, property: &str, value: Value) -> Result<(), Thrown> {
    let Value::Array(mut list) = this.get(property)? else {
        return Err(Thrown::new("Error", format!("${property} is no array"), 0));
    };
    list.push(value).ok();
    this.set(property, Value::Array(list))
}

fn direct_access(add: Add<'_>) {
    add(
        "DirectAccess\\AdderTarget",
        "addTag",
        Body::rust(|this, args| {
            let tag = text(&args[0]).to_ascii_uppercase();
            push(this, "tags", Value::string(tag))?;
            Ok(Value::Null)
        }),
    );
    add(
        "DirectAccess\\DateSource",
        "__construct",
        Body::rust(|this, _| {
            let at = DateTimeImmutable::from_fields(direct_access_date(), TimeZone::Utc);
            this.set("at", DateTime::object(at))?;
            Ok(Value::Null)
        }),
    );
    add(
        "DirectAccess\\HookedSource",
        "$name::get",
        Body::rust(|_, _| Ok(Value::Null)),
    );
    add(
        "DirectAccess\\MagicGetSource",
        "__construct",
        unsetting("name"),
    );
    add(
        "DirectAccess\\MagicIssetSource",
        "__construct",
        unsetting("name"),
    );
    add(
        "DirectAccess\\MagicSetTarget",
        "__construct",
        unsetting("count"),
    );
    add(
        "DirectAccess\\MagicSetTarget",
        "__set",
        Body::rust(|this, args| {
            push(this, "calls", args[0].clone())?;
            this.set(&text(&args[0]), args[1].clone())?;
            Ok(Value::Null)
        }),
    );
    add("DirectAccess\\SetterTarget", "setName", upper_case_name());
    add(
        "DirectAccess\\TransformedTarget",
        "setName",
        upper_case_name(),
    );
    add(
        "DirectAccess\\TransformedTarget",
        "create",
        factory("DirectAccess\\TransformedTarget", Vec::new()),
    );
    add(
        "MappingAware\\MappingAwareTransformer",
        "__invoke",
        Body::rust(|_, args| {
            let Some(mapping) = args.get(3).and_then(Value::as_object) else {
                return Ok(args[0].clone());
            };
            Ok(Value::string(format!(
                "{}->{}",
                text(&read(mapping, "source")?),
                text(&read(mapping, "target")?)
            )))
        }),
    );
}

/// `2024-01-02 03:04:05`, the date of `DateSource`.
pub fn direct_access_date() -> Fields {
    Fields {
        year: 2024,
        month: 1,
        day: 2,
        hour: 3,
        minute: 4,
        second: 5,
        ..Fields::default()
    }
}

fn enum_mapping(add: Add<'_>) {
    let class = "EnumMapping\\EnumFormatter";
    add(
        class,
        "label",
        Body::rust(|_, args| {
            let value = text(&read(&object_arg(args, 0)?, "value")?);
            let mut label = value;
            if let Some(first) = label.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            Ok(Value::string(label))
        }),
    );
    add(
        class,
        "length",
        Body::rust(|_, args| {
            let value = text(&read(&object_arg(args, 0)?, "value")?);
            Ok(Value::Int(i64::try_from(value.len()).unwrap_or(i64::MAX)))
        }),
    );
    add(
        class,
        "name",
        Body::rust(|_, args| read(&object_arg(args, 0)?, "name")),
    );
}

fn repeated_map(add: Add<'_>) {
    add(
        "RepeatedMap\\ReplacingTransformTarget",
        "toProfile",
        Body::rust(|_, args| {
            let email = read(&object_arg(args, 0)?, "email")?;
            let profile = try_new(&format!("{FIXTURES}RepeatedMap\\Profile"), &[])?;
            engine::write_property(&profile, "email", email)?;
            Ok(Value::Object(profile))
        }),
    );
    add(
        "RepeatedMap\\TransformTarget",
        "upperCaseEmail",
        Body::rust(|_, args| {
            let email = text(&read(&object_arg(args, 0)?, "email")?);
            new_value(
                "RepeatedMap\\Contact",
                &[Value::string(email.to_ascii_uppercase())],
            )
        }),
    );
}
