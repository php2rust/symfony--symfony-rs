//! Port of CidrTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CidrTest.php

use php2rs_rustfony_validator::constraints::cidr::{Cidr, CidrOptions};
use php2rs_rustfony_validator::constraints::ip::Ip;
use php2rs_rustfony_validator::exception::{Class, Error};

fn options(version: &str, netmask_min: i64, netmask_max: i64) -> CidrOptions {
    CidrOptions {
        version: Some(version.to_owned()),
        netmask_min: Some(netmask_min),
        netmask_max: Some(netmask_max),
        ..CidrOptions::default()
    }
}

#[test]
fn testForAll() -> Result<(), Error> {
    let cidr = Cidr::new(CidrOptions::default())?;
    assert_eq!(cidr.version, Ip::ALL);
    assert_eq!(cidr.netmask_min, 0);
    assert_eq!(cidr.netmask_max, 128);
    Ok(())
}

#[test]
fn testForV4() -> Result<(), Error> {
    let cidr = Cidr::new(CidrOptions {
        version: Some(Ip::V4.to_owned()),
        ..CidrOptions::default()
    })?;
    assert_eq!(cidr.version, Ip::V4);
    assert_eq!(cidr.netmask_min, 0);
    assert_eq!(cidr.netmask_max, 32);
    Ok(())
}

#[test]
fn testForV6() -> Result<(), Error> {
    let cidr = Cidr::new(CidrOptions {
        version: Some(Ip::V6.to_owned()),
        ..CidrOptions::default()
    })?;
    assert_eq!(cidr.version, Ip::V6);
    assert_eq!(cidr.netmask_min, 0);
    assert_eq!(cidr.netmask_max, 128);
    Ok(())
}

#[test]
fn testWithInvalidVersion() {
    let result = Cidr::new(CidrOptions {
        version: Some("8".to_owned()),
        ..CidrOptions::default()
    });
    let Err(error) = result else {
        panic!("expected a ConstraintDefinitionException");
    };
    assert!(matches!(error.class, Class::ConstraintDefinition));
    assert_eq!(
        error.message,
        format!(
            "The option \"version\" must be one of \"{}\".",
            Ip::VERSIONS.join("\", \"")
        )
    );
}

const VALID_MIN_MAX_VALUES: [(&str, i64, i64); 6] = [
    (Ip::ALL, 0, 23),
    (Ip::ALL, 23, 120),
    (Ip::V4, 0, 5),
    (Ip::V4, 2, 10),
    (Ip::V6, 0, 43),
    (Ip::V6, 33, 100),
];

#[test]
fn testWithValidMinMaxValues() -> Result<(), Error> {
    for (ip_version, netmask_min, netmask_max) in VALID_MIN_MAX_VALUES {
        let cidr = Cidr::new(options(ip_version, netmask_min, netmask_max))?;
        assert_eq!(cidr.version, ip_version);
        assert_eq!(cidr.netmask_min, netmask_min);
        assert_eq!(cidr.netmask_max, netmask_max);
    }
    Ok(())
}

const INVALID_MIN_MAX_VALUES: [(&str, i64, i64); 12] = [
    (Ip::ALL, -1, 23),
    (Ip::ALL, 23, 130),
    (Ip::ALL, 2, -4),
    (Ip::ALL, -12, -40),
    (Ip::V4, 0, 33),
    (Ip::V4, 2, -10),
    (Ip::V4, -4, 128),
    (Ip::V4, -5, -1),
    (Ip::V6, 5, 200),
    (Ip::V6, -1, 120),
    (Ip::V6, 0, -10),
    (Ip::V6, -15, -20),
];

#[test]
fn testWithInvalidMinMaxValues() {
    for (ip_version, netmask_min, netmask_max) in INVALID_MIN_MAX_VALUES {
        let expected_max = if ip_version == Ip::V4 { 32 } else { 128 };
        let Err(error) = Cidr::new(options(ip_version, netmask_min, netmask_max)) else {
            panic!(
                "expected a ConstraintDefinitionException for {ip_version} {netmask_min} {netmask_max}"
            );
        };
        assert!(matches!(error.class, Class::ConstraintDefinition));
        assert_eq!(
            error.message,
            format!("The netmask range must be between 0 and {expected_max}.")
        );
    }
}

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("CidrDummy");

    let a: Cidr = property_constraint(&metadata, "a");
    assert_eq!(a.version, Ip::ALL);
    assert_eq!(a.netmask_min, 0);
    assert_eq!(a.netmask_max, 128);

    let b: Cidr = property_constraint(&metadata, "b");
    assert_eq!(b.version, Ip::V6);
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.netmask_min, 10);
    assert_eq!(b.netmask_max, 126);
    assert_eq!(b.base.groups(), default_groups("CidrDummy"));

    let c: Cidr = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
