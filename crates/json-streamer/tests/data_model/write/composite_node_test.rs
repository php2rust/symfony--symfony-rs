//! Port of symfony/json-streamer Tests/DataModel/Write/CompositeNodeTest.php.
//!
//! Upstream: symfony/json-streamer Tests/DataModel/Write/CompositeNodeTest.php

use php2rs_rustfony_json_streamer::data_model::write::Node;
use symfony_type_info::Type;

use crate::support::assert_invalid_argument;

const COMPOSITE_NODE: &str = "Symfony\\Component\\JsonStreamer\\DataModel\\Write\\CompositeNode";
const SELF_CLASS: &str =
    "Symfony\\Component\\JsonStreamer\\Tests\\DataModel\\Write\\CompositeNodeTest";

#[test]
fn testCannotCreateWithOnlyOneType() {
    let error = Node::composite("$data", vec![Node::scalar("$data", Type::int())]).unwrap_err();
    assert_invalid_argument(
        &error,
        &format!("\"{COMPOSITE_NODE}\" expects at least 2 nodes."),
    );
}

#[test]
fn testCannotCreateWithCompositeNodeParts() {
    let inner = Node::composite(
        "$data",
        vec![
            Node::scalar("$data", Type::int()),
            Node::scalar("$data", Type::int()),
        ],
    )
    .unwrap();
    let error =
        Node::composite("$data", vec![inner, Node::scalar("$data", Type::int())]).unwrap_err();
    assert_invalid_argument(
        &error,
        &format!("Cannot set \"{COMPOSITE_NODE}\" as a \"{COMPOSITE_NODE}\" node."),
    );
}

#[test]
fn testSortNodesOnCreation() {
    let scalar = Node::scalar("$data", Type::int());
    let object = Node::object("$data", Type::object_of(SELF_CLASS), Vec::new());
    let collection = Node::collection(
        "$data",
        Type::list(None).unwrap(),
        Node::scalar("$data", Type::int()),
        Node::scalar("$key", Type::string()),
    );
    let composite = Node::composite(
        "$data",
        vec![scalar.clone(), object.clone(), collection.clone()],
    )
    .unwrap();
    let Node::Composite { nodes, .. } = composite else {
        panic!("a composite node");
    };
    assert_eq!(vec![collection, object, scalar], nodes);
}

#[test]
fn testWithAccessor() {
    let composite = Node::composite(
        "$data",
        vec![
            Node::scalar("$foo", Type::int()),
            Node::scalar("$bar", Type::int()),
        ],
    )
    .unwrap()
    .with_accessor("$baz");
    let Node::Composite { nodes, .. } = composite else {
        panic!("a composite node");
    };
    for node in nodes {
        assert_eq!("$baz", node.accessor());
    }
}
