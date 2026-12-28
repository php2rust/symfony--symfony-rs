//! Port of CidrValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CidrValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_rustfony_validator::constraints::cidr::{Cidr, CidrOptions, CidrValidator};
use php2rs_rustfony_validator::constraints::ip::Ip;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

const STRINGABLE_VALUE: &str =
    "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\StringableValue";

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CidrValidator))
}

fn cidr(options: CidrOptions) -> Cidr {
    match Cidr::new(options) {
        Ok(cidr) => cidr,
        Err(error) => panic!("{error:?}"),
    }
}

/// A provider value: a string, or `new StringableValue(...)`.
#[derive(Clone, Copy)]
enum Input {
    Str(&'static str),
    Stringable(&'static str),
}

impl Input {
    fn value(self) -> Value {
        match self {
            Self::Str(string) => Value::from(string),
            Self::Stringable(string) => {
                Value::new_object(StringableObject::new(STRINGABLE_VALUE, string))
            }
        }
    }
}

fn version(version: &str) -> CidrOptions {
    CidrOptions {
        version: Some(version.to_owned()),
        ..CidrOptions::default()
    }
}

fn assert_invalid_cidr(value: &Value, constraint: &Cidr) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(value, constraint)?;
    test.build_violation("This value is not a valid CIDR notation.")
        .set_code(Cidr::INVALID_CIDR_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &cidr(CidrOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &cidr(CidrOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidConstraint() {
    let mut test = test_case();
    let result = test.validate(&Value::from("neko"), &NotNull::default_constraint());
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedType)
    ));
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(&Value::Int(123_456), &cidr(CidrOptions::default()));
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue { .. })
    ));
}

const WITH_INVALID_NETMASK: [&str; 12] = [
    "192.168.1.0/-1",
    "0.0.0.0/foobar",
    "123.45.67.178/aaa",
    "172.16.0.0//",
    "255.255.255.255/1/4",
    "224.0.0.1",
    "127.0.0.0/28c",
    "2001:0Db8:85a3:0000:0000:8A2e:0370:7334/28a",
    "fdfe:dcba:9876:ffff:fdc6:c46b:bb8f:7d4c/neko",
    "fdc6:c46b:bb8f:7d4c:fdc6:c46b:bb8f:7d4c/-8amba",
    "fdc6:c46b:bb8f:7d4c:0000:8a2e:0370:7334/-1aa",
    "fe80:0000:0000:0000:0202:b3ff:fe1e:8329/11*",
];

#[test]
fn testInvalidNetmask() -> Result<(), Error> {
    for value in WITH_INVALID_NETMASK {
        assert_invalid_cidr(&Value::from(value), &cidr(CidrOptions::default()))?;
    }
    Ok(())
}

const WITH_INVALID_IPS: [&str; 23] = [
    "0/20",
    "0.0/20",
    "0.0.0/20",
    "256.0.0.0/20",
    "0.256.0.0/21",
    "0.0.256.0/22",
    "0.0.0.256/30",
    "-1.0.0.0/15",
    "foobar/10",
    "z001:0db8:85a3:0000:0000:8a2e:0370:7334/20",
    "fe80/100",
    "fe80:8329/15",
    "fe80:::202:b3ff:fe1e:8329/128",
    "fe80::202:b3ff::fe1e:8329/48",
    "2001:0db8:85a3:0000:0000:8a2e:0370:0.0.0.0/32",
    "::0.0/32",
    "::0.0.0/32",
    "::256.0.0.0/32",
    "::0.256.0.0/32",
    "::0.0.256.0/32",
    "::0.0.0.256/32",
    "/32",
    "/128",
];

#[test]
fn testInvalidIpValue() -> Result<(), Error> {
    for value in WITH_INVALID_IPS {
        assert_invalid_cidr(&Value::from(value), &cidr(CidrOptions::default()))?;
    }
    Ok(())
}

const VALID: [(Input, &str); 29] = [
    (Input::Str("127.0.0.0/32"), Ip::ALL),
    (Input::Str("0.0.0.0/32"), Ip::V4),
    (Input::Str("10.0.0.0/24"), Ip::V4),
    (Input::Str("123.45.67.178/20"), Ip::V4),
    (Input::Str("172.16.0.0/12"), Ip::V4),
    (Input::Str("192.168.1.0/25"), Ip::V4),
    (Input::Str("224.0.0.1/10"), Ip::V4),
    (Input::Str("255.255.255.255/20"), Ip::V4),
    (Input::Str("127.0.0.0/32"), Ip::V4),
    (
        Input::Str("2001:0db8:85a3:0000:0000:8a2e:0370:7334/128"),
        Ip::V6,
    ),
    (
        Input::Str("2001:0DB8:85A3:0000:0000:8A2E:0370:7334/128"),
        Ip::V6,
    ),
    (
        Input::Str("2001:0Db8:85a3:0000:0000:8A2e:0370:7334/32"),
        Ip::V6,
    ),
    (
        Input::Str("fdfe:dcba:9876:ffff:fdc6:c46b:bb8f:7d4c/28"),
        Ip::V6,
    ),
    (
        Input::Str("fdc6:c46b:bb8f:7d4c:fdc6:c46b:bb8f:7d4c/55"),
        Ip::V6,
    ),
    (
        Input::Str("fdc6:c46b:bb8f:7d4c:0000:8a2e:0370:7334/60"),
        Ip::V6,
    ),
    (
        Input::Str("fe80:0000:0000:0000:0202:b3ff:fe1e:8329/20"),
        Ip::V6,
    ),
    (Input::Str("fe80:0:0:0:202:b3ff:fe1e:8329/4"), Ip::V6),
    (Input::Str("fe80::202:b3ff:fe1e:8329/0"), Ip::V6),
    (Input::Str("0:0:0:0:0:0:0:0/1"), Ip::V6),
    (Input::Str("::/20"), Ip::V6),
    (Input::Str("0::/120"), Ip::V6),
    (Input::Str("::0/128"), Ip::V6),
    (Input::Str("0::0/56"), Ip::V6),
    (
        Input::Str("2001:0db8:85a3:0000:0000:8a2e:0.0.0.0/128"),
        Ip::V6,
    ),
    (Input::Str("::0.0.0.0/128"), Ip::V6),
    (Input::Str("::255.255.255.255/32"), Ip::V6),
    (Input::Str("::123.45.67.178/120"), Ip::V6),
    (Input::Str("::123.45.67.178/120"), Ip::ALL),
    (Input::Stringable("::123.45.67.178/120"), Ip::ALL),
];

#[test]
fn testValidCidr() -> Result<(), Error> {
    for (input, ip_version) in VALID {
        let mut test = test_case();
        test.validate(&input.value(), &cidr(version(ip_version)))?;
        test.assert_no_violation();
    }
    Ok(())
}

const WITH_INVALID_MASKS_AND_IPS: [Input; 13] = [
    Input::Str("0.0.0.0/foobar"),
    Input::Str("123.45.67.178/aaa"),
    Input::Str("172.16.0.0//"),
    Input::Str("172.16.0.0/a/"),
    Input::Str("172.16.0.0/1/"),
    Input::Str("fe80/neko"),
    Input::Str("fe80:8329/-8"),
    Input::Str("fe80:::202:b3ff:fe1e:8329//"),
    Input::Str("fe80::202:b3ff::fe1e:8329/1/"),
    Input::Str("::0.0.0/a/"),
    Input::Str("::256.0.0.0/-1aa"),
    Input::Str("::0.256.0.0/1b"),
    Input::Stringable("::0.256.0.0/1b"),
];

#[test]
fn testInvalidIpAddressAndNetmask() -> Result<(), Error> {
    for input in WITH_INVALID_MASKS_AND_IPS {
        assert_invalid_cidr(&input.value(), &cidr(CidrOptions::default()))?;
    }
    Ok(())
}

/// `[$cidr, $maxExpected, $version, $min, $max]`.
type OutOfRange = (
    &'static str,
    i64,
    Option<&'static str>,
    Option<i64>,
    Option<i64>,
);

const OUT_OF_RANGE_NETMASK: [OutOfRange; 3] = [
    ("10.0.0.0/24", 20, Some(Ip::V4), Some(10), Some(20)),
    ("10.0.0.0/128", 32, None, None, None),
    (
        "2001:0DB8:85A3:0000:0000:8A2E:0370:7334/24",
        20,
        Some(Ip::V6),
        Some(10),
        Some(20),
    ),
];

#[test]
fn testOutOfRangeNetmask() -> Result<(), Error> {
    for (value, max_expected, ip_version, min, max) in OUT_OF_RANGE_NETMASK {
        let constraint = cidr(CidrOptions {
            version: ip_version.map(str::to_owned),
            netmask_min: min,
            netmask_max: max,
            ..CidrOptions::default()
        });
        let mut test = test_case();
        test.validate(&Value::from(value), &constraint)?;
        test.build_violation("The value of the netmask should be between {{ min }} and {{ max }}.")
            .set_parameter("{{ min }}", Value::Int(constraint.netmask_min))
            .set_parameter("{{ max }}", Value::Int(max_expected))
            .set_code(Cidr::OUT_OF_RANGE_ERROR)
            .assert_raised();
    }
    Ok(())
}

const WITH_WRONG_VERSION: [(&str, &str); 4] = [
    ("2001:0db8:85a3:0000:0000:8a2e:0370:7334/12", Ip::V4),
    ("0.0.0.0/31", Ip::V6),
    ("10.0.0.0/24", Ip::V6),
    ("2001:0db8:85a3:0000:0000:8a2e:0370:7334/13", Ip::V4),
];

#[test]
fn testWrongVersion() -> Result<(), Error> {
    for (value, ip_version) in WITH_WRONG_VERSION {
        assert_invalid_cidr(&Value::from(value), &cidr(version(ip_version)))?;
    }
    Ok(())
}

#[test]
fn testDoesNotModifyContextBetweenValidations() -> Result<(), Error> {
    let constraint = cidr(CidrOptions::default());
    let mut test = test_case();

    test.validate(&Value::from("1.2.3.4/28"), &constraint)?;
    test.assert_no_violation();

    test.validate(&Value::from("::1/64"), &constraint)?;
    test.assert_no_violation();
    Ok(())
}
