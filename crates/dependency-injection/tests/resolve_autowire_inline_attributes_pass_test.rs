//! Tests/Compiler/ResolveAutowireInlineAttributesPassTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's. The fixture classes of `autowiring_classes_80.php` are given
//! as class metadata; an object written in an attribute's arguments is the
//! object `new_autowire_attribute()` builds (`#[AutowireInline]`), or a
//! plain object of the class (`new Foo()`).
//!
//! testAttribute creates the fixture classes through Rust constructors
//! that set their promoted properties.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/ResolveAutowireInlineAttributesPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use php2rs_rustfony_dependency_injection::compiler::{
    AutowirePass, CompilerPassInterface, ResolveAutowireInlineAttributesPass,
    ResolveChildDefinitionsPass, ResolveNamedArgumentsPass, new_autowire_attribute,
};
use php2rs_rustfony_dependency_injection::definition::Definition;
use php2rs_rustfony_dependency_injection::object::downcast;
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, InvalidBehavior, Reference, ServiceObject,
};

const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\";
const AUTOWIRE_INLINE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireInline";

fn c(short: &str) -> String {
    format!("{NS}{short}")
}

fn autowire_inline(arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: AUTOWIRE_INLINE.to_string(),
        arguments,
    }
}

fn inlined(type_: &str, attribute: AttributeMetadata) -> ParameterMetadata {
    let mut parameter = ParameterMetadata::new("inlined", Some(&c(type_)));
    parameter.attributes.push(attribute);
    parameter
}

fn ctor(parameters: Vec<ParameterMetadata>) -> MethodMetadata {
    MethodMetadata::public("__construct").with_parameters(parameters)
}

/// A constructor that promotes its parameters `promoted` (in order) to
/// public properties.
fn promoting(class: &str, promoted: &'static [&'static str]) -> ClassMetadata {
    let name = class.to_owned();
    ClassMetadata::class(class).with_constructor(move |arguments| {
        let mut object = ServiceObject::new(&name);
        for (i, property) in promoted.iter().enumerate() {
            let value = arguments.get(&Key::Int(i64::try_from(i).unwrap())).cloned();
            object = object.with_property(property, value.unwrap_or_default());
        }
        Ok(object.into_value())
    })
}

fn fixtures() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    r.add_class(promoting(&c("Foo"), &[]));
    r.add_class(
        promoting(&c("AutowireInlineAttributesBar"), &[]).with_method(ctor(vec![
            ParameterMetadata::new("foo", Some(&c("Foo"))),
            ParameterMetadata::new("someString", Some("string")),
        ])),
    );
    let new_foo = Value::Object(Arc::new(GenericObject::new(c("Foo"), PhpArray::new())));
    r.add_class(
        promoting(&c("AutowireInlineAttributes1"), &["inlined"]).with_method(ctor(vec![inlined(
            "AutowireInlineAttributesBar",
            autowire_inline(php_array![
                0 => c("AutowireInlineAttributesBar"),
                1 => php_array!["$someString" => "testString", "$foo" => new_foo.clone()],
            ]),
        )])),
    );
    r.add_class(
        promoting(&c("AutowireInlineAttributes2"), &["inlined", "bar"]).with_method(ctor(vec![
            inlined(
                "AutowireInlineAttributesBar",
                autowire_inline(php_array![
                    0 => c("AutowireInlineAttributesBar"),
                    1 => php_array![0 => new_foo, 1 => "testString"],
                ]),
            ),
            ParameterMetadata::new("bar", Some("int")),
        ])),
    );
    r.add_class(
        promoting(&c("AutowireInlineAttributes3"), &["inlined"]).with_method(ctor(vec![inlined(
            "AutowireInlineAttributes2",
            autowire_inline(php_array![
                "parent" => "autowire_inline2",
                "arguments" => php_array!["index_1" => 345],
            ]),
        )])),
    );
    let nested = new_autowire_attribute(&autowire_inline(php_array![0 => c("Foo")])).unwrap();
    r.add_class(
        ClassMetadata::class(&c("NestedAutowireInlineAttribute")).with_method(ctor(vec![inlined(
            "AutowireInlineAttributesBar",
            autowire_inline(php_array![
                0 => c("AutowireInlineAttributesBar"),
                "arguments" => php_array![0 => nested, 1 => "testString"],
            ]),
        )])),
    );
    Arc::new(r)
}

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(fixtures());
    container
}

#[test]
fn testChildDefinition() {
    let mut container = container();

    let definition = Definition::child("parent");
    definition.set_class(Some(&c("AutowireInlineAttributes1")));
    container
        .set_definition("autowire_inline1", definition)
        .unwrap()
        .set_autowired(true);

    ResolveAutowireInlineAttributesPass::new()
        .process(&mut container)
        .unwrap();

    let keys: Vec<Key> = container
        .get_definition("autowire_inline1")
        .unwrap()
        .arguments()
        .keys()
        .cloned()
        .collect();
    assert_eq!(vec![Key::from("$inlined")], keys);
}

#[test]
fn testNestedAttribute() {
    let mut container = container();

    container
        .register(
            "nested_autowire_inline",
            Some(&c("NestedAutowireInlineAttribute")),
        )
        .unwrap()
        .set_autowired(true);

    ResolveAutowireInlineAttributesPass::new()
        .process(&mut container)
        .unwrap();

    let arguments = |id: &str| Value::Array(container.get_definition(id).unwrap().arguments());
    let class = |id: &str| container.get_definition(id).unwrap().class();

    assert!(loose_equals(
        &Value::Array(php_array![
            0 => Reference::new(".autowire_inline.nested_autowire_inline.1")
        ]),
        &arguments("nested_autowire_inline"),
    ));
    assert_eq!(
        Some(c("AutowireInlineAttributesBar")),
        class(".autowire_inline.nested_autowire_inline.1")
    );

    assert!(loose_equals(
        &Value::Array(php_array![
            0 => Reference::new(".autowire_inline.nested_autowire_inline.2"),
            1 => "testString",
        ]),
        &arguments(".autowire_inline.nested_autowire_inline.1"),
    ));
    assert_eq!(
        Some(c("Foo")),
        class(".autowire_inline.nested_autowire_inline.2")
    );
}

/// `$container->get($id)`.
fn get(container: &mut ContainerBuilder, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// `$object->$name` of a fixture object.
fn property(object: &Value, name: &str) -> Value {
    downcast::<ServiceObject>(object)
        .unwrap()
        .property(name)
        .unwrap()
}

#[test]
fn testAttribute() {
    let mut container = container();
    container
        .register(&c("Foo"), Some(&c("Foo")))
        .unwrap()
        .set_autowired(true);

    container
        .register("autowire_inline1", Some(&c("AutowireInlineAttributes1")))
        .unwrap()
        .set_autowired(true);

    container
        .register("autowire_inline2", Some(&c("AutowireInlineAttributes2")))
        .unwrap()
        .set_argument(1, 234)
        .set_autowired(true);

    container
        .register("autowire_inline3", Some(&c("AutowireInlineAttributes3")))
        .unwrap()
        .set_autowired(true);

    ResolveAutowireInlineAttributesPass::new()
        .process(&mut container)
        .unwrap();
    ResolveChildDefinitionsPass::new()
        .process(&mut container)
        .unwrap();
    ResolveNamedArgumentsPass::new()
        .process(&mut container)
        .unwrap();
    AutowirePass::default().process(&mut container).unwrap();

    let a = get(&mut container, "autowire_inline1");
    assert_eq!(
        c("AutowireInlineAttributes1"),
        a.as_object().unwrap().class()
    );

    let a = get(&mut container, "autowire_inline2");
    assert_eq!(
        c("AutowireInlineAttributes2"),
        a.as_object().unwrap().class()
    );

    let a = get(&mut container, "autowire_inline3");
    let inlined = property(&a, "inlined");
    assert_eq!(
        c("AutowireInlineAttributes2"),
        inlined.as_object().unwrap().class()
    );
    assert!(Value::Int(345).identical(&property(&inlined, "bar")));
}
