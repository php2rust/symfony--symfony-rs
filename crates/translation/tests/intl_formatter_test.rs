//! IntlFormatterTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Formatter/IntlFormatterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::{Class, IntlFormatter, IntlFormatterInterface};
use rstest::rstest;

fn arguments(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, value.clone());
    }
    array
}

fn list(values: &[Value]) -> PhpArray {
    let mut array = PhpArray::new();
    for value in values {
        let _ = array.push(value.clone());
    }
    array
}

#[rstest]
#[case::data_set_0("There is one apple", "There is one apple", PhpArray::new())]
#[case::data_set_1(
    "4,560 monkeys on 123 trees make 37.073 monkeys per tree",
    "{0,number,integer} monkeys on {1,number,integer} trees make {2,number} monkeys per tree",
    list(&[Value::Int(4560), Value::Int(123), Value::Float(4560.0 / 123.0)])
)]
#[case::data_set_2("", "", PhpArray::new())]
#[case::data_set_3("There is one apple", "There is one apple", arguments(&[("apple", Value::from("pear"))]))]
#[case::data_set_4("It's one apple", "It''s one apple", PhpArray::new())]
#[case::data_set_5("One apple }", "One apple }", PhpArray::new())]
#[case::data_set_6(
    "L'utilisateur n'existe pas",
    "L'utilisateur n'existe pas",
    PhpArray::new()
)]
#[case::data_set_7("One } apple", "One '}' apple", PhpArray::new())]
fn testFormat(#[case] expected: &str, #[case] message: &str, #[case] arguments: PhpArray) {
    let formatted = IntlFormatter
        .format_intl(message.as_bytes(), "en", &arguments)
        .unwrap();
    assert_eq!(
        expected,
        String::from_utf8_lossy(formatted.as_bytes()).trim()
    );
}

#[rstest]
fn testInvalidFormat() {
    let error = IntlFormatter
        .format_intl(b"{foo", "en", &list(&[Value::Int(2)]))
        .unwrap_err();
    assert_eq!(Class::InvalidArgument.name(), error.class);
}

#[rstest]
fn testFormatWithNamedArguments() {
    let choose_message = "{gender_of_host, select,
  female {{num_guests, plural, offset:1
      =0 {{host} does not give a party.}
      =1 {{host} invites {guest} to her party.}
      =2 {{host} invites {guest} and one other person to her party.}
     other {{host} invites {guest} as one of the # people invited to her party.}}}
  male   {{num_guests, plural, offset:1
      =0 {{host} does not give a party.}
      =1 {{host} invites {guest} to his party.}
      =2 {{host} invites {guest} and one other person to his party.}
     other {{host} invites {guest} as one of the # people invited to his party.}}}
  other {{num_guests, plural, offset:1
      =0 {{host} does not give a party.}
      =1 {{host} invites {guest} to their party.}
      =2 {{host} invites {guest} and one other person to their party.}
     other {{host} invites {guest} as one of the # people invited to their party.}}}}";

    let message = IntlFormatter
        .format_intl(
            choose_message.as_bytes(),
            "en",
            &arguments(&[
                ("gender_of_host", Value::from("male")),
                ("num_guests", Value::Int(10)),
                ("host", Value::from("Fabien")),
                ("guest", Value::from("Guilherme")),
            ]),
        )
        .unwrap();

    assert_eq!(
        b"Fabien invites Guilherme as one of the 9 people invited to his party.",
        message.as_bytes()
    );
}

#[rstest]
#[case::data_set_0("Hello Fab", "Hello {name}", arguments(&[("name", Value::from("Fab"))]))]
#[case::data_set_1("Hello Fab", "Hello {name}", arguments(&[("%name%", Value::from("Fab"))]))]
#[case::data_set_2("Hello Fab", "Hello {name}", arguments(&[("{{ name }}", Value::from("Fab"))]))]
fn testPercentsAndBracketsAreTrimmed(
    #[case] expected: &str,
    #[case] message: &str,
    #[case] parameters: PhpArray,
) {
    let formatter = IntlFormatter;
    let _: &dyn IntlFormatterInterface = &formatter;
    assert_eq!(
        expected.as_bytes(),
        formatter
            .format_intl(message.as_bytes(), "en", &parameters)
            .unwrap()
            .as_bytes()
    );
}
