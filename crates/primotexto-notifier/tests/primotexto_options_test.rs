//! Upstream: symfony/primotexto-notifier Tests/PrimotextoOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_primotexto_notifier::PrimotextoOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testPrimotextoOptions() {
    let primotexto_options = PrimotextoOptions::default()
        .campaign_date(1_714_121_739)
        .category("test_category")
        .campaign_name("test_campaign_name");

    assert_same_array(
        PhpArray::from_iter([
            ("date", Value::Int(1_714_121_739)),
            ("category", Value::from("test_category")),
            ("campaignName", Value::from("test_campaign_name")),
        ]),
        primotexto_options.to_array(),
    );
}
