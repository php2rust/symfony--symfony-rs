//! DefaultMarshallerTest.php at symfony/cache. The igbinary tests are
//! `n/a` (upstream needs the extension; this port has none).
//! `testNativeUnserializeInvalid` installs an error handler that returns
//! `false`, so PHP's standard handler runs and the notice stays the last
//! error.
//!
//! Upstream: symfony/cache Tests/Marshaller/DefaultMarshallerTest.php

use php2rs_compatibility_tools::value::error_handler::{self, E_ALL};
use php2rs_compatibility_tools::value::object::{Closure, EnumCase};
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpString, Value, php_array};
use php2rs_rustfony_cache::marshaller::{PhpException, register_enum, to_array};
use php2rs_rustfony_cache::{DefaultMarshaller, MarshallerInterface};

#[test]
fn testSerialize() {
    let marshaller = DefaultMarshaller::new(None, false).unwrap();
    let values = [
        (b"a".to_vec(), Value::Int(123)),
        (b"b".to_vec(), Closure::object(|_| Value::Null)),
    ];

    let expected = php_array!["a" => Value::String(serialize(&Value::Int(123)))];
    let (serialized, failed) = marshaller.marshall(&values).unwrap();
    assert_eq!(expected, to_array(&serialized));
    assert_eq!(vec![b"b".to_vec()], failed);
}

#[test]
fn testNativeUnserialize() {
    let marshaller = DefaultMarshaller::new(None, false).unwrap();
    assert_eq!(
        Value::Null,
        marshaller
            .unmarshall(serialize(&Value::Null).as_bytes())
            .unwrap()
    );
    assert_eq!(
        Value::Bool(false),
        marshaller
            .unmarshall(serialize(&Value::Bool(false)).as_bytes())
            .unwrap()
    );
    assert_eq!(
        Value::String(PhpString::from("")),
        marshaller
            .unmarshall(serialize(&Value::from("")).as_bytes())
            .unwrap()
    );
    assert_eq!(
        Value::Int(0),
        marshaller
            .unmarshall(serialize(&Value::Int(0)).as_bytes())
            .unwrap()
    );
}

#[test]
fn testNativeUnserializeNotFoundClass() {
    let e = DefaultMarshaller::new(None, false)
        .unwrap()
        .unmarshall(b"O:16:\"NotExistingClass\":0:{}")
        .unwrap_err();
    let e = PhpException::of(&*e).expect("a DomainException");
    assert_eq!("DomainException", e.class);
    assert_eq!("Class not found: NotExistingClass", e.message);
}

#[test]
fn testNativeUnserializeInvalid() {
    let marshaller = DefaultMarshaller::new(None, false).unwrap();
    let e = error_handler::with_handler(E_ALL, |_| Ok(false), || marshaller.unmarshall(b":::"))
        .unwrap_err();
    let e = PhpException::of(&*e).expect("a DomainException");
    assert_eq!("DomainException", e.class);
    assert_eq!("unserialize(): Error at offset 0 of 3 bytes", e.message);
}

#[test]
fn testSerializeDebug() {
    let marshaller = DefaultMarshaller::new(Some(false), true).unwrap();
    let values = [(b"a".to_vec(), Closure::object(|_| Value::Null))];

    let e = marshaller.marshall(&values).unwrap_err();
    let e = PhpException::of(&*e).expect("a ValueError");
    assert_eq!("ValueError", e.class);
}

/// PHP's bytes of the date classes and of an enum case, which PHP reads
/// back as they were (8.4.27).
#[test]
fn dates_and_enum_cases_come_back() {
    let marshaller = DefaultMarshaller::new(None, false).unwrap();
    register_enum("U", vec![EnumCase::new("U", "A", Some(Value::from("a")))]);
    for data in [
        r#"O:8:"DateTime":3:{s:4:"date";s:26:"2026-01-02 03:04:05.678000";s:13:"timezone_type";i:3;s:8:"timezone";s:13:"Europe/Berlin";}"#,
        r#"O:17:"DateTimeImmutable":3:{s:4:"date";s:26:"2026-01-02 03:04:05.000000";s:13:"timezone_type";i:1;s:8:"timezone";s:6:"+05:30";}"#,
        r#"O:17:"DateTimeImmutable":3:{s:4:"date";s:26:"2026-01-02 03:04:05.000000";s:13:"timezone_type";i:2;s:8:"timezone";s:3:"EST";}"#,
        r#"O:12:"DateTimeZone":2:{s:13:"timezone_type";i:3;s:8:"timezone";s:13:"Europe/Berlin";}"#,
        r#"E:3:"U:A";"#,
    ] {
        let value = marshaller.unmarshall(data.as_bytes()).unwrap();
        assert_eq!(serialize(&value), PhpString::from(data));
    }
}

#[test]
fn an_invalid_date_is_php_s_error() {
    let marshaller = DefaultMarshaller::new(None, false).unwrap();
    for (data, class) in [
        (r#"O:8:"DateTime":0:{}"#, "DateTime"),
        (r#"O:12:"DateTimeZone":0:{}"#, "DateTimeZone"),
        (
            r#"O:17:"DateTimeImmutable":3:{s:4:"date";s:26:"2026-01-02 03:04:05.000000";s:13:"timezone_type";i:3;s:8:"timezone";s:3:"Foo";}"#,
            "DateTimeImmutable",
        ),
    ] {
        let error = marshaller.unmarshall(data.as_bytes()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("Invalid serialization data for {class} object"))
        );
    }
}
