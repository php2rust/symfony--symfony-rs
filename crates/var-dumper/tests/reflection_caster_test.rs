//! Port of Symfony\Component\VarDumper\Tests\Caster\ReflectionCasterTest.php.
//!
//! A PHP closure is a [`ClosureObject`]: its parameters, return type,
//! declaring place and called class, as the test file declares them. A
//! reflection object is one of `reflection_objects`, built from the
//! fixture class's description (`Tests/Fixtures/*.php`); the description
//! of the internal `ReflectionClass` (testReflectionCaster) is the part
//! of it the test reads, as PHP 8.4.27 gives it.
//!
//! Upstream: symfony/var-dumper Tests/Caster/ReflectionCasterTest.php

use php2rs_compatibility_tools::value::reflection::types::Type;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_var_dumper::caster::caster::Caster;
use php2rs_rustfony_var_dumper::reflection::{ClosureObject, FunctionInfo};
use php2rs_rustfony_var_dumper::reflection_objects::{
    AttributeDescription, ClassDescription, ConstantDescription, ReflectionClassObject,
    ReflectionParameterObject, modifiers,
};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use rstest::rstest;

const TEST_CLASS: &str = "Symfony\\Component\\VarDumper\\Tests\\Caster\\ReflectionCasterTest";
const TEST_FILE: &[u8] = b"/upstream/Tests/Caster/ReflectionCasterTest.php";

/// `static function (...) {...}` declared in the test class at `line`.
fn closure(info: MethodInfo, line: i64) -> Value {
    let function = FunctionInfo::new(info).declared_at(TEST_FILE, line);
    Value::Object(new_object(ClosureObject::new(
        function,
        line,
        Some(TEST_CLASS.to_owned()),
    )))
}

fn assert_dump_matches_format(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, 0, "");
}

#[test]
fn testClosureCasterExcludingVerbosity() {
    let var = closure(
        MethodInfo::new("{closure}")
            .by_reference()
            .parameter(ParameterInfo::new("a").optional(Value::Int(5))),
        133,
    );

    VarDumperTestTrait::new().assert_dump_equals(
        &Value::from("Closure&($a = 5) { …4}"),
        &var,
        Caster::EXCLUDE_VERBOSE,
        "",
    );
}

/// The dump of `static function (): <ty> {}`.
fn assert_return_type(ty: &str) {
    assert_signature(ty, ty);
}

/// The dump of `static function (): <ty> {}`, whose signature shows
/// `shown`.
fn assert_signature(ty: &str, shown: &str) {
    let f = closure(MethodInfo::new("{closure}").returns(ty), 374);

    let expected = format!(
        "Closure(): {shown} {{\n  returnType: \"{ty}\"\n  class: \"{TEST_CLASS}\"\n  file: \"%s\"\n  line: \"%s\"\n}}"
    );
    assert_dump_matches_format(&expected, &f);
}

#[test]
fn testReturnType() {
    assert_return_type("int");
}

#[rstest]
#[case::nullable("?Symfony\\Component\\VarDumper\\Cloner\\Stub", "?Stub")]
#[case::union(
    "Symfony\\Component\\VarDumper\\Cloner\\Stub|Symfony\\Component\\VarDumper\\Cloner\\Data",
    "Stub|Data"
)]
#[case::intersection(
    "Symfony\\Component\\VarDumper\\Cloner\\ClonerInterface&Symfony\\Component\\VarDumper\\Dumper\\DataDumperInterface",
    "ClonerInterface&DataDumperInterface"
)]
#[case::dnf(
    "(Symfony\\Component\\VarDumper\\Cloner\\ClonerInterface&Symfony\\Component\\VarDumper\\Dumper\\DataDumperInterface)|null",
    "(ClonerInterface&DataDumperInterface)|null"
)]
#[case::named("Symfony\\Component\\VarDumper\\Cloner\\Stub", "Stub")]
fn testNamespacedReturnTypes(#[case] return_type: &str, #[case] signature: &str) {
    assert_signature(return_type, signature);
}

#[test]
fn testMixedReturnType() {
    assert_return_type("mixed");
}

#[test]
fn testUnionReturnType() {
    assert_return_type("int|float");
}

#[test]
fn testNullableUnionReturnType() {
    assert_return_type("int|float|null");
}

#[test]
fn testNewInInitializer() {
    let default = Value::Object(new_object(
        php2rs_compatibility_tools::value::object::StdClass::default(),
    ));
    let f = closure(
        MethodInfo::new("{closure}").parameter(ParameterInfo::new("a").optional(default)),
        515,
    );

    let expected = format!(
        "Closure($a = new stdClass) {{\n  class: \"{TEST_CLASS}\"\n  file: \"%s\"\n  line: \"%s\"\n}}"
    );
    assert_dump_matches_format(&expected, &f);
}

/// An instance of `class`, with no properties: the `$this` of a bound
/// closure.
#[derive(Debug)]
struct Instance(&'static str);

impl PhpObject for Instance {
    fn class(&self) -> &'static str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The closure of the method `name` declared in the test class from line
/// `start` to `end`.
fn method_closure(info: MethodInfo, start: i64, end: i64) -> ClosureObject {
    let name = info.name.clone();
    let function = FunctionInfo::new(info).declared_at(TEST_FILE, start);
    ClosureObject::new(function, end, Some(TEST_CLASS.to_owned())).named(&name)
}

#[test]
fn testFromCallableClosureCaster() {
    let this = Value::new_object(Instance(TEST_CLASS));
    let own =
        method_closure(MethodInfo::new("testFromCallableClosureCaster"), 106, 130).bound_to(this);
    let stub = method_closure(MethodInfo::new("stub").returns("void"), 669, 671);
    let var = Value::Array(PhpArray::list([
        Value::Object(new_object(own)),
        Value::Object(new_object(stub)),
    ]));

    assert_dump_matches_format(
        r#"array:2 [
  0 => Symfony\Component\VarDumper\Tests\Caster\ReflectionCasterTest::testFromCallableClosureCaster() {
    this: Symfony\Component\VarDumper\Tests\Caster\ReflectionCasterTest { …}
    file: "%sReflectionCasterTest.php"
    line: "%d to %d"
  }
  1 => Symfony\Component\VarDumper\Tests\Caster\ReflectionCasterTest::stub(): void {
    returnType: "void"
    file: "%sReflectionCasterTest.php"
    line: "%d to %d"
  }
]"#,
        &var,
    );
}

#[test]
fn testNullReturnType() {
    const CLASS: &str =
        "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\Php82NullStandaloneReturnType";
    let info = MethodInfo::new("foo")
        .parameter(ParameterInfo::new("bar").typed("null"))
        .returns("null");
    let function = FunctionInfo::new(info).declared_at(
        b"/upstream/Tests/Fixtures/Php82NullStandaloneReturnType.php",
        16,
    );
    let f = ClosureObject::new(function, 19, Some(CLASS.to_owned()))
        .named("foo")
        .bound_to(Value::new_object(Instance(CLASS)));

    let expected = format!(
        "{CLASS}::foo(null $bar): null {{\n  returnType: \"null\"\n  this: {CLASS} {{ …}}\n  file: \"%s\"\n  line: \"%s\"\n}}"
    );
    assert_dump_matches_format(&expected, &Value::Object(new_object(f)));
}

const FIXTURES: &str = "Symfony\\Component\\VarDumper\\Tests\\Fixtures";

fn fixture(class: &str) -> String {
    format!("{FIXTURES}\\{class}")
}

/// `static function (<parameter>) {}`'s first parameter.
fn closure_parameter(parameter: ParameterInfo) -> Value {
    let function = FunctionInfo::new(MethodInfo::new("{closure}").parameter(parameter))
        .declared_at(TEST_FILE, 160);
    Value::new_object(ReflectionParameterObject::new(function, 0))
}

#[test]
fn testReflectionParameter() {
    // function reflectionParameterFixture(?NotLoadableClass $arg1, $arg2)
    let function = FunctionInfo::new(
        MethodInfo::new("Symfony\\Component\\VarDumper\\Tests\\Caster\\reflectionParameterFixture")
            .parameter(
                ParameterInfo::new("arg1").typed(&format!("?{}", fixture("NotLoadableClass"))),
            )
            .parameter(ParameterInfo::new("arg2")),
    );
    let var = Value::new_object(ReflectionParameterObject::new(function, 0));

    assert_dump_matches_format(
        r#"ReflectionParameter {
  +name: "arg1"
  position: 0
  allowsNull: true
  typeHint: "Symfony\Component\VarDumper\Tests\Fixtures\NotLoadableClass"
}"#,
        &var,
    );
}

/// The dump of `new ReflectionParameter(static function (<ty> $a) {}, 0)`.
fn assert_parameter(ty: &str, allows_null: bool) {
    let var = closure_parameter(ParameterInfo::new("a").typed(ty));
    let allows_null = if allows_null {
        "  allowsNull: true\n"
    } else {
        ""
    };
    assert_dump_matches_format(
        &format!(
            "ReflectionParameter {{\n  +name: \"a\"\n  position: 0\n{allows_null}  typeHint: \"{}\"\n}}",
            Type::parse(ty).unwrap()
        ),
        &var,
    );
}

#[test]
fn testReflectionParameterScalar() {
    assert_parameter("int", false);
}

#[test]
fn testReflectionParameterMixed() {
    assert_parameter("mixed", true);
}

#[test]
fn testReflectionParameterUnion() {
    assert_parameter("int|float", false);
}

#[test]
fn testReflectionParameterNullableUnion() {
    assert_parameter("int|float|null", true);
}

#[test]
fn testReflectionParameterIntersection() {
    assert_parameter("\\Traversable&\\Countable", false);
}

/// `class <name> { public <ty> $a; }`.
fn typed_property_class(name: &str, ty: &str) -> ClassDescription {
    ClassDescription::new(ClassInfo::new(&fixture(name)).property(PropertyInfo::new("a").typed(ty)))
}

#[test]
fn testReflectionPropertyScalar() {
    let var = typed_property_class("ReflectionNamedTypeFixture", "int")
        .property("a")
        .unwrap();
    assert_dump_matches_format(
        r#"ReflectionProperty {
  +name: "a"
  +class: "Symfony\Component\VarDumper\Tests\Fixtures\ReflectionNamedTypeFixture"
  modifiers: "public"
}"#,
        &Value::new_object(var),
    );
}

/// `(new \ReflectionProperty(<class>, 'a'))->getType()`.
fn property_type(class: &str, ty: &str) -> Value {
    let property = typed_property_class(class, ty).property("a").unwrap();
    property.call_method("getType", &[]).unwrap().unwrap()
}

#[test]
fn testReflectionNamedType() {
    assert_dump_matches_format(
        r#"ReflectionNamedType {
  name: "int"
  allowsNull: false
  isBuiltin: true
}"#,
        &property_type("ReflectionNamedTypeFixture", "int"),
    );
}

#[test]
fn testReflectionUnionType() {
    assert_dump_matches_format(
        r#"ReflectionUnionType {
  allowsNull: false
  types: array:2 [
    0 => ReflectionNamedType {
      name: "string"
      allowsNull: false
      isBuiltin: true
    }
    1 => ReflectionNamedType {
      name: "int"
      allowsNull: false
      isBuiltin: true
    }
  ]
}"#,
        &property_type("ReflectionUnionTypeFixture", "int|string"),
    );
}

#[test]
fn testReflectionIntersectionType() {
    assert_dump_matches_format(
        r#"ReflectionIntersectionType {
  allowsNull: false
  types: array:2 [
    0 => ReflectionNamedType {
      name: "Traversable"
      allowsNull: false
      isBuiltin: false
    }
    1 => ReflectionNamedType {
      name: "Countable"
      allowsNull: false
      isBuiltin: false
    }
  ]
}"#,
        &property_type(
            "ReflectionIntersectionTypeFixture",
            "\\Traversable&\\Countable",
        ),
    );
}

#[test]
fn testReflectionUnionTypeWithIntersection() {
    assert_dump_matches_format(
        r#"ReflectionUnionType {
  allowsNull: true
  types: array:2 [
    0 => ReflectionIntersectionType {
      allowsNull: false
      types: array:2 [
        0 => ReflectionNamedType {
          name: "Traversable"
          allowsNull: false
          isBuiltin: false
        }
        1 => ReflectionNamedType {
          name: "Countable"
          allowsNull: false
          isBuiltin: false
        }
      ]
    }
    1 => ReflectionNamedType {
      name: "null"
      allowsNull: true
      isBuiltin: true
    }
  ]
}"#,
        &property_type(
            "ReflectionUnionTypeWithIntersectionFixture",
            "(\\Traversable&\\Countable)|null",
        ),
    );
}

/// `class ExtendsReflectionTypeFixture extends \ReflectionType`, whose
/// `allowsNull()` is false.
#[derive(Debug)]
struct ExtendsReflectionTypeFixture;

impl PhpObject for ExtendsReflectionTypeFixture {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\ExtendsReflectionTypeFixture"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(
            class.trim_start_matches('\\'),
            "ReflectionType" | "Stringable"
        )
    }

    fn methods(&self) -> Vec<String> {
        ["allowsNull", "isBuiltin", "__toString"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "allowsnull" | "isbuiltin" => Some(Ok(Value::Bool(false))),
            "__tostring" => Some(Ok(Value::from("fake"))),
            _ => None,
        }
    }
}

#[test]
fn testExtendsReflectionType() {
    assert_dump_matches_format(
        r"Symfony\Component\VarDumper\Tests\Fixtures\ExtendsReflectionTypeFixture {
  allowsNull: false
}",
        &Value::new_object(ExtendsReflectionTypeFixture),
    );
}

fn attribute(class: &str, arguments: &[(Option<&str>, &str)]) -> AttributeDescription {
    let mut list = PhpArray::new();
    for (name, value) in arguments {
        match name {
            Some(name) => list.insert(*name, Value::from(*value)),
            None => {
                let _ = list.push(Value::from(*value));
            }
        }
    }
    AttributeDescription::new(&fixture(class), list)
}

/// `Tests/Fixtures/LotsOfAttributes.php`.
fn lots_of_attributes() -> ClassDescription {
    let class = fixture("LotsOfAttributes");
    let info = ClassInfo::new(&class)
        .property(
            PropertyInfo::new("someProperty")
                .visibility(Visibility::Private)
                .typed("string"),
        )
        .method(
            MethodInfo::new("someMethod")
                .parameter(ParameterInfo::new("someParameter").typed("string"))
                .returns("void"),
        );
    ClassDescription::new(info)
        .modifiers(modifiers::IS_FINAL)
        .attribute(attribute("MyAttribute", &[]))
        .constant(
            ConstantDescription::new("SOME_CONSTANT", Value::from("some value"))
                .attribute(attribute("RepeatableAttribute", &[(None, "one")]))
                .attribute(attribute("RepeatableAttribute", &[(None, "two")])),
        )
        .property_attribute(
            "someProperty",
            attribute("MyAttribute", &[(None, "one"), (Some("extra"), "hello")]),
        )
        .method_attribute("someMethod", attribute("MyAttribute", &[(None, "two")]))
        .parameter_attribute(
            "someMethod",
            "someParameter",
            attribute("MyAttribute", &[(None, "three")]),
        )
        .declared_at(b"/upstream/Tests/Fixtures/LotsOfAttributes.php", 14, 30)
}

#[test]
fn testReflectionClassWithAttribute() {
    let var = Value::new_object(ReflectionClassObject(lots_of_attributes()));

    assert_dump_matches_format(
        r#"ReflectionClass {
  +name: "Symfony\Component\VarDumper\Tests\Fixtures\LotsOfAttributes"
%A  attributes: array:1 [
    0 => ReflectionAttribute {
      +name: "Symfony\Component\VarDumper\Tests\Fixtures\MyAttribute"
      arguments: []
    }
  ]
%A
}"#,
        &var,
    );
}

#[test]
fn testReflectionMethodWithAttribute() {
    let var = Value::new_object(lots_of_attributes().method("someMethod").unwrap());

    assert_dump_matches_format(
        r#"ReflectionMethod {
  +name: "someMethod"
  +class: "Symfony\Component\VarDumper\Tests\Fixtures\LotsOfAttributes"
%A  attributes: array:1 [
    0 => ReflectionAttribute {
      +name: "Symfony\Component\VarDumper\Tests\Fixtures\MyAttribute"
      arguments: array:1 [
        0 => "two"
      ]
    }
  ]
%A
}"#,
        &var,
    );
}

#[test]
fn testReflectionPropertyWithAttribute() {
    let var = Value::new_object(lots_of_attributes().property("someProperty").unwrap());

    assert_dump_matches_format(
        r#"ReflectionProperty {
  +name: "someProperty"
  +class: "Symfony\Component\VarDumper\Tests\Fixtures\LotsOfAttributes"
%A  attributes: array:1 [
    0 => ReflectionAttribute {
      +name: "Symfony\Component\VarDumper\Tests\Fixtures\MyAttribute"
      arguments: array:2 [
        0 => "one"
        "extra" => "hello"
      ]
    }
  ]
}"#,
        &var,
    );
}

#[test]
fn testReflectionClassConstantWithAttribute() {
    let var = Value::new_object(
        lots_of_attributes()
            .constant_object("SOME_CONSTANT")
            .unwrap(),
    );

    assert_dump_matches_format(
        r#"ReflectionClassConstant {
  +name: "SOME_CONSTANT"
  +class: "Symfony\Component\VarDumper\Tests\Fixtures\LotsOfAttributes"
  modifiers: "public"
  value: "some value"
  attributes: array:2 [
    0 => ReflectionAttribute {
      +name: "Symfony\Component\VarDumper\Tests\Fixtures\RepeatableAttribute"
      arguments: array:1 [
        0 => "one"
      ]
    }
    1 => ReflectionAttribute {
      +name: "Symfony\Component\VarDumper\Tests\Fixtures\RepeatableAttribute"
      arguments: array:1 [
        0 => "two"
      ]
    }
  ]
}"#,
        &var,
    );
}

#[test]
fn testReflectionParameterWithAttribute() {
    let var = Value::new_object(
        lots_of_attributes()
            .method("someMethod")
            .unwrap()
            .parameter("someParameter")
            .unwrap(),
    );

    assert_dump_matches_format(
        r#"ReflectionParameter {
  +name: "someParameter"
  position: 0
  attributes: array:1 [
    0 => ReflectionAttribute {
      +name: "Symfony\Component\VarDumper\Tests\Fixtures\MyAttribute"
      arguments: array:1 [
        0 => "three"
      ]
    }
  ]
%A
}"#,
        &var,
    );
}

/// The internal `ReflectionClass` as PHP 8.4.27 reflects it: its
/// interfaces, constants, `name` property and the first two of its
/// methods.
fn reflection_class_description() -> ClassDescription {
    let mut description = ClassDescription::new(
        ClassInfo::new("ReflectionClass")
            .implements("Stringable")
            .implements("Reflector")
            .property(PropertyInfo::new("name").typed("string"))
            .method(
                MethodInfo::new("__clone")
                    .visibility(Visibility::Private)
                    .returns("void"),
            )
            .method(
                MethodInfo::new("__construct")
                    .parameter(ParameterInfo::new("objectOrClass").typed("object|string")),
            )
            .internal(),
    )
    .internal("Reflection");
    for (name, value) in [
        ("IS_IMPLICIT_ABSTRACT", 16),
        ("IS_EXPLICIT_ABSTRACT", 64),
        ("IS_FINAL", 32),
        ("IS_READONLY", 65_536),
        ("SKIP_INITIALIZATION_ON_SERIALIZE", 8),
        ("SKIP_DESTRUCTOR", 16),
    ] {
        description = description.constant(ConstantDescription::new(name, Value::Int(value)));
    }
    description
}

#[test]
fn testReflectionCaster() {
    let var = Value::new_object(ReflectionClassObject(reflection_class_description()));

    assert_dump_matches_format(
        r#"ReflectionClass {
  +name: "ReflectionClass"
%Aimplements: array:%d [
%A]
  constants: array:%d [
    0 => ReflectionClassConstant {
      +name: "IS_IMPLICIT_ABSTRACT"
      +class: "ReflectionClass"
      modifiers: "public"
      value: 16
    }
    1 => ReflectionClassConstant {
      +name: "IS_EXPLICIT_ABSTRACT"
      +class: "ReflectionClass"
      modifiers: "public"
      value: %d
    }
    2 => ReflectionClassConstant {
      +name: "IS_FINAL"
      +class: "ReflectionClass"
      modifiers: "public"
      value: %d
    }
%A]
  properties: array:%d [
    "name" => ReflectionProperty {
%A    +name: "name"
      +class: "ReflectionClass"
%A    modifiers: "public%S"
    }
%A]
  methods: array:%d [
%A
    "__construct" => ReflectionMethod {
      +name: "__construct"
      +class: "ReflectionClass"
%A    parameters: {
        $%s: ReflectionParameter {
%A         position: 0
%A
}"#,
        &var,
    );
}
