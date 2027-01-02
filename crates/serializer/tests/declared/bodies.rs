//! The method bodies of the recorded test classes that are more than
//! plain statements, as Rust functions.
//!
//! Upstream: none

use std::cell::Cell;
use std::collections::HashMap;

use php2rs_compatibility_tools::value::{Thrown, Value, ops};

use super::{RustBody, This};

fn runtime_exception(message: &str) -> Thrown {
    Thrown::new("RuntimeException", message, 0)
}

thread_local! {
    /// `DummyNestedUnionA::$instances`, of the test's thread.
    pub static NESTED_UNION_INSTANCES: Cell<usize> = const { Cell::new(0) };
    /// `$constructed` of the class the test's thread uses.
    pub static CONSTRUCTED: Cell<usize> = const { Cell::new(0) };
}

/// `++DummyNestedUnionA::$instances;`
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn count_nested_union(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    NESTED_UNION_INSTANCES.set(NESTED_UNION_INSTANCES.get() + 1);
    Ok(Value::Null)
}

/// `RecursiveConstructorDummy::__construct(array $children, string $name)`.
fn recursive_construct(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    CONSTRUCTED.set(CONSTRUCTED.get() + 1);
    this.set("children", args[0].clone())?;
    this.set("name", args[1].clone())?;
    Ok(Value::Null)
}

/// `ConstructorCallsDummy::__construct(public ?int $sortOrder = null, public string $name = 'default')`.
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn count_construct(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    CONSTRUCTED.set(CONSTRUCTED.get() + 1);
    Ok(Value::Null)
}

/// `VariadicIntDummy::__construct(int ...$ints)`.
fn variadic_int_construct(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    CONSTRUCTED.set(CONSTRUCTED.get() + 1);
    this.set("ints", args[0].clone())?;
    Ok(Value::Null)
}

/// `RecursiveVariadicConstructorDummy::__construct(string $name, self ...$children)`.
fn recursive_variadic_construct(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    CONSTRUCTED.set(CONSTRUCTED.get() + 1);
    this.set("name", args[0].clone())?;
    this.set("children", args[1].clone())?;
    Ok(Value::Null)
}

/// `return $this->roles[0];`
fn first_role(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    let roles = this.get("roles")?;
    Ok(roles
        .as_array()
        .and_then(|roles| roles.values().next().cloned())
        .unwrap_or_default())
}

/// `return $this->foo.$this->bar;`
fn foo_dot_bar(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    ops::concat(&this.get("foo")?, &this.get("bar")?)
}

/// `throw new \RuntimeException('Dummy::otherMethod() should not be called');`
fn other_method(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Err(runtime_exception(
        "Dummy::otherMethod() should not be called",
    ))
}

/// `throw new \RuntimeException('Dummy::getPrivate() should not be called');`
fn get_private(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Err(runtime_exception(
        "Dummy::getPrivate() should not be called",
    ))
}

/// `GetSetDummy::$staticObject`.
static GET_SET_DUMMY_STATIC_OBJECT: std::sync::Mutex<Value> = std::sync::Mutex::new(Value::Null);

/// `GetSetDummy::getStaticObject()`: `return self::$staticObject;`
pub fn get_set_dummy_static_object() -> Value {
    GET_SET_DUMMY_STATIC_OBJECT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn get_static_object(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Ok(get_set_dummy_static_object())
}

/// `GetSetDummy::setStaticObject($object)`: `self::$staticObject = $object;`
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn set_static_object(_: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    *GET_SET_DUMMY_STATIC_OBJECT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = args[0].clone();
    Ok(Value::Null)
}

/// `throw new \TypeError('intentional getter failure');`
fn intentional_getter_failure(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Err(Thrown::new("TypeError", "intentional getter failure", 0))
}

/// `$this->setFoo($foo);`
fn set_foo_from_constructor(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    this.call("setFoo", &args[..1])?;
    Ok(Value::Null)
}

/// `throw new \RuntimeException('__call should not be called. Called with: '.$key);`
fn magic_call_not_called(_: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    let key = ops::concat(
        &Value::from("__call should not be called. Called with: "),
        &args[0],
    )?;
    Err(runtime_exception(
        &key.as_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
    ))
}

/// `VirtualPropertiesDummy::$readOnly { get => strtoupper($this->name); }`
fn upper_name(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    let name = ops::to_string(&this.get("name")?)?;
    Ok(Value::from(name.to_string_lossy().to_ascii_uppercase()))
}

/// `VirtualPropertiesDummy::$writeOnly { set (string $value) { $this->name = $value; } }`
fn set_name(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    this.set("name", args[0].clone())?;
    Ok(Value::Null)
}

/// `get => null;`
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn return_null(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Ok(Value::Null)
}

/// `get => 'secret';`
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn return_secret(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Ok(Value::from("secret"))
}

/// `get => 'virtual';`
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn return_virtual(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Ok(Value::from("virtual"))
}

/// `$this->occurredOn = new \DateTimeImmutable();`
fn occurred_now(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    let now = php2rs_compatibility_tools::date::DateTimeImmutable::new("now", None)
        .map_err(|e| Thrown::new(e.class(), e.message(), 0))?;
    this.set("occurredOn", Value::new_object(now))?;
    Ok(Value::Null)
}

/// `LazyObjectInner::__get($name)`: `'foo'` reads as 123, written first.
fn lazy_object_inner_get(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    if args[0] == Value::from("foo") {
        this.set("foo", Value::Int(123))?;
        return Ok(Value::Int(123));
    }
    Ok(Value::Null)
}

/// `return 'foo' === $name;`
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn name_is_foo(_: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    Ok(Value::Bool(args[0] == Value::from("foo")))
}

/// `return 'foo';`
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn return_foo(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Ok(Value::from("foo"))
}

/// `SerializerConstructorTypeConversionDummy::__construct(string $attributes = '')`.
fn constructor_type_conversion(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    let list = match args[0].as_string() {
        Some(text) if args[0].is_truthy() => php2rs_compatibility_tools::value::PhpArray::list(
            text.as_bytes()
                .split(|b| *b == b',')
                .map(|part| Value::String(part.into())),
        ),
        _ => php2rs_compatibility_tools::value::PhpArray::new(),
    };
    this.set("attributes", Value::Array(list))?;
    Ok(Value::Null)
}

/// `return !\in_array($attribute, $this->attributes, true);`
fn is_attribute_allowed(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    let attributes = this.get("attributes")?;
    let found = attributes
        .as_array()
        .is_some_and(|list| list.values().any(|v| v == &args[0]));
    Ok(Value::Bool(!found))
}

/// `throw new NotNormalizableValueException('Custom exception message');`
fn throw_not_normalizable(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Err(Thrown::new(
        "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException",
        "Custom exception message",
        0,
    ))
}

/// `iterator_to_array($items)`.
fn iterator_to_array(items: &Value) -> Result<php2rs_compatibility_tools::value::PhpArray, Thrown> {
    let mut array = php2rs_compatibility_tools::value::PhpArray::new();
    for (key, value) in php2rs_rustfony_serializer::php::iterate(items)? {
        let key = php2rs_compatibility_tools::value::Key::from_value(&key).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                "Cannot access offset of type array on array",
                0,
            )
        })?;
        array.insert(key, value);
    }
    Ok(array)
}

/// `DummyWithIterableOfDtos::__construct(iterable $items)`: `$this->items =
/// iterator_to_array((static function () use ($items) { yield from $items;
/// })());`
fn iterable_of_dtos_construct(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    this.set("items", Value::Array(iterator_to_array(&args[0])?))?;
    Ok(Value::Null)
}

/// `DummyWithArrayObjectOfDtos::__construct(iterable $items)`: `$this->items =
/// new \ArrayObject(iterator_to_array($items));`
fn array_object_of_dtos_construct(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    let items =
        php2rs_compatibility_tools::value::object::ArrayObject::new(iterator_to_array(&args[0])?);
    this.set("items", Value::new_object(items))?;
    Ok(Value::Null)
}

/// `$sibling = new $class(); $this->sibling0 = $this->sibling1 = $this->sibling2 = $sibling;`
fn siblings(this: &This<'_>, class: &str) -> Result<Value, Thrown> {
    let sibling = Value::Object(super::try_new(&format!("{}{class}", super::FIXTURES), &[])?);
    for name in ["sibling0", "sibling1", "sibling2"] {
        this.set(name, sibling.clone())?;
    }
    Ok(Value::Null)
}

/// `Baz::__construct(array $list)`: `$this->list = new DummyList($list);`
fn baz_construct(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    let list = super::try_new(&format!("{}DummyList", super::TESTS), &args[..1])?;
    this.set("list", Value::Object(list))?;
    Ok(Value::Null)
}

/// `DummyList::__construct(array $list)`: `$this->list = $list;
/// $this->setFlags(\ArrayObject::STD_PROP_LIST);` The flag changes
/// nothing the serializer reads (PHP no longer uses it), so it is not kept.
fn dummy_list_construct(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    this.set("list", args[0].clone())?;
    Ok(Value::Null)
}

/// `DummyList::count()`: `return \count($this->list);`
fn dummy_list_count(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    let list = this.get("list")?;
    let count = list
        .as_array()
        .map_or(0, php2rs_compatibility_tools::value::PhpArray::len);
    Ok(Value::Int(i64::try_from(count).unwrap_or(i64::MAX)))
}

/// `DummyList::getIterator()`: `return new \ArrayIterator($this->list);`
fn dummy_list_get_iterator(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    let list = this.get("list")?;
    let array = list.as_array().cloned().unwrap_or_default();
    Ok(Value::new_object(
        php2rs_compatibility_tools::value::object::ArrayIterator::new(array),
    ))
}

fn sibling_holder_construct(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    siblings(this, "Sibling")
}

fn property_sibling_holder_construct(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    siblings(this, "PropertySibling")
}

/// `return $this->buz.' Rocks';`
fn buz_for_export(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    ops::concat(&this.get("buz")?, &Value::from(" Rocks"))
}

/// `$this->{$property}[$name] = $value;`
fn set_entry(this: &This<'_>, property: &str, args: &[Value]) -> Result<Value, Thrown> {
    let mut entries = this.get(property)?.as_array().cloned().unwrap_or_default();
    let key = php2rs_compatibility_tools::value::Key::from_value(&args[0])
        .unwrap_or_else(|| php2rs_compatibility_tools::value::Key::from(""));
    entries.insert(key, args[1].clone());
    this.set(property, Value::Array(entries))?;
    Ok(Value::Null)
}

/// `return $this->{$property}[$name] ?? null;`
fn get_entry(this: &This<'_>, property: &str, args: &[Value]) -> Result<Value, Thrown> {
    let entries = this.get(property)?;
    Ok(php2rs_compatibility_tools::value::Key::from_value(&args[0])
        .and_then(|key| entries.as_array().and_then(|a| a.get(&key).cloned()))
        .unwrap_or(Value::Null))
}

fn params_set(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    set_entry(this, "params", args)
}

fn params_get(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    get_entry(this, "params", args)
}

/// `return true;`
#[expect(clippy::unnecessary_wraps, reason = "a method body returns a Result")]
fn return_true(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Ok(Value::Bool(true))
}

/// `return '' !== $this->published;`
fn published_not_empty(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Ok(Value::Bool(this.get("published")? != Value::from("")))
}

/// `return 'Hello i am '.$this->getName();`
fn hello_name(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    ops::concat(&Value::from("Hello i am "), &this.call("getName", &[])?)
}

/// `return $this->name === $test->getName();`
fn is_equal_to_name(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    let other = match &args[0] {
        Value::Object(other) => super::call(other, "getName", &[]),
        _ => Value::Null,
    };
    Ok(Value::Bool(this.get("name")? == other))
}

/// `new $class($items)`: a collection class of the tests that extends
/// `ArrayObject`.
fn collection(class: &str, items: &[Value]) -> Result<Value, Thrown> {
    let class = super::class(&format!("Normalizer\\{class}"));
    super::try_new(&class, items).map(Value::Object)
}

/// `$this->items = new DummyDtoCollection();`
fn empty_dto_collection(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    this.set("items", collection("DummyDtoCollection", &[])?)?;
    Ok(Value::Null)
}

/// `$this->items = new DummyDtoCollection($items);`
fn dto_collection_of_items(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    this.set("items", collection("DummyDtoCollection", &args[..1])?)?;
    Ok(Value::Null)
}

/// `$this->items = null === $items ? null : new DummyDtoCollection($items);`
fn nullable_dto_collection(this: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    if args[0].is_null() {
        this.set("items", Value::Null)?;
        return Ok(Value::Null);
    }
    dto_collection_of_items(this, args)
}

/// `$this->items = new ConcreteDummyCollection();`
fn empty_concrete_collection(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    this.set("items", collection("ConcreteDummyCollection", &[])?)?;
    Ok(Value::Null)
}

/// `DummyWithNamedConstructors::fromItem(DummyDtoItem $value)`: `$dummy =
/// new self(new DummyChildWithConstructor('')); $dummy->value = $value;
/// return $dummy;`
fn from_item(_: &This<'_>, args: &[Value]) -> Result<Value, Thrown> {
    let child = collection("DummyChildWithConstructor", &[Value::from("")])?;
    let dummy = collection("DummyWithNamedConstructors", &[child])?;
    if let Value::Object(object) = &dummy {
        php2rs_compatibility_tools::value::reflection::engine::write_property(
            object,
            "value",
            args[0].clone(),
        )?;
    }
    Ok(dummy)
}

/// The bodies by `lower-case class::lower-case method`, the class under
/// `Tests\`.
/// `StaticConstructorDummy::create($foo)`: `$dummy = new self();
/// $dummy->quz = $foo; return $dummy;`
fn static_constructor_dummy_create(_: &This<'_>, arguments: &[Value]) -> Result<Value, Thrown> {
    // `new self()` runs the private constructor, which does nothing
    let dummy = php2rs_rustfony_serializer::php::new_instance_without_constructor(
        &super::fixture("StaticConstructorDummy"),
    )?;
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &dummy,
        "quz",
        arguments.first().cloned().unwrap_or(Value::Null),
    )?;
    Ok(Value::Object(dummy))
}

pub fn bodies() -> HashMap<String, RustBody> {
    let list: Vec<(&str, &str, RustBody)> = vec![
        (
            "Normalizer\\Features\\ObjectDummy",
            "getFooBar",
            foo_dot_bar,
        ),
        (
            "Normalizer\\Features\\ObjectDummy",
            "otherMethod",
            other_method,
        ),
        (
            "Normalizer\\ObjectConstructorDummy",
            "otherMethod",
            other_method,
        ),
        (
            "Normalizer\\ObjectConstructorOptionalArgsDummy",
            "otherMethod",
            other_method,
        ),
        (
            "Normalizer\\ObjectConstructorArgsWithDefaultValueDummy",
            "otherMethod",
            other_method,
        ),
        ("Normalizer\\GetSetDummy", "getFooBar", foo_dot_bar),
        ("Normalizer\\GetSetDummy", "otherMethod", other_method),
        ("Normalizer\\GetSetDummy", "getPrivate", get_private),
        (
            "Normalizer\\GetSetDummy",
            "getStaticObject",
            get_static_object,
        ),
        (
            "Normalizer\\GetSetDummy",
            "setStaticObject",
            set_static_object,
        ),
        (
            "Normalizer\\GetConstructorDummy",
            "otherMethod",
            other_method,
        ),
        (
            "Normalizer\\GetConstructorOptionalArgsDummy",
            "otherMethod",
            other_method,
        ),
        (
            "Normalizer\\GetConstructorArgsWithDefaultValueDummy",
            "otherMethod",
            other_method,
        ),
        (
            "Normalizer\\GetSetDummyWithThrowingGetter",
            "getValue",
            intentional_getter_failure,
        ),
        (
            "Normalizer\\ObjectConstructorArgsWithPrivateMutatorDummy",
            "__construct",
            set_foo_from_constructor,
        ),
        (
            "Normalizer\\ObjectWithMagicMethod",
            "__call",
            magic_call_not_called,
        ),
        (
            "Fixtures\\VirtualPropertiesDummy",
            "$readOnly::get",
            upper_name,
        ),
        (
            "Fixtures\\VirtualPropertiesDummy",
            "$writeOnly::set",
            set_name,
        ),
        (
            "Fixtures\\VirtualPropertiesDummy",
            "$untypedNull::get",
            return_null,
        ),
        (
            "Fixtures\\VirtualPropertiesDummy",
            "$privateUntyped::get",
            return_secret,
        ),
        (
            "Fixtures\\VirtualDiscriminatorDummy",
            "$type::get",
            return_virtual,
        ),
        (
            "Normalizer\\LazyPropertyDummy",
            "__get",
            lazy_object_inner_get,
        ),
        (
            "Normalizer\\InheritedPrivatePropertyParent",
            "__construct",
            occurred_now,
        ),
        (
            "Normalizer\\LazyObjectInner",
            "__get",
            lazy_object_inner_get,
        ),
        ("Baz", "__construct", baz_construct),
        ("DummyList", "__construct", dummy_list_construct),
        ("DummyList", "count", dummy_list_count),
        ("DummyList", "getIterator", dummy_list_get_iterator),
        ("DummyNestedUnionA", "__construct", count_nested_union),
        ("DummyNestedUnionB", "__construct", count_nested_union),
        (
            "Fixtures\\RecursiveConstructorDummy",
            "__construct",
            recursive_construct,
        ),
        ("ConstructorCallsDummy", "__construct", count_construct),
        ("VariadicIntDummy", "__construct", variadic_int_construct),
        (
            "Fixtures\\RecursiveListConstructorDummy",
            "__construct",
            recursive_construct,
        ),
        (
            "Fixtures\\RecursiveVariadicConstructorDummy",
            "__construct",
            recursive_variadic_construct,
        ),
        (
            "Normalizer\\ObjectWithGroupedCollection",
            "getRole",
            first_role,
        ),
        (
            "Normalizer\\ObjectWithIgnoredCollection",
            "getRole",
            first_role,
        ),
        (
            "Fixtures\\StaticConstructorDummy",
            "create",
            static_constructor_dummy_create,
        ),
        (
            "Fixtures\\SiblingHolder",
            "__construct",
            sibling_holder_construct,
        ),
        (
            "Fixtures\\PropertySiblingHolder",
            "__construct",
            property_sibling_holder_construct,
        ),
        (
            "Fixtures\\OtherSerializedNameDummy",
            "getBuzForExport",
            buz_for_export,
        ),
        (
            "Normalizer\\ObjectWithPublicPublishedPropertyAndIsser",
            "isPublished",
            published_not_empty,
        ),
        ("Normalizer\\ObjectWithMetadata", "getHello", hello_name),
        (
            "Normalizer\\ObjectWithMetadata",
            "isEqualTo",
            is_equal_to_name,
        ),
        ("Fixtures\\MagicSetDummy", "__set", params_set),
        ("Fixtures\\MagicSetDummy", "__get", params_get),
        ("Fixtures\\MagicSetDummy", "__isset", return_true),
        ("Normalizer\\LazyObjectInner", "__isset", name_is_foo),
        (
            "Normalizer\\ObjectWithGroupedMagicGetPrivateProperty",
            "__get",
            return_foo,
        ),
        (
            "Normalizer\\SerializerConstructorTypeConversionDummy",
            "__construct",
            constructor_type_conversion,
        ),
        (
            "Normalizer\\SerializerConstructorTypeConversionDummy",
            "isAttributeAllowed",
            is_attribute_allowed,
        ),
        (
            "Fixtures\\NotNormalizableDummy",
            "denormalize",
            throw_not_normalizable,
        ),
        (
            "Normalizer\\DummyWithIterableOfDtos",
            "__construct",
            iterable_of_dtos_construct,
        ),
        (
            "Normalizer\\DummyWithArrayObjectOfDtos",
            "__construct",
            array_object_of_dtos_construct,
        ),
        ("DummyNestedUnionListA", "__construct", count_nested_union),
        (
            "Normalizer\\DummyWithDummyCollectionOfDtos",
            "__construct",
            empty_dto_collection,
        ),
        (
            "Normalizer\\DummyWithDummyCollectionInterfaceOfDtos",
            "__construct",
            empty_dto_collection,
        ),
        (
            "Normalizer\\DummyWithDummyCollectionInterfaceOfScalars",
            "__construct",
            empty_dto_collection,
        ),
        (
            "Normalizer\\DummyWithDummyCollectionOfDtosAndArrayConstructor",
            "__construct",
            dto_collection_of_items,
        ),
        (
            "Normalizer\\DummyWithDummyCollectionOfDtosAndArraySetter",
            "__construct",
            empty_dto_collection,
        ),
        (
            "Normalizer\\DummyWithDummyCollectionOfDtosAndArraySetter",
            "setItems",
            dto_collection_of_items,
        ),
        (
            "Normalizer\\DummyWithNullableDummyCollectionOfDtosAndNullableArrayConstructor",
            "__construct",
            nullable_dto_collection,
        ),
        (
            "Normalizer\\DummyWithAbstractDummyCollectionOfDtos",
            "__construct",
            empty_concrete_collection,
        ),
        (
            "Normalizer\\DummyWithNamedConstructors",
            "fromItem",
            from_item,
        ),
    ];
    list.into_iter()
        .map(|(class, method, body)| {
            (
                format!("{}{class}::{method}", super::TESTS).to_ascii_lowercase(),
                body,
            )
        })
        .collect()
}
