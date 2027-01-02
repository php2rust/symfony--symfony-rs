//! Upstream: symfony/rate-limiter Tests/Policy/CalendarAlignedWindowTest.php

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_rate_limiter::policy::calendar_aligned_window::CalendarAlignedWindow;
use php2rs_rustfony_rate_limiter::state_classes::StateClasses;
use rstest::rstest;

/// The data of `testUnserializeRejectsObjectInStringSlot`, as the payload
/// of a `CalendarAlignedWindow`.
fn payload(slot: Option<&str>) -> Vec<u8> {
    let mut data = PhpArray::new();
    data.insert("i", Value::from("id"));
    data.insert("m", Value::Int(10));
    data.insert("h", Value::Int(0));
    data.insert("s", Value::from("2026-01-01T00:00:00.000000+00:00"));
    data.insert("e", Value::from("2026-02-01T00:00:00.000000+00:00"));
    data.insert("d", Value::Null);
    data.insert("a", Value::from("2026-01-01T00:00:00.000000+00:00"));
    if let Some(slot) = slot {
        let gadget = "Symfony\\Component\\RateLimiter\\Tests\\Policy\\CalendarAlignedWindowTestToStringGadget";
        data.insert(
            slot,
            Value::new_object(GenericObject::new(gadget, PhpArray::new())),
        );
    }
    let window = GenericObject::new(CalendarAlignedWindow::CLASS, data);
    serialize(&Value::new_object(window)).as_bytes().to_vec()
}

/// `provideTrampolineSlots()`. No `__toString()` can run: an object is
/// never converted.
#[rstest]
#[case::id("i")]
#[case::period_start("s")]
#[case::period_end("e")]
#[case::anchor("a")]
fn testUnserializeRejectsObjectInStringSlot(#[case] slot: &str) {
    assert!(
        StateClasses::new()
            .unserialize(&payload(Some(slot)))
            .is_none()
    );
}

/// Not upstream's: the same data without the object is accepted.
#[test]
fn the_payload_without_an_object_is_accepted() {
    assert!(StateClasses::new().unserialize(&payload(None)).is_some());
}
