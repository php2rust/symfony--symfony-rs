//! Port of MacAddressValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/MacAddressValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::mac_address::{
    MacAddress, MacAddressOptions, MacAddressValidator,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(MacAddressValidator))
}

fn mac_address(options: MacAddressOptions) -> MacAddress {
    match MacAddress::new(options) {
        Ok(constraint) => constraint,
        Err(error) => panic!("{error:?}"),
    }
}

/// `new MacAddress(type: $type)` raises no violation for each MAC.
fn assert_valid(providers: &[&[&str]], r#type: &str) -> Result<(), Error> {
    for mac in providers.iter().flat_map(|provider| provider.iter()) {
        let mut test = test_case();
        let constraint = mac_address(MacAddressOptions {
            r#type: Some(r#type.to_owned()),
            ..MacAddressOptions::default()
        });
        test.validate(&Value::from(*mac), &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `new MacAddress('myMessage', type: $type)` raises a violation for each
/// MAC.
fn assert_invalid(providers: &[&[&str]], r#type: &str) -> Result<(), Error> {
    for mac in providers.iter().flat_map(|provider| provider.iter()) {
        let mut test = test_case();
        let constraint = mac_address(MacAddressOptions {
            message: Some("myMessage".to_owned()),
            r#type: Some(r#type.to_owned()),
            ..MacAddressOptions::default()
        });
        test.validate(&Value::from(*mac), &constraint)?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{mac}\"").as_str())
            .set_code(MacAddress::INVALID_MAC_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &mac_address(MacAddressOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &mac_address(MacAddressOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &mac_address(MacAddressOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue { .. })
    ));
}

/// `type: 666` is coerced to the string `"666"`.
#[test]
fn testInvalidValidatorType() {
    let result = MacAddress::new(MacAddressOptions {
        r#type: Some("666".to_owned()),
        ..MacAddressOptions::default()
    });
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::ConstraintDefinition)
    ));
}

const VALID_MACS: [&str; 7] = [
    "00:00:00:00:00:00",
    "00-00-00-00-00-00",
    "ff:ff:ff:ff:ff:ff",
    "ff-ff-ff-ff-ff-ff",
    "FF:FF:FF:FF:FF:FF",
    "FF-FF-FF-FF-FF-FF",
    "FFFF.FFFF.FFFF",
];

#[test]
fn testValidMac() -> Result<(), Error> {
    assert_valid(&[&VALID_MACS], MacAddress::ALL)
}

const NOT_VALID_MACS: [&str; 5] = [
    "00:00:00:00:00",
    "00:00:00:00:00:0G",
    "GG:GG:GG:GG:GG:GG",
    "GG-GG-GG-GG-GG-GG",
    "GGGG.GGGG.GGGG",
];

#[test]
fn testNotValidMac() -> Result<(), Error> {
    for mac in NOT_VALID_MACS {
        let mut test = test_case();
        test.validate(
            &Value::from(mac),
            &mac_address(MacAddressOptions::default()),
        )?;
        test.build_violation("This value is not a valid MAC address.")
            .set_parameter("{{ value }}", format!("\"{mac}\"").as_str())
            .set_code(MacAddress::INVALID_MAC_ERROR)
            .assert_raised();
    }
    Ok(())
}

const VALID_LOCAL_UNICAST_MACS: [&str; 5] = [
    "02:00:00:00:00:00",
    "16-00-00-00-00-00",
    "2a-00-00-00-00-00",
    "3e-00-00-00-00-00",
    "3E00.0000.0000",
];

const VALID_LOCAL_MULTICAST_MACS: [&str; 5] = [
    "03:00:00:00:00:00",
    "17-00-00-00-00-00",
    "2b-00-00-00-00-00",
    "3f-00-00-00-00-00",
    "3F00.0000.0000",
];

const VALID_UNIVERSAL_UNICAST_MACS: [&str; 5] = [
    "00:00:00:00:00:00",
    "14-00-00-00-00-00",
    "28-00-00-00-00-00",
    "3c-00-00-00-00-00",
    "3C00.0000.0000",
];

const VALID_UNIVERSAL_MULTICAST_MACS: [&str; 5] = [
    "01:00:00:00:00:00",
    "15-00-00-00-00-00",
    "29-00-00-00-00-00",
    "3d-00-00-00-00-00",
    "3D00.0000.0000",
];

const VALID_BROADCAST_MACS: [&str; 3] =
    ["ff:ff:ff:ff:ff:ff", "FF-ff-FF-ff-FF-ff", "fFff.ffff.fffF"];

#[test]
fn testValidAllNoBroadcastMacs() -> Result<(), Error> {
    assert_valid(
        &[
            &VALID_LOCAL_UNICAST_MACS,
            &VALID_LOCAL_MULTICAST_MACS,
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
        ],
        MacAddress::ALL_NO_BROADCAST,
    )
}

#[test]
fn testInvalidAllNoBroadcastMacs() -> Result<(), Error> {
    assert_invalid(&[&VALID_BROADCAST_MACS], MacAddress::ALL_NO_BROADCAST)
}

#[test]
fn testValidLocalMacs() -> Result<(), Error> {
    assert_valid(
        &[
            &VALID_LOCAL_UNICAST_MACS,
            &VALID_LOCAL_MULTICAST_MACS,
            &VALID_BROADCAST_MACS,
        ],
        MacAddress::LOCAL_ALL,
    )
}

#[test]
fn testInvalidLocalMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
        ],
        MacAddress::LOCAL_ALL,
    )
}

#[test]
fn testValidLocalNoBroadcastMacs() -> Result<(), Error> {
    assert_valid(
        &[&VALID_LOCAL_UNICAST_MACS, &VALID_LOCAL_MULTICAST_MACS],
        MacAddress::LOCAL_NO_BROADCAST,
    )
}

#[test]
fn testInvalidLocalNoBroadcastMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
            &VALID_BROADCAST_MACS,
        ],
        MacAddress::LOCAL_NO_BROADCAST,
    )
}

#[test]
fn testValidLocalUnicastMacs() -> Result<(), Error> {
    assert_valid(&[&VALID_LOCAL_UNICAST_MACS], MacAddress::LOCAL_UNICAST)
}

#[test]
fn testInvalidLocalUnicastMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_LOCAL_MULTICAST_MACS,
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
        ],
        MacAddress::LOCAL_UNICAST,
    )
}

#[test]
fn testValidLocalMulticastMacs() -> Result<(), Error> {
    assert_valid(
        &[&VALID_LOCAL_MULTICAST_MACS, &VALID_BROADCAST_MACS],
        MacAddress::LOCAL_MULTICAST,
    )
}

#[test]
fn testInvalidLocalMulticastMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_LOCAL_UNICAST_MACS,
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
        ],
        MacAddress::LOCAL_MULTICAST,
    )
}

#[test]
fn testValidLocalMulticastNoBroadcastMacs() -> Result<(), Error> {
    assert_valid(
        &[&VALID_LOCAL_MULTICAST_MACS],
        MacAddress::LOCAL_MULTICAST_NO_BROADCAST,
    )
}

#[test]
fn testInvalidLocalMulticastNoBroadcastMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_LOCAL_UNICAST_MACS,
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
            &VALID_BROADCAST_MACS,
        ],
        MacAddress::LOCAL_MULTICAST_NO_BROADCAST,
    )
}

#[test]
fn testValidUniversalMacs() -> Result<(), Error> {
    assert_valid(
        &[
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
        ],
        MacAddress::UNIVERSAL_ALL,
    )
}

#[test]
fn testInvalidUniversalMacs() -> Result<(), Error> {
    assert_invalid(
        &[&VALID_LOCAL_UNICAST_MACS, &VALID_LOCAL_MULTICAST_MACS],
        MacAddress::UNIVERSAL_ALL,
    )
}

#[test]
fn testValidUniversalUnicastMacs() -> Result<(), Error> {
    assert_valid(
        &[&VALID_UNIVERSAL_UNICAST_MACS],
        MacAddress::UNIVERSAL_UNICAST,
    )
}

#[test]
fn testInvalidUniversalUnicastMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_LOCAL_UNICAST_MACS,
            &VALID_LOCAL_MULTICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
        ],
        MacAddress::UNIVERSAL_UNICAST,
    )
}

#[test]
fn testValidUniversalMulticastMacs() -> Result<(), Error> {
    assert_valid(
        &[&VALID_UNIVERSAL_MULTICAST_MACS],
        MacAddress::UNIVERSAL_MULTICAST,
    )
}

#[test]
fn testInvalidUniversalMulticastMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_LOCAL_UNICAST_MACS,
            &VALID_LOCAL_MULTICAST_MACS,
            &VALID_UNIVERSAL_UNICAST_MACS,
        ],
        MacAddress::UNIVERSAL_MULTICAST,
    )
}

#[test]
fn testUnicastMacs() -> Result<(), Error> {
    assert_valid(
        &[&VALID_LOCAL_UNICAST_MACS, &VALID_UNIVERSAL_UNICAST_MACS],
        MacAddress::UNICAST_ALL,
    )
}

#[test]
fn testInvalidUnicastMacs() -> Result<(), Error> {
    assert_invalid(
        &[&VALID_LOCAL_MULTICAST_MACS, &VALID_UNIVERSAL_MULTICAST_MACS],
        MacAddress::UNICAST_ALL,
    )
}

#[test]
fn testMulticastMacs() -> Result<(), Error> {
    assert_valid(
        &[
            &VALID_LOCAL_MULTICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
            &VALID_BROADCAST_MACS,
        ],
        MacAddress::MULTICAST_ALL,
    )
}

#[test]
fn testInvalidMulticastMacs() -> Result<(), Error> {
    assert_invalid(
        &[&VALID_LOCAL_UNICAST_MACS, &VALID_UNIVERSAL_UNICAST_MACS],
        MacAddress::MULTICAST_ALL,
    )
}

#[test]
fn testMulticastNoBroadcastMacs() -> Result<(), Error> {
    assert_valid(
        &[&VALID_LOCAL_MULTICAST_MACS, &VALID_UNIVERSAL_MULTICAST_MACS],
        MacAddress::MULTICAST_NO_BROADCAST,
    )
}

#[test]
fn testInvalidMulticastNoBroadcastMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_LOCAL_UNICAST_MACS,
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_BROADCAST_MACS,
        ],
        MacAddress::MULTICAST_NO_BROADCAST,
    )
}

#[test]
fn testBroadcastMacs() -> Result<(), Error> {
    assert_valid(&[&VALID_BROADCAST_MACS], MacAddress::BROADCAST)
}

#[test]
fn testInvalidBroadcastMacs() -> Result<(), Error> {
    assert_invalid(
        &[
            &VALID_LOCAL_UNICAST_MACS,
            &VALID_LOCAL_MULTICAST_MACS,
            &VALID_UNIVERSAL_UNICAST_MACS,
            &VALID_UNIVERSAL_MULTICAST_MACS,
        ],
        MacAddress::BROADCAST,
    )
}

const VALID_MACS_WITH_WHITESPACES: [&str; 6] = [
    " 00:00:00:00:00:00",
    "\x09\x0900-00-00-00-00-00",
    "ff:ff:ff:ff:ff:ff\x0A",
    "ff-ff-ff-ff-ff-ff\x0D\x0D",
    "\x00FF:FF:FF:FF:FF:FF\x00",
    "\x0B\x0BFF-FF-FF-FF-FF-FF\x0B\x0B",
];

#[test]
fn testValidMacsWithWhitespaces() -> Result<(), Error> {
    for mac in VALID_MACS_WITH_WHITESPACES {
        let mut test = test_case();
        let constraint = mac_address(MacAddressOptions {
            normalizer: Some(Normalizer::trim()),
            ..MacAddressOptions::default()
        });
        test.validate(&Value::from(mac), &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

const INVALID_MACS: [&str; 8] = [
    "0",
    "00:00",
    "00:00:00",
    "00:00:00:00",
    "00:00:00:00:00",
    "00:00:00:00:00:000",
    "-00:00:00:00:00:00",
    "foobar",
];

#[test]
fn testInvalidMacs() -> Result<(), Error> {
    assert_invalid(&[&INVALID_MACS], MacAddress::ALL)
}
