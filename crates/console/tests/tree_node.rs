//! Port of the `TreeNode` tests.
//!
//! Upstream: symfony/console Tests/Helper/TreeNodeTest.php

use php2rs_rustfony_console::helper::tree_node::{TreeChild, TreeNode};

#[test]
fn testNodeInitialization() {
    let node = TreeNode::new("Root");
    assert_eq!("Root", node.get_value());
    assert_eq!(0, node.get_children().len());
}

#[test]
fn testAddingChildren() {
    let root = TreeNode::new("Root");
    let child = TreeNode::new("Child");

    root.add_child(&child);

    assert_eq!(1, root.get_children().len());
    assert!(child.is(&root.get_children()[0]));
}

#[test]
fn testAddingChildrenAsString() {
    let root = TreeNode::new("Root");

    root.add_child("Child 1");
    root.add_child("Child 2");

    assert_eq!(2, root.get_children().len());

    let children = root.get_children();

    assert_eq!(0, children[0].get_children().len());
    assert_eq!(0, children[1].get_children().len());

    assert_eq!("Child 1", children[0].get_value());
    assert_eq!("Child 2", children[1].get_value());
}

#[test]
fn testAddingChildrenWithGenerators() {
    let root = TreeNode::new("Root");

    root.add_child(TreeChild::callable(|| {
        vec![
            TreeNode::new("Generated Child 1"),
            TreeNode::new("Generated Child 2"),
        ]
    }));

    assert_eq!(2, root.get_children().len());

    let children = root.get_children();

    assert_eq!("Generated Child 1", children[0].get_value());
    assert_eq!("Generated Child 2", children[1].get_value());
}

#[test]
fn testRecursiveStructure() {
    let root = TreeNode::new("Root");
    let child1 = TreeNode::new("Child 1");
    let child2 = TreeNode::new("Child 2");
    let leaf1 = TreeNode::new("Leaf 1");

    child1.add_child(&leaf1);
    root.add_child(&child1);
    root.add_child(&child2);

    assert_eq!(2, root.get_children().len());
    assert!(leaf1.is(&child1.get_children()[0]));
}
