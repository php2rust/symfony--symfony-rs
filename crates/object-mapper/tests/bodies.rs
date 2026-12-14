//! The bodies of the fixture methods that are more than plain statements,
//! written in Rust from upstream's PHP (`Tests/Fixtures`).
//!
//! Upstream: none

use std::collections::HashMap;

use php_value::reflection::engine;
use php_value::{Object, Thrown, Value};
use symfony_object_mapper::Target;
use symfony_object_mapper::object_mapper_interface::mapper_of;
use symfony_object_mapper::php::{self, Body, This};

use crate::declared::{FIXTURES, try_new};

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

/// The Rust bodies, by lower-case `class::method`.
#[expect(clippy::too_many_lines, reason = "one entry per fixture method")]
pub fn bodies() -> HashMap<String, Body> {
    let mut map: HashMap<String, Body> = HashMap::new();
    let mut add = |class: &str, method: &str, body: Body| {
        map.insert(
            format!("{FIXTURES}{class}::{method}").to_ascii_lowercase(),
            body,
        );
    };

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
            Ok(Value::Array(php_value::PhpArray::list(items)))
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
        Body::rust(|this, args| {
            let clone = php::clone_object(&this.object()?)?;
            if let Some(store) = clone.property_store() {
                store.set("objectMapper", args[0].clone());
            }
            Ok(Value::Object(clone))
        }),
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
                .create(&value, None, &php_value::PhpArray::new())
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
    map
}
