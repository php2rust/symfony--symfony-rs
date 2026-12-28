//! Port of ValidatorDataCollectorTest.php.
//!
//! Upstream: symfony/validator Tests/DataCollector/ValidatorDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray};
use php2rs_rustfony_validator::constraint_violation_list::ConstraintViolationList;
use php2rs_rustfony_validator::data_collector::ValidatorDataCollector;
use php2rs_rustfony_validator::validator::ValidatorInterface;
use php2rs_rustfony_validator::validator::traceable_validator::TraceableValidator;
use symfony_http_kernel::data_collector::{DataCollectorInterface, LateDataCollectorInterface};

use crate::validator::traceable_validator_test::{MockValidator, violation_stub};

fn collector_and_validator() -> (ValidatorDataCollector, Arc<TraceableValidator>) {
    let original = Arc::new(MockValidator {
        violations: ConstraintViolationList::from_violations([violation_stub(), violation_stub()]),
        ..MockValidator::default()
    });
    let validator = Arc::new(TraceableValidator::new(original, None));
    let collector = ValidatorDataCollector::new(Arc::clone(&validator));
    (collector, validator)
}

#[test]
fn testCollectsValidatorCalls() -> Result<(), Box<dyn std::error::Error>> {
    let (mut collector, validator) = collector_and_validator();

    validator.validate(&StdClass::object(PhpArray::new()), None, None)?;

    collector.late_collect();

    let calls = collector.get_calls();

    assert_eq!(calls.count()?, 1);
    assert_eq!(collector.get_violations_count(), 2);

    let Some(call) = calls.seek(&Key::Int(0)) else {
        return Err("no call 0".into());
    };

    assert!(call.isset(&Key::from("caller")));
    assert!(call.isset(&Key::from("context")));
    assert!(call.isset(&Key::from("violations")));
    let Some(violations) = call.seek(&Key::from("violations")) else {
        return Err("no violations".into());
    };
    assert_eq!(violations.count()?, 2);
    Ok(())
}

#[test]
fn testReset() -> Result<(), Box<dyn std::error::Error>> {
    let (mut collector, validator) = collector_and_validator();

    validator.validate(&StdClass::object(PhpArray::new()), None, None)?;

    collector.late_collect();
    DataCollectorInterface::reset(&mut collector);

    assert_eq!(collector.get_calls().count()?, 0);
    assert_eq!(collector.get_violations_count(), 0);
    Ok(())
}
