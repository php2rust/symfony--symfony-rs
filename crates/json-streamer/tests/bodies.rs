//! The bodies of the fixture methods and property hooks that are more than
//! plain statements, written in Rust from upstream's PHP
//! (`Tests/Fixtures`), and the constructors of the fixture attributes.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::Arc;

use php_value::object::EnumCase;
use php_value::{Key, PhpArray, Value};
use symfony_json_streamer::attribute::{self, ValueTransformer};
use symfony_php_classes::Body;

use crate::declared::{fixture, model};

fn int(value: &Value) -> i64 {
    php_value::ops::to_int(value)
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The Rust bodies, by `class::method` (lower case), and the hooks by
/// `class::$property::get` or `::set`.
pub fn bodies() -> HashMap<String, Body> {
    let mut bodies = HashMap::new();
    let mut add = |class: String, method: &str, body: Body| {
        bodies.insert(format!("{}::{method}", class.to_ascii_lowercase()), body);
    };
    let with_attributes = model("DummyWithValueTransformerAttributes");
    // `return $range[0].'..'.$range[1];`
    add(
        with_attributes.clone(),
        "concatrange",
        Body::rust(|_, arguments| {
            let Some(Value::Array(range)) = arguments.first() else {
                return Ok(Value::Null);
            };
            let at = |i| range.get(&Key::Int(i)).cloned().unwrap_or(Value::Null);
            Ok(Value::string(format!("{}..{}", text(&at(0)), text(&at(1)))))
        }),
    );
    // `return array_map(static fn (string $v): int => (int) $v,
    // explode('..', $range));`
    add(
        with_attributes,
        "exploderange",
        Body::rust(|_, arguments| {
            let range = arguments.first().map_or_else(String::new, text);
            Ok(Value::Array(PhpArray::list(
                range
                    .split("..")
                    .map(|v| Value::Int(int(&Value::string(v)))),
            )))
        }),
    );
    let enum_name = |arguments: &[Value]| match arguments.first() {
        Some(Value::Object(case)) => case
            .downcast_ref::<EnumCase>()
            .map_or(Value::Null, |c| Value::string(c.name())),
        _ => Value::Null,
    };
    let backed = model("DummyWithBackedEnumValueTransformer");
    // `return $enum->name;`
    add(
        backed.clone(),
        "enumtoname",
        Body::rust(move |_, arguments| Ok(enum_name(arguments))),
    );
    // `return $enum?->name;`
    add(
        backed,
        "nullableenumtoname",
        Body::rust(move |_, arguments| Ok(enum_name(arguments))),
    );
    let virtual_properties = model("DummyWithVirtualProperties");
    // `get => strtoupper($this->name);`
    add(
        virtual_properties.clone(),
        "$upperName::get",
        Body::rust(|this, _| Ok(Value::string(text(&this.get("name")?).to_ascii_uppercase()))),
    );
    // `set (string $value) { $this->name = $value; }`
    add(
        virtual_properties,
        "$writeOnlyName::set",
        Body::rust(|this, arguments| {
            this.set("name", arguments.first().cloned().unwrap_or(Value::Null))?;
            Ok(Value::Null)
        }),
    );
    // `return (string) (3 * $value);`
    add(
        model("DummyWithMethods"),
        "nonstatic",
        Body::rust(|_, arguments| {
            Ok(Value::string(
                (3 * arguments.first().map_or(0, int)).to_string(),
            ))
        }),
    );
    // `return true;`
    add(
        fixture("Mapping\\SyntheticPropertyMetadataLoader"),
        "true",
        Body::rust(|_, _| Ok(Value::Bool(true))),
    );
    bodies
}

/// The constructors of the fixture attributes that extend
/// `ValueTransformer`.
pub fn declare_attributes() {
    // `parent::__construct(nativeToStream: BooleanToStringValueTransformer::class,
    // streamToNative: StringToBooleanValueTransformer::class)`
    attribute::register_value_transformer(
        &fixture("Attribute\\BooleanStringValueTransformer"),
        Arc::new(|_| {
            ValueTransformer::new(
                Some(&Value::string(fixture(
                    "Transformer\\StringToBooleanValueTransformer",
                ))),
                Some(&Value::string(fixture(
                    "Transformer\\BooleanToStringValueTransformer",
                ))),
            )
        }),
    );
}
