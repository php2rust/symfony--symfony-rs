//! Replays `data/hash.json` (`oracle/recorders/di_hash.php`,
//! `scripts/record.sh di-hash`): `ContainerBuilder::hash()` of
//! definitions, references, aliases and arguments, whose `__serialize()`
//! methods leave default values out; the ids of service locators and
//! inline services are these hashes.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::{
    AbstractArgument, BoundArgument, IteratorArgument, ServiceClosureArgument,
    ServiceLocatorArgument,
};
use php2rs_rustfony_dependency_injection::definition::DefinitionError;
use php2rs_rustfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, InvalidBehavior, Reference,
};
use serde_json::Value as Json;

const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

fn r(id: &str) -> Value {
    Value::from(Reference::new(id))
}

fn typed(
    id: &str,
    type_: &str,
    behavior: InvalidBehavior,
    name: Option<&str>,
    attributes: PhpArray,
) -> Value {
    Value::from(Reference::typed(
        id,
        type_,
        behavior,
        name.map(str::to_string),
        attributes,
    ))
}

fn closure(v: Value) -> Value {
    ServiceClosureArgument::new(v).to_value()
}

/// The recorder's values, by case name.
#[expect(clippy::too_many_lines, reason = "one arm per recorded case")]
fn value(name: &str) -> Value {
    match name {
        "empty_definition" => Definition::default().to_value(),
        "locator" => {
            let d = Definition::new(Some(SERVICE_LOCATOR), PhpArray::new());
            d.add_argument(Value::Array(PhpArray::new()))
                .add_tag("container.service_locator", PhpArray::new());
            d.to_value()
        }
        "locator_with_refs" => {
            let d = Definition::new(Some(SERVICE_LOCATOR), PhpArray::new());
            let mut map = PhpArray::new();
            map.insert(
                "a",
                closure(typed(
                    "a",
                    "A",
                    InvalidBehavior::Exception,
                    None,
                    PhpArray::new(),
                )),
            );
            map.insert("b", closure(r(".b.lazy")));
            d.add_argument(Value::Array(map))
                .add_tag("container.service_locator", PhpArray::new());
            d.to_value()
        }
        "full_definition" => {
            let d = Definition::new(
                Some("Foo"),
                PhpArray::list([
                    Value::from("x"),
                    Value::from(Reference::with_behavior("bar", InvalidBehavior::Ignore)),
                ]),
            );
            d.set_public(true)
                .set_shared(false)
                .set_lazy(true)
                .set_autowired(true)
                .set_autoconfigured(true)
                .set_abstract(true)
                .set_synthetic(true)
                .set_file(Some("/f.php"))
                .set_factory(Value::Array(PhpArray::list([
                    Value::from("Foo"),
                    Value::from("create"),
                ])))
                .set_configurator(Value::Array(PhpArray::list([
                    r("cfg"),
                    Value::from("configure"),
                ])))
                .set_property("p", Value::Int(1));
            d.add_method_call(
                "setX",
                PhpArray::list([typed(
                    "x",
                    "X",
                    InvalidBehavior::Null,
                    Some("x"),
                    PhpArray::new(),
                )]),
                false,
            )
            .unwrap();
            d.add_tag("t", php_array!["a" => 1]);
            d.set_decorated_service(
                Some("inner"),
                Some("inner.new"),
                5,
                InvalidBehavior::Exception,
            )
            .unwrap();
            d.set_deprecated("p", "1.0", "gone %service_id%").unwrap();
            d.add_error(DefinitionError::Text("broken".to_string()));
            d.to_value()
        }
        "child_definition" => {
            let d = Definition::child("parent");
            d.set_class(Some("Child"));
            d.replace_argument(0, Value::from("a")).unwrap();
            d.to_value()
        }
        "private_false_definition" => {
            let d = Definition::new(Some("Foo"), PhpArray::new());
            d.set_public(false).set_shared(true);
            d.to_value()
        }
        "references" => Value::Array(PhpArray::list([
            r("a"),
            Value::from(Reference::with_behavior("b", InvalidBehavior::Null)),
            typed("c", "C", InvalidBehavior::Exception, None, PhpArray::new()),
            typed(
                "D",
                "D",
                InvalidBehavior::Ignore,
                Some("name"),
                php_array!["x" => 1],
            ),
        ])),
        "arguments" => {
            let mut iterated = PhpArray::list([r("a")]);
            iterated.insert(Key::from("k"), r("b"));
            Value::Array(PhpArray::list([
                closure(r("a")),
                IteratorArgument::new(iterated).to_value(),
                IteratorArgument::tagged("app.handler", None, false, Vec::new(), true).to_value(),
                IteratorArgument::tagged(
                    "app.handler",
                    Some("key"),
                    true,
                    vec!["x".to_string()],
                    false,
                )
                .to_value(),
                IteratorArgument::tagged("a.b.c", None, true, Vec::new(), true).to_value(),
                ServiceLocatorArgument::new(php_array!["a" => r("a")]).to_value(),
                ServiceLocatorArgument::from_tagged(IteratorArgument::tagged(
                    "t",
                    Some("name"),
                    true,
                    Vec::new(),
                    true,
                ))
                .to_value(),
                BoundArgument::new(Value::from("v"), false, 2, Some("/file.php".to_string()))
                    .to_value(),
                AbstractArgument::new("should be set.").to_value(),
            ]))
        }
        "aliases" => {
            let deprecated = Alias::new("target", true);
            deprecated
                .set_deprecated("p", "2.0", "alias %alias_id%")
                .unwrap();
            Value::Array(PhpArray::list([
                Alias::new("a", false).to_value(),
                Alias::new("b", true).to_value(),
                deprecated.to_value(),
            ]))
        }
        "nested" => {
            let inline = Definition::new(Some("Inline"), PhpArray::list([r("r")]));
            let mut nested = PhpArray::new();
            nested.insert(
                "a",
                Value::Array(PhpArray::list([
                    Value::Int(1),
                    Value::Float(2.5),
                    Value::Bool(true),
                    Value::Null,
                    Value::from("x"),
                ])),
            );
            nested.insert("d", Value::Array(PhpArray::list([inline.to_value()])));
            Value::Array(nested)
        }
        "shared_objects" => {
            let shared = r("s");
            let inline =
                Definition::new(Some("Inline"), PhpArray::list([shared.clone()])).to_value();
            let mut cases = PhpArray::new();
            cases.insert(
                "a",
                Value::Array(PhpArray::list([
                    shared.clone(),
                    Value::from("x"),
                    Value::Array(PhpArray::list([Value::Int(1), shared.clone()])),
                ])),
            );
            cases.insert("b", closure(shared.clone()));
            cases.insert("c", inline.clone());
            cases.insert("d", Value::Array(PhpArray::list([inline, shared, r("s")])));
            Value::Array(cases)
        }
        other => panic!("no value for {other}"),
    }
}

#[test]
fn hashes_as_in_php() {
    let data: Json = serde_json::from_str(include_str!("data/hash.json")).unwrap();
    for case in data.as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        assert_eq!(
            case["hash"].as_str().unwrap(),
            ContainerBuilder::hash(&value(name)),
            "{name}: PHP serialized {}",
            case["serialized"]
        );
    }
}
