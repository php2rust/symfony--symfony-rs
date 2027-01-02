//! Port of IpValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IpValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::ip::{Ip, IpOptions, IpValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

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
fn testValidPublicIpsV4() -> Result<(), Error> {
    for ip in VALID_PUBLIC_IPS_V4.iter().copied() {
        assert_valid(ip, Ip::V4_ONLY_PUBLIC, false)?;
    }
    Ok(())
}

#[test]
fn testValidNonPrivateIpsV4() -> Result<(), Error> {
    for ip in VALID_PUBLIC_IPS_V4.iter().copied() {
        assert_valid(ip, Ip::V4_NO_PRIVATE, false)?;
    }
    Ok(())
}

#[test]
fn testValidNonReservedIpsV4() -> Result<(), Error> {
    for ip in VALID_PUBLIC_IPS_V4.iter().copied() {
        assert_valid(ip, Ip::V4_NO_RESERVED, false)?;
    }
    Ok(())
}

#[test]
fn testValidPublicIpsV6() -> Result<(), Error> {
    for ip in VALID_PUBLIC_IPS_V6.iter().copied() {
        assert_valid(ip, Ip::V6_ONLY_PUBLIC, false)?;
    }
    Ok(())
}

#[test]
fn testValidPublicIpsAll() -> Result<(), Error> {
    for ip in valid_public_ips_all() {
        assert_valid(ip, Ip::ALL_ONLY_PUBLIC, false)?;
    }
    Ok(())
}

#[test]
fn testValidNonPrivateIpsAll() -> Result<(), Error> {
    for ip in valid_public_ips_all() {
        assert_valid(ip, Ip::ALL_NO_PRIVATE, false)?;
    }
    Ok(())
}

#[test]
fn testValidNonReservedIpsAll() -> Result<(), Error> {
    for ip in valid_public_ips_all() {
        assert_valid(ip, Ip::ALL_NO_RESERVED, false)?;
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
    for ip in NON_PUBLIC_IPS_V4.iter().copied() {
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
    for ip in NON_PUBLIC_IPS_V4.iter().copied() {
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
    for ip in invalid_private_ips_v6() {
        assert_invalid(ip, Ip::V6_NO_PRIVATE)?;
    }
    Ok(())
}

#[test]
fn testInvalidReservedIpsV6() -> Result<(), Error> {
    for ip in invalid_reserved_ips_v6() {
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

#[test]
fn testValidNoPublicIpsV4() -> Result<(), Error> {
    for address in NON_PUBLIC_IPS_V4 {
        assert_valid(address, Ip::V4_NO_PUBLIC, false)?;
    }
    Ok(())
}

#[test]
fn testValidNoPublicIpsV6() -> Result<(), Error> {
    for address in NON_PUBLIC_IPS_V6 {
        assert_valid(address, Ip::V6_NO_PUBLIC, false)?;
    }
    Ok(())
}

#[test]
fn testInvalidNoPublicIpsV6() -> Result<(), Error> {
    for address in VALID_PUBLIC_IPS_V6 {
        assert_invalid(address, Ip::V6_NO_PUBLIC)?;
    }
    Ok(())
}

#[test]
fn testValidNoPublicIpsAll() -> Result<(), Error> {
    for address in non_public_ips_all() {
        assert_valid(address, Ip::ALL_NO_PUBLIC, false)?;
    }
    Ok(())
}

#[test]
fn testInvalidNoPublicIpsAll() -> Result<(), Error> {
    for address in valid_public_ips_all() {
        assert_invalid(address, Ip::ALL_NO_PUBLIC)?;
    }
    Ok(())
}

/// `getNonPublicIpsAll()`.
fn non_public_ips_all() -> impl Iterator<Item = &'static str> {
    NON_PUBLIC_IPS_V4.iter().chain(NON_PUBLIC_IPS_V6).copied()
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
const VALID_PUBLIC_IPS_V4: &[&str] = &[
    "8.8.8.8",
    "1.1.1.1",
    "123.45.67.178",
    // just outside the non-public subnets
    "100.63.255.255",
    "100.128.0.1",
    "172.32.0.1",
    "198.17.255.255",
    "198.20.0.1",
    "223.255.255.255",
];

/// `getValidPublicIpsV6()`.
const VALID_PUBLIC_IPS_V6: &[&str] = &[
    "2a01:198::1",
    "2606:4700:4700::1111",
    "2001:4860:4860::8888",
    // just outside the non-public subnets, including both edges of the
    // ones whose prefix length is not a multiple of 8
    "fbff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    "fe00::1",
    "fe7f:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    "::1:0:0:0",
    "2001:1::1",
    "2001:1:ffff:ffff:ffff:ffff:ffff:ffff",
    "2001:2:1::1",
    "2001:db7:ffff:ffff:ffff:ffff:ffff:ffff",
    "2001:db9::1",
    "2001:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    "2003::1",
    "64:ff9b::1:0:0",
    "64:ff9b:2::1",
    "100:0:0:1::",
];

/// `getValidPublicIpsAll()`.
fn valid_public_ips_all() -> impl Iterator<Item = &'static str> {
    VALID_PUBLIC_IPS_V4
        .iter()
        .chain(VALID_PUBLIC_IPS_V6)
        .copied()
}

/// `getNonPublicIpsV4()`.
const NON_PUBLIC_IPS_V4: &[&str] = &[
    // 0.0.0.0/8 "this" network, including the unspecified address
    "0.0.0.0",
    "0.1.2.3",
    "0.255.255.255",
    // 10.0.0.0/8 private use
    "10.0.0.0",
    "10.255.255.254",
    // 100.64.0.0/10 shared address space
    "100.64.0.1",
    "100.127.255.254",
    // 127.0.0.0/8 loopback
    "127.0.0.1",
    "127.255.255.254",
    // 169.254.0.0/16 link local
    "169.254.0.1",
    "169.254.255.254",
    // 172.16.0.0/12 private use
    "172.16.0.0",
    "172.31.255.254",
    // 192.0.0.0/24 IETF protocol assignments
    "192.0.0.1",
    "192.0.0.254",
    // 192.0.2.0/24 documentation TEST-NET-1
    "192.0.2.1",
    "192.0.2.254",
    // 192.88.99.0/24 6to4 relay anycast, deprecated
    "192.88.99.1",
    "192.88.99.254",
    // 192.168.0.0/16 private use
    "192.168.1.0",
    "192.168.255.254",
    // 198.18.0.0/15 benchmarking
    "198.18.0.1",
    "198.19.255.254",
    // 198.51.100.0/24 documentation TEST-NET-2
    "198.51.100.1",
    "198.51.100.254",
    // 203.0.113.0/24 documentation TEST-NET-3
    "203.0.113.1",
    "203.0.113.254",
    // 224.0.0.0/4 multicast, both edges included
    "224.0.0.0",
    "224.0.0.1",
    "239.255.255.255",
    // 240.0.0.0/4 reserved, including the broadcast address
    "240.0.0.1",
    "255.255.255.255",
];

/// `getNonPublicIpsV6()`.
const NON_PUBLIC_IPS_V6: &[&str] = &[
    // ::1/128 loopback
    "::1",
    "0:0:0:0:0:0:0:1",
    // fc00::/7 unique local address, both edges included
    "fc00::",
    "fc00::1",
    "fd00::1",
    "fdff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    // fe80::/10 link local address, both edges included
    "fe80::",
    "fe80::1",
    "febf::1",
    "febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    "fe80:0000:0000:0000:0202:b3ff:fe1e:8329",
    // fec0::/10 deprecated site local address, both edges included
    "fec0::",
    "fec0::1",
    "feff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    // ::ffff:0:0/96 IPv4-mapped
    "::ffff:127.0.0.1",
    "::ffff:7f00:1",
    "::ffff:10.0.0.1",
    "::ffff:0a00:1",
    "::ffff:172.16.0.1",
    "::ffff:192.168.1.1",
    "::ffff:8.8.8.8",
    "::ffff:0808:0808",
    "0:0:0:0:0:ffff:192.168.1.1",
    "0000:0000:0000:0000:0000:ffff:c0a8:0101",
    "::ffff:ffff:ffff",
    // ::/96 IPv4-compatible, including the unspecified address
    "::",
    "::127.0.0.1",
    "::7f00:1",
    "::10.0.0.1",
    "::0a00:1",
    "::8.8.8.8",
    "::0808:0808",
    "::ffff:ffff",
    // 2002::/16 6to4
    "2002::",
    "2002:7f00:1::",
    "2002:808:808::1",
    "2002:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    // 2001::/32 Teredo
    "2001::",
    "2001:0:1::",
    "2001:0000:4136:e378:8000:63bf:3fff:fdd2",
    "2001:0:ffff:ffff:ffff:ffff:ffff:ffff",
    // 2001:db8::/32 documentation
    "2001:db8::1",
    "2001:0db8:85a3:0000:0000:8a2e:0370:7334",
    "2001:db8:ffff:ffff:ffff:ffff:ffff:ffff",
    // 2001:2::/48 benchmarking
    "2001:2::1",
    "2001:0002:0000:1234::1",
    "2001:2:0:ffff:ffff:ffff:ffff:ffff",
    // 64:ff9b::/96 NAT64 well-known prefix
    "64:ff9b::7f00:1",
    "64:ff9b::127.0.0.1",
    "64:ff9b::8.8.8.8",
    "64:ff9b::ffff:ffff",
    // 64:ff9b:1::/48 NAT64 local-use prefix
    "64:ff9b:1::1",
    "64:ff9b:1:1234::1",
    "64:ff9b:1:ffff:ffff:ffff:ffff:ffff",
    // 100::/64 discard-only
    "100::",
    "100::1",
    "100::ffff:ffff:ffff:ffff",
    // ff00::/8 multicast
    "ff00::",
    "ff02::1",
    "ff05::1",
    "ff0e::1",
    "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
];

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
    NON_PUBLIC_IPS_V4.iter().copied()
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

/// The rows of `getInvalidPrivateIpsV6()` that are its own.
const UNIQUE_LOCAL_IPS_V6: &[&str] = &[
    "fdfe:dcba:9876:ffff:fdc6:c46b:bb8f:7d4c",
    "fdc6:c46b:bb8f:7d4c:fdc6:c46b:bb8f:7d4c",
    "fdc6:c46b:bb8f:7d4c:0000:8a2e:0370:7334",
];

/// `getInvalidPrivateIpsV6()`.
fn invalid_private_ips_v6() -> impl Iterator<Item = &'static str> {
    UNIQUE_LOCAL_IPS_V6.iter().chain(NON_PUBLIC_IPS_V6).copied()
}

/// `getInvalidReservedIpsV6()`.
fn invalid_reserved_ips_v6() -> impl Iterator<Item = &'static str> {
    INVALID_IPS_V6.iter().chain(NON_PUBLIC_IPS_V6).copied()
}

/// `getInvalidPublicIpsV6()`.
fn invalid_public_ips_v6() -> impl Iterator<Item = &'static str> {
    invalid_private_ips_v6().chain(invalid_reserved_ips_v6())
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
        .chain(invalid_private_ips_v6())
}

/// `getInvalidReservedIpsAll()`.
fn invalid_reserved_ips_all() -> impl Iterator<Item = &'static str> {
    VALID_RESERVED_IPS_V4
        .iter()
        .copied()
        .chain(invalid_reserved_ips_v6())
}

/// `getInvalidPublicIpsAll()`.
fn invalid_public_ips_all() -> impl Iterator<Item = &'static str> {
    invalid_public_ips_v4().chain(invalid_public_ips_v6())
}
