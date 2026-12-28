//! Port of symfony/json-streamer Tests/DataModel/Write/ObjectNodeTest.php.
//!
//! Upstream: symfony/json-streamer Tests/DataModel/Write/ObjectNodeTest.php

use php2rs_compatibility_tools::value::Key;
use php2rs_rustfony_json_streamer::data_model::write::Node;
use symfony_type_info::Type;

const SELF_CLASS: &str =
    "Symfony\\Component\\JsonStreamer\\Tests\\DataModel\\Write\\ObjectNodeTest";

#[test]
fn testWithAccessor() {
    let properties = ["$foo->property", "$foo->method()", "function()", "$bar"]
        .into_iter()
        .enumerate()
        .map(|(i, accessor)| {
            (
                Key::Int(i64::try_from(i).unwrap()),
                Node::scalar(accessor, Type::int()),
            )
        })
        .collect();
    let object =
        Node::object("$foo", Type::object_of(SELF_CLASS), properties).with_accessor("$baz");

    assert_eq!("$baz", object.accessor());
    let Node::Object { properties, .. } = object else {
        panic!("an object node");
    };
    assert_eq!("$baz->property", properties[0].1.accessor());
    assert_eq!("$baz->method()", properties[1].1.accessor());
    assert_eq!("function()", properties[2].1.accessor());
    assert_eq!("$bar", properties[3].1.accessor());
}
