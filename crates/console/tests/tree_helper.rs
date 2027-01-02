//! Port of the `TreeHelper` tests.
//!
//! Upstream: symfony/console Tests/Helper/TreeHelperTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_console::exception::ConsoleError;
use php2rs_rustfony_console::helper::tree_helper::TreeHelper;
use php2rs_rustfony_console::helper::tree_node::TreeNode;
use php2rs_rustfony_console::helper::tree_style::TreeStyle;
use php2rs_rustfony_console::output::output::BufferedOutput;
use php2rs_rustfony_console::output::shared_output::SharedOutput;

/// `new BufferedOutput()`, shared with the tree.
pub(crate) struct Buffered(Arc<Mutex<BufferedOutput>>);

impl Buffered {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(BufferedOutput::new(None, false, None))))
    }

    pub(crate) fn shared(&self) -> SharedOutput {
        SharedOutput::error_output_of(self.0.clone())
    }

    /// `fetch()`.
    pub(crate) fn fetch(&self) -> String {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .fetch()
    }

    /// `normalizeLineBreaks(trim($output->fetch()))`.
    pub(crate) fn fetch_trimmed(&self) -> String {
        self.fetch()
            .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
            .to_owned()
    }
}

#[expect(clippy::expect_used, reason = "a failed render is a test failure")]
fn render(tree: &TreeHelper) {
    tree.render().expect("render");
}

#[test]
fn testRenderWithoutNode() {
    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), None, &PhpArray::new(), None);

    render(&tree);
    assert_eq!("\n", output.fetch());
}

#[test]
fn testRenderSingleNode() {
    let root_node = TreeNode::new("Root");
    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!("Root\n", output.fetch());
}

#[test]
fn testRenderTwoLevelTree() {
    let root_node = TreeNode::new("Root");
    let child1 = TreeNode::new("Child 1");
    let child2 = TreeNode::new("Child 2");

    root_node.add_child(&child1);
    root_node.add_child(&child2);

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!("Root\n├── Child 1\n└── Child 2", output.fetch_trimmed());
}

#[test]
fn testRenderThreeLevelTree() {
    let root_node = TreeNode::new("Root");
    let child1 = TreeNode::new("Child 1");
    let child2 = TreeNode::new("Child 2");
    let sub_child1 = TreeNode::new("SubChild 1");

    child1.add_child(&sub_child1);
    root_node.add_child(&child1);
    root_node.add_child(&child2);

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!(
        "Root\n├── Child 1\n│   └── SubChild 1\n└── Child 2",
        output.fetch_trimmed()
    );
}

#[test]
fn testRenderMultiLevelTree() {
    let root_node = TreeNode::new("Root");
    let child1 = TreeNode::new("Child 1");
    let child2 = TreeNode::new("Child 2");
    let sub_child1 = TreeNode::new("SubChild 1");
    let sub_child2 = TreeNode::new("SubChild 2");
    let sub_sub_child1 = TreeNode::new("SubSubChild 1");

    sub_child1.add_child(&sub_sub_child1);
    child1.add_child(&sub_child1);
    child1.add_child(&sub_child2);
    root_node.add_child(&child1);
    root_node.add_child(&child2);

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!(
        "Root\n├── Child 1\n│   ├── SubChild 1\n│   │   └── SubSubChild 1\n│   └── SubChild 2\n└── Child 2",
        output.fetch_trimmed()
    );
}

#[test]
fn testRenderSingleNodeTree() {
    let root_node = TreeNode::new("Root");
    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!("Root", output.fetch_trimmed());
}

#[test]
fn testRenderEmptyTree() {
    let root_node = TreeNode::new("Root");
    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!("Root", output.fetch_trimmed());
}

#[test]
fn testRenderDeeplyNestedTree() {
    let root_node = TreeNode::new("Root");
    let mut current = root_node.clone();
    for i in 1..=10 {
        let child = TreeNode::new(&format!("Level {i}"));
        current.add_child(&child);
        current = child;
    }

    let style = TreeStyle::new("└── ", "└── ", "", "   ", "  ", "");

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(
        output.shared(),
        Some(root_node),
        &PhpArray::new(),
        Some(style),
    );

    render(&tree);
    assert_eq!(
        concat!(
            "Root\n",
            "└── Level 1\n",
            "  └── Level 2\n",
            "    └── Level 3\n",
            "      └── Level 4\n",
            "        └── Level 5\n",
            "          └── Level 6\n",
            "            └── Level 7\n",
            "              └── Level 8\n",
            "                └── Level 9\n",
            "                  └── Level 10"
        ),
        output.fetch_trimmed()
    );
}

#[test]
fn testRenderNodeWithMultipleChildren() {
    let root_node = TreeNode::new("Root");
    let child1 = TreeNode::new("Child 1");
    let child2 = TreeNode::new("Child 2");
    let child3 = TreeNode::new("Child 3");

    root_node.add_child(&child1);
    root_node.add_child(&child2);
    root_node.add_child(&child3);

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!(
        "Root\n├── Child 1\n├── Child 2\n└── Child 3",
        output.fetch_trimmed()
    );
}

#[test]
fn testRenderNodeWithMultipleChildrenWithStringConversion() {
    let root_node = TreeNode::new("Root");

    root_node.add_child("Child 1");
    root_node.add_child("Child 2");
    root_node.add_child("Child 3");

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!(
        "Root\n├── Child 1\n├── Child 2\n└── Child 3",
        output.fetch_trimmed()
    );
}

#[test]
fn testRenderTreeWithDuplicateNodeNames() {
    let root_node = TreeNode::new("Root");
    let child1 = TreeNode::new("Child");
    let child2 = TreeNode::new("Child");
    let sub_child1 = TreeNode::new("Child");

    child1.add_child(&sub_child1);
    root_node.add_child(&child1);
    root_node.add_child(&child2);

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!(
        "Root\n├── Child\n│   └── Child\n└── Child",
        output.fetch_trimmed()
    );
}

#[test]
fn testRenderTreeWithComplexNodeNames() {
    let root_node = TreeNode::new("Root");
    let child1 = TreeNode::new("Child 1 (special)");
    let child2 = TreeNode::new("Child_2@#$");
    let sub_child1 = TreeNode::new("Node with spaces");

    child1.add_child(&sub_child1);
    root_node.add_child(&child1);
    root_node.add_child(&child2);

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    render(&tree);
    assert_eq!(
        "Root\n├── Child 1 (special)\n│   └── Node with spaces\n└── Child_2@#$",
        output.fetch_trimmed()
    );
}

#[test]
fn testRenderTreeWithCycle() {
    let root_node = TreeNode::new("Root");
    let child1 = TreeNode::new("Child 1");
    let child2 = TreeNode::new("Child 2");

    child1.add_child(&child2);
    // Create a cycle voluntarily
    child2.add_child(&child1);

    root_node.add_child(&child1);

    let output = Buffered::new();
    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);

    let error = tree.render().expect_err("LogicException");
    assert!(matches!(&error, ConsoleError::Other { class, .. } if class == "LogicException"));
}

#[test]
fn testRenderWideTree() {
    let root_node = TreeNode::new("Root");
    for i in 1..=100 {
        root_node.add_child(TreeNode::new(&format!("Child {i}")));
    }

    let output = Buffered::new();

    let tree = TreeHelper::create_tree(output.shared(), Some(root_node), &PhpArray::new(), None);
    render(&tree);

    let fetched = output.fetch_trimmed();
    let lines: Vec<&str> = fetched.split('\n').collect();
    assert_eq!(101, lines.len());
    assert_eq!("Root", lines[0]);
    assert_eq!(Some(&"└── Child 100"), lines.last());
}

#[test]
fn testCreateWithRoot() {
    let output = Buffered::new();
    let array = php_array!["child1", "child2"];

    let tree = TreeHelper::create_tree(output.shared(), Some(TreeNode::new("root")), &array, None);

    render(&tree);
    assert_eq!("root\n├── child1\n└── child2", output.fetch_trimmed());
}

#[test]
fn testCreateWithNestedArray() {
    let output = Buffered::new();
    let array = php_array![
        0 => "child1",
        "child2" => php_array![0 => "child2.1", "child2.2" => php_array!["child2.2.1"]],
        1 => "child3",
    ];

    let tree = TreeHelper::create_tree(output.shared(), Some(TreeNode::new("root")), &array, None);

    render(&tree);
    assert_eq!(
        "root\n├── child1\n├── child2\n│   ├── child2.1\n│   └── child2.2\n│       └── child2.2.1\n└── child3",
        output.fetch_trimmed()
    );
}

#[test]
fn testCreateWithoutRoot() {
    let output = Buffered::new();
    let array = php_array!["child1", "child2"];

    let tree = TreeHelper::create_tree(output.shared(), None, &array, None);

    render(&tree);
    assert_eq!("├── child1\n└── child2", output.fetch_trimmed());
}

#[test]
fn testCreateWithEmptyArray() {
    let output = Buffered::new();
    let array = PhpArray::new();

    let tree = TreeHelper::create_tree(output.shared(), None, &array, None);

    render(&tree);
    assert_eq!("", output.fetch_trimmed());
}
