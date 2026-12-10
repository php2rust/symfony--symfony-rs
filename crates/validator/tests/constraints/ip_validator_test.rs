//! Port of IpValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IpValidatorTest.php

use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use symfony_validator::constraints::Normalizer;
use symfony_validator::constraints::ip::{Ip, IpOptions, IpValidator};
use symfony_validator::exception::{Class, Error};
use symfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(IpValidator))
}

fn ip(options: IpOptions) -> Ip {
    match Ip::new(options) {
        Ok(ip) => ip,
        Err(error) => panic!("{error:?}"),
    }
}

fn version(version: &str) -> IpOptions {
    IpOptions {
        version: Some(version.to_owned()),
        ..IpOptions::default()
    }
}

/// `new Ip(version: $version)`, with `normalizer: 'trim'` when `trim`.
fn assert_valid(address: &str, ip_version: &str, trim: bool) -> Result<(), Error> {
    let mut test = test_case();
    let options = IpOptions {
        normalizer: trim.then(Normalizer::trim),
        ..version(ip_version)
    };
    test.validate(&Value::from(address), &ip(options))?;
    test.assert_no_violation();
    Ok(())
}

/// `new Ip(version: $version, message: 'myMessage')` raises a violation.
fn assert_invalid(address: &str, ip_version: &str) -> Result<(), Error> {
    let mut test = test_case();
    let options = IpOptions {
        message: Some("myMessage".to_owned()),
        ..version(ip_version)
    };
    test.validate(&Value::from(address), &ip(options))?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{address}\"").as_str())
        .set_code(Ip::INVALID_IP_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &ip(IpOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &ip(IpOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &ip(IpOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// PHP coerces `666` to the string `'666'`.
#[test]
fn testInvalidValidatorVersion() {
    let result = Ip::new(version("666"));
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::ConstraintDefinition)
    ));
}

#[test]
fn testValidIpV6WithWhitespacesNamed() -> Result<(), Error> {
    assert_valid(
        "\n\t2001:0db8:85a3:0000:0000:8a2e:0370:7334\r\n",
        Ip::V6,
        true,
    )
}

#[test]
fn testValidIpsV4() -> Result<(), Error> {
    for ip in VALID_IPS_V4.iter().copied() {
        assert_valid(ip, Ip::V4, false)?;
    }
    Ok(())
}

#[test]
fn testValidIpsV4WithWhitespaces() -> Result<(), Error> {
    for ip in VALID_IPS_V4_WITH_WHITESPACES.iter().copied() {
        assert_valid(ip, Ip::V4, true)?;
    }
    Ok(())
}

#[test]
fn testValidIpsV6() -> Result<(), Error> {
    for ip in VALID_IPS_V6.iter().copied() {
        assert_valid(ip, Ip::V6, false)?;
    }
    Ok(())
}

#[test]
fn testValidIpsAll() -> Result<(), Error> {
    for ip in valid_ips_all() {
        assert_valid(ip, Ip::ALL, false)?;
    }
    Ok(())
}

#[test]
fn testInvalidIpsV4() -> Result<(), Error> {
    for ip in INVALID_IPS_V4.iter().copied() {
        assert_invalid(ip, Ip::V4)?;
    }
    Ok(())
}

#[test]
fn testInvalidNoPublicIpsV4() -> Result<(), Error> {
    for ip in VALID_PUBLIC_IPS_V4.iter().copied() {
        assert_invalid(ip, Ip::V4_NO_PUBLIC)?;
    }
    Ok(())
}

#[test]
fn testValidPrivateIpsV4() -> Result<(), Error> {
    for ip in VALID_PRIVATE_IPS_V4.iter().copied() {
        assert_valid(ip, Ip::V4_ONLY_PRIVATE, false)?;
    }
    Ok(())
}

#[test]
fn testInvalidPrivateIpsV4() -> Result<(), Error> {
    for ip in VALID_PRIVATE_IPS_V4.iter().copied() {
        assert_invalid(ip, Ip::V4_NO_PRIVATE)?;
    }
    Ok(())
}

#[test]
fn testInvalidOnlyPrivateIpsV4() -> Result<(), Error> {
    for ip in invalid_private_ips_v4() {
        assert_invalid(ip, Ip::V4_ONLY_PRIVATE)?;
    }
    Ok(())
}

#[test]
fn testValidReservedIpsV4() -> Result<(), Error> {
    for ip in VALID_RESERVED_IPS_V4.iter().copied() {
        assert_valid(ip, Ip::V4_ONLY_RESERVED, false)?;
    }
    Ok(())
}

#[test]
fn testInvalidReservedIpsV4() -> Result<(), Error> {
    for ip in VALID_RESERVED_IPS_V4.iter().copied() {
        assert_invalid(ip, Ip::V4_NO_RESERVED)?;
    }
    Ok(())
}

#[test]
fn testInvalidOnlyReservedIpsV4() -> Result<(), Error> {
    for ip in invalid_reserved_ips_v4() {
        assert_invalid(ip, Ip::V4_ONLY_RESERVED)?;
    }
    Ok(())
}

#[test]
fn testInvalidPublicIpsV4() -> Result<(), Error> {
    for ip in invalid_public_ips_v4() {
        assert_invalid(ip, Ip::V4_ONLY_PUBLIC)?;
    }
    Ok(())
}

#[test]
fn testInvalidIpsV6() -> Result<(), Error> {
    for ip in INVALID_IPS_V6.iter().copied() {
        assert_invalid(ip, Ip::V6)?;
    }
    Ok(())
}

#[test]
fn testInvalidPrivateIpsV6() -> Result<(), Error> {
    for ip in INVALID_PRIVATE_IPS_V6.iter().copied() {
        assert_invalid(ip, Ip::V6_NO_PRIVATE)?;
    }
    Ok(())
}

#[test]
fn testInvalidReservedIpsV6() -> Result<(), Error> {
    for ip in INVALID_RESERVED_IPS_V6.iter().copied() {
        assert_invalid(ip, Ip::V6_NO_RESERVED)?;
    }
    Ok(())
}

#[test]
fn testInvalidPublicIpsV6() -> Result<(), Error> {
    for ip in invalid_public_ips_v6() {
        assert_invalid(ip, Ip::V6_ONLY_PUBLIC)?;
    }
    Ok(())
}

#[test]
fn testInvalidIpsAll() -> Result<(), Error> {
    for ip in invalid_ips_all() {
        assert_invalid(ip, Ip::ALL)?;
    }
    Ok(())
}

#[test]
fn testInvalidPrivateIpsAll() -> Result<(), Error> {
    for ip in invalid_private_ips_all() {
        assert_invalid(ip, Ip::ALL_NO_PRIVATE)?;
    }
    Ok(())
}

#[test]
fn testInvalidReservedIpsAll() -> Result<(), Error> {
    for ip in invalid_reserved_ips_all() {
        assert_invalid(ip, Ip::ALL_NO_RESERVED)?;
    }
    Ok(())
}

#[test]
fn testInvalidPublicIpsAll() -> Result<(), Error> {
    for ip in invalid_public_ips_all() {
        assert_invalid(ip, Ip::ALL_ONLY_PUBLIC)?;
    }
    Ok(())
}

/// `getValidIpsV4()`.
const VALID_IPS_V4: &[&str] = &[
    "0.0.0.0",
    "10.0.0.0",
    "123.45.67.178",
    "172.16.0.0",
    "192.168.1.0",
    "224.0.0.1",
    "255.255.255.255",
    "127.0.0.0",
];

/// `getValidIpsV4WithWhitespaces()`.
const VALID_IPS_V4_WITH_WHITESPACES: &[&str] = &[
    "\u{20}0.0.0.0",
    "\u{09}\u{09}10.0.0.0",
    "123.45.67.178\u{0a}",
    "172.16.0.0\u{0d}\u{0d}",
    "\u{00}192.168.1.0\u{00}",
    "\u{0b}\u{0b}224.0.0.1\u{0b}\u{0b}",
];

/// `getValidIpsV6()`.
const VALID_IPS_V6: &[&str] = &[
    "2001:0db8:85a3:0000:0000:8a2e:0370:7334",
    "2001:0DB8:85A3:0000:0000:8A2E:0370:7334",
    "2001:0Db8:85a3:0000:0000:8A2e:0370:7334",
    "fdfe:dcba:9876:ffff:fdc6:c46b:bb8f:7d4c",
    "fdc6:c46b:bb8f:7d4c:fdc6:c46b:bb8f:7d4c",
    "fdc6:c46b:bb8f:7d4c:0000:8a2e:0370:7334",
    "fe80:0000:0000:0000:0202:b3ff:fe1e:8329",
    "fe80:0:0:0:202:b3ff:fe1e:8329",
    "fe80::202:b3ff:fe1e:8329",
    "0:0:0:0:0:0:0:0",
    "::",
    "0::",
    "::0",
    "0::0",
    "2001:0db8:85a3:0000:0000:8a2e:0.0.0.0",
    "::0.0.0.0",
    "::255.255.255.255",
    "::123.45.67.178",
];

/// `getValidIpsAll()`.
fn valid_ips_all() -> impl Iterator<Item = &'static str> {
    VALID_IPS_V4
        .iter()
        .copied()
        .chain(VALID_IPS_V6.iter().copied())
}

/// `getValidPublicIpsV4()`.
const VALID_PUBLIC_IPS_V4: &[&str] = &["8.0.0.0", "90.0.0.0", "110.0.0.110"];

/// `getInvalidIpsV4()`.
const INVALID_IPS_V4: &[&str] = &[
    "0",
    "0.0",
    "0.0.0",
    "256.0.0.0",
    "0.256.0.0",
    "0.0.256.0",
    "0.0.0.256",
    "-1.0.0.0",
    "foobar",
];

/// `getValidPrivateIpsV4()`.
const VALID_PRIVATE_IPS_V4: &[&str] = &["10.0.0.0", "172.16.0.0", "192.168.1.0"];

/// `getInvalidPrivateIpsV4()`.
fn invalid_private_ips_v4() -> impl Iterator<Item = &'static str> {
    VALID_PUBLIC_IPS_V4
        .iter()
        .copied()
        .chain(VALID_RESERVED_IPS_V4.iter().copied())
}

/// `getValidReservedIpsV4()`.
const VALID_RESERVED_IPS_V4: &[&str] = &["0.0.0.0", "240.0.0.1", "255.255.255.255"];

/// `getInvalidReservedIpsV4()`.
fn invalid_reserved_ips_v4() -> impl Iterator<Item = &'static str> {
    VALID_PUBLIC_IPS_V4
        .iter()
        .copied()
        .chain(VALID_PRIVATE_IPS_V4.iter().copied())
}

/// `getInvalidPublicIpsV4()`.
fn invalid_public_ips_v4() -> impl Iterator<Item = &'static str> {
    VALID_PRIVATE_IPS_V4
        .iter()
        .copied()
        .chain(VALID_RESERVED_IPS_V4.iter().copied())
}

/// `getInvalidIpsV6()`.
const INVALID_IPS_V6: &[&str] = &[
    "z001:0db8:85a3:0000:0000:8a2e:0370:7334",
    "fe80",
    "fe80:8329",
    "fe80:::202:b3ff:fe1e:8329",
    "fe80::202:b3ff::fe1e:8329",
    "2001:0db8:85a3:0000:0000:8a2e:0370:0.0.0.0",
    "::0.0",
    "::0.0.0",
    "::256.0.0.0",
    "::0.256.0.0",
    "::0.0.256.0",
    "::0.0.0.256",
];

/// `getInvalidPrivateIpsV6()`.
const INVALID_PRIVATE_IPS_V6: &[&str] = &[
    "fdfe:dcba:9876:ffff:fdc6:c46b:bb8f:7d4c",
    "fdc6:c46b:bb8f:7d4c:fdc6:c46b:bb8f:7d4c",
    "fdc6:c46b:bb8f:7d4c:0000:8a2e:0370:7334",
];

/// `getInvalidReservedIpsV6()`.
const INVALID_RESERVED_IPS_V6: &[&str] = INVALID_IPS_V6;

/// `getInvalidPublicIpsV6()`.
fn invalid_public_ips_v6() -> impl Iterator<Item = &'static str> {
    INVALID_PRIVATE_IPS_V6
        .iter()
        .copied()
        .chain(INVALID_RESERVED_IPS_V6.iter().copied())
}

/// `getInvalidIpsAll()`.
fn invalid_ips_all() -> impl Iterator<Item = &'static str> {
    INVALID_IPS_V4
        .iter()
        .copied()
        .chain(INVALID_IPS_V6.iter().copied())
}

/// `getInvalidPrivateIpsAll()`.
fn invalid_private_ips_all() -> impl Iterator<Item = &'static str> {
    VALID_PRIVATE_IPS_V4
        .iter()
        .copied()
        .chain(INVALID_PRIVATE_IPS_V6.iter().copied())
}

/// `getInvalidReservedIpsAll()`.
fn invalid_reserved_ips_all() -> impl Iterator<Item = &'static str> {
    VALID_RESERVED_IPS_V4
        .iter()
        .copied()
        .chain(INVALID_RESERVED_IPS_V6.iter().copied())
}

/// `getInvalidPublicIpsAll()`.
fn invalid_public_ips_all() -> impl Iterator<Item = &'static str> {
    invalid_public_ips_v4().chain(invalid_public_ips_v6())
}
