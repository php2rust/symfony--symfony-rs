//! Port of symfony/json-streamer Tests/DataModel/Read/CompositeNodeTest.php.
//!
//! Upstream: symfony/json-streamer Tests/DataModel/Read/CompositeNodeTest.php

use php2rs_rustfony_json_streamer::data_model::read::Node;
use symfony_type_info::Type;

use crate::support::assert_invalid_argument;

const COMPOSITE_NODE: &str = "Symfony\\Component\\JsonStreamer\\DataModel\\Read\\CompositeNode";
const SELF_CLASS: &str =
    "Symfony\\Component\\JsonStreamer\\Tests\\DataModel\\Read\\CompositeNodeTest";

#[test]
fn testCannotCreateWithOnlyOneType() {
    let error = Node::composite(vec![Node::Scalar(Type::int())]).unwrap_err();
    assert_invalid_argument(
        &error,
        &format!("\"{COMPOSITE_NODE}\" expects at least 2 nodes."),
    );
}

#[test]
fn testCannotCreateWithCompositeNodeParts() {
    let inner =
        Node::composite(vec![Node::Scalar(Type::int()), Node::Scalar(Type::int())]).unwrap();
    let error = Node::composite(vec![inner, Node::Scalar(Type::int())]).unwrap_err();
    assert_invalid_argument(
        &error,
        &format!("Cannot set \"{COMPOSITE_NODE}\" as a \"{COMPOSITE_NODE}\" node."),
    );
}

#[test]
fn testSortNodesOnCreation() {
    let scalar = Node::Scalar(Type::int());
    let object = Node::object(Type::object_of(SELF_CLASS), Vec::new());
    let collection = Node::collection(Type::list(None).unwrap(), Node::Scalar(Type::int()));
    let dict = Node::collection(Type::dict(None).unwrap(), Node::Scalar(Type::int()));
    let composite = Node::composite(vec![
        dict.clone(),
        scalar.clone(),
        object.clone(),
        collection.clone(),
    ])
    .unwrap();
    assert_eq!(
        Node::Composite(vec![collection, dict, object, scalar]),
        composite
    );
}
