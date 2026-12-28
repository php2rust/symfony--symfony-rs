//! Port of CronTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CronTest.php

use php2rs_rustfony_validator::constraints::cron::{Cron, CronOptions};
use php2rs_rustfony_validator::exception::Class;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

/// PHP's oracle has no cron-expression package, so the recorded class has
/// no serialized form; its attributes are recorded.
#[test]
fn testAttributes() {
    let metadata = load_attributes("CronDummy");

    let b: Cron = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("CronDummy"));
    assert_eq!(b.mode, Cron::MODE_HASHED);

    let c: Cron = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}

#[test]
fn testUnknownModeThrows() {
    let result = Cron::new(CronOptions {
        mode: Some("invalid".to_owned()),
        ..CronOptions::default()
    });
    assert!(matches!(
        result,
        Err(ref error) if error.class == Class::ConstraintDefinition
            && error.message.contains("The \"invalid\" validation mode is not supported.")
    ));
}
