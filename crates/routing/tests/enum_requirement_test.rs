//! EnumRequirementTest.php at symfony/routing a5496397cbc2be35e9fa19dd5bfccbf35ef73006.
//! Names and assertions are PHPUnit's; the data provider's sets are rstest
//! cases. The fixture enums (Tests/Fixtures/Enum) are declared in a
//! constants registry, as PHP knows them by name.
//!
//! Upstream: symfony/routing Tests/Requirement/EnumRequirementTest.php

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_routing::exception::Class;
use php2rs_rustfony_routing::requirement::{Cases, EnumRequirement};
use php2rs_rustfony_routing::route::{Arguments, Route};
use rstest::{fixture, rstest};

const TEST_INT_BACKED_ENUM: &str =
    "Symfony\\Component\\Routing\\Tests\\Fixtures\\Enum\\TestIntBackedEnum";
const TEST_STRING_BACKED_ENUM: &str =
    "Symfony\\Component\\Routing\\Tests\\Fixtures\\Enum\\TestStringBackedEnum";
const TEST_STRING_BACKED_ENUM2: &str =
    "Symfony\\Component\\Routing\\Tests\\Fixtures\\Enum\\TestStringBackedEnum2";
const TEST_UNIT_ENUM: &str = "Symfony\\Component\\Routing\\Tests\\Fixtures\\Enum\\TestUnitEnum";

/// Tests/Fixtures/Enum/*.php.
#[fixture]
fn enums() -> Registry {
    let mut registry = Registry::default();
    let backed = |class: &str, cases: [(&str, Value); 4]| {
        cases
            .into_iter()
            .map(|(name, value)| EnumCase::new(class, name, Some(value)))
            .collect::<Vec<_>>()
    };
    registry.define_enum(
        TEST_INT_BACKED_ENUM,
        backed(
            TEST_INT_BACKED_ENUM,
            [
                ("Hearts", Value::Int(10)),
                ("Diamonds", Value::Int(20)),
                ("Clubs", Value::Int(30)),
                ("Spades", Value::Int(40)),
            ],
        ),
    );
    registry.define_enum(
        TEST_STRING_BACKED_ENUM,
        backed(
            TEST_STRING_BACKED_ENUM,
            [
                ("Hearts", Value::from("hearts")),
                ("Diamonds", Value::from("diamonds")),
                ("Clubs", Value::from("clubs")),
                ("Spades", Value::from("spades")),
            ],
        ),
    );
    registry.define_enum(
        TEST_STRING_BACKED_ENUM2,
        backed(
            TEST_STRING_BACKED_ENUM2,
            [
                ("Hearts", Value::from("hearts")),
                ("Diamonds", Value::from("diamonds")),
                ("Clubs", Value::from("clubs")),
                ("Spades", Value::from("spa|des")),
            ],
        ),
    );
    registry.define_enum(
        TEST_UNIT_ENUM,
        ["Hearts", "Diamonds", "Clubs", "Spades"]
            .into_iter()
            .map(|name| EnumCase::new(TEST_UNIT_ENUM, name, None))
            .collect(),
    );
    registry
}

/// `Enum::Case`.
fn case(registry: &Registry, class: &str, name: &str) -> Value {
    registry
        .constant(&format!("{class}::{name}"))
        .unwrap()
        .clone()
}

/// `expectException(InvalidArgumentException::class)` and the message.
fn assert_invalid_argument(cases: Cases<'_>, message: &str) {
    let error = EnumRequirement::new(cases).unwrap_err();
    assert_eq!(
        (error.class(), error.message().as_bytes()),
        (Class::InvalidArgument, message.as_bytes())
    );
}

#[rstest]
fn testNotABackedEnum(enums: Registry) {
    assert_invalid_argument(
        Cases::Class(TEST_UNIT_ENUM, &enums),
        "\"Symfony\\Component\\Routing\\Tests\\Fixtures\\Enum\\TestUnitEnum\" is not a \"BackedEnum\" class.",
    );
}

#[rstest]
fn testCaseNotABackedEnum() {
    assert_invalid_argument(
        Cases::List(&[Value::from("wrong")]),
        "Case must be a \"BackedEnum\" instance, \"string\" given.",
    );
}

#[rstest]
fn testCaseFromAnotherEnum(enums: Registry) {
    assert_invalid_argument(
        Cases::List(&[
            case(&enums, TEST_STRING_BACKED_ENUM, "Diamonds"),
            case(&enums, TEST_STRING_BACKED_ENUM2, "Spades"),
        ]),
        "\"Symfony\\Component\\Routing\\Tests\\Fixtures\\Enum\\TestStringBackedEnum2::Spades\" is not a case of \"Symfony\\Component\\Routing\\Tests\\Fixtures\\Enum\\TestStringBackedEnum\".",
    );
}

/// `provideToString()`: a class name, or a list of
/// `TestStringBackedEnum` case names.
#[derive(Debug, Clone, Copy)]
enum ToStringCases {
    Class(&'static str),
    StringBackedCases(&'static [&'static str]),
}

#[rstest]
#[case::data_set_0(
    "hearts|diamonds|clubs|spades",
    ToStringCases::Class(TEST_STRING_BACKED_ENUM)
)]
#[case::data_set_1("10|20|30|40", ToStringCases::Class(TEST_INT_BACKED_ENUM))]
#[case::data_set_2("diamonds|spades", ToStringCases::StringBackedCases(&["Diamonds", "Spades"]))]
#[case::data_set_3("diamonds", ToStringCases::StringBackedCases(&["Diamonds"]))]
#[case::data_set_4(
    "hearts|diamonds|clubs|spa\\|des",
    ToStringCases::Class(TEST_STRING_BACKED_ENUM2)
)]
fn testToString(enums: Registry, #[case] expected: &str, #[case] cases: ToStringCases) {
    let list: Vec<Value>;
    let cases = match cases {
        ToStringCases::Class(class) => Cases::Class(class, &enums),
        ToStringCases::StringBackedCases(names) => {
            list = names
                .iter()
                .map(|name| case(&enums, TEST_STRING_BACKED_ENUM, name))
                .collect();
            Cases::List(&list)
        }
    };
    assert_eq!(
        EnumRequirement::new(cases)
            .unwrap()
            .as_php_string()
            .as_bytes(),
        expected.as_bytes()
    );
}

#[rstest]
fn testInRoute(enums: Registry) {
    let mut requirements = PhpArray::new();
    requirements.insert(
        "bar",
        EnumRequirement::new(Cases::Class(TEST_STRING_BACKED_ENUM, &enums))
            .unwrap()
            .into_value(),
    );
    let route = Route::with(
        "/foo/{bar}",
        Arguments {
            requirements,
            ..Arguments::default()
        },
    )
    .unwrap();
    let mut expected = PhpArray::new();
    expected.insert("bar", Value::from("hearts|diamonds|clubs|spades"));
    assert_eq!(route.requirements(), &expected);
}
