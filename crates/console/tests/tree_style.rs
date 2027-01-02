//! Port of the `TreeStyle` tests.
//!
//! Upstream: symfony/console Tests/Helper/TreeStyleTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_console::helper::tree_helper::TreeHelper;
use php2rs_rustfony_console::helper::tree_node::TreeNode;
use php2rs_rustfony_console::helper::tree_style::TreeStyle;

use crate::tree_helper::Buffered;

/// `createTree($output, $style)`.
fn create_tree(output: &Buffered, style: Option<TreeStyle>) -> TreeHelper<'static> {
    let root = TreeNode::new("root");
    root.add_child(
        TreeNode::new("A")
            .add_child(TreeNode::new("A1"))
            .add_child(
                TreeNode::new("A2")
                    .add_child(
                        TreeNode::new("A2.1")
                            .add_child(TreeNode::new("A2.1.1"))
                            .add_child(TreeNode::new("A2.1.2"))
                            .clone(),
                    )
                    .clone(),
            )
            .clone(),
    )
    .add_child(
        TreeNode::new("B")
            .add_child(
                TreeNode::new("B1")
                    .add_child(TreeNode::new("B11"))
                    .add_child(TreeNode::new("B12"))
                    .clone(),
            )
            .add_child(TreeNode::new("B2"))
            .clone(),
    )
    .add_child(TreeNode::new("C"));

    TreeHelper::create_tree(output.shared(), Some(root), &PhpArray::new(), style)
}

#[expect(clippy::expect_used, reason = "a failed render is a test failure")]
fn render(output: &Buffered, style: Option<TreeStyle>) -> String {
    create_tree(output, style).render().expect("render");
    output.fetch_trimmed()
}

#[test]
fn testDefaultStyle() {
    let output = Buffered::new();

    assert_eq!(
        concat!(
            "root\n",
            "├── A\n",
            "│   ├── A1\n",
            "│   └── A2\n",
            "│       └── A2.1\n",
            "│           ├── A2.1.1\n",
            "│           └── A2.1.2\n",
            "├── B\n",
            "│   ├── B1\n",
            "│   │   ├── B11\n",
            "│   │   └── B12\n",
            "│   └── B2\n",
            "└── C"
        ),
        render(&output, None)
    );
}

#[test]
fn testBoxStyle() {
    let output = Buffered::new();

    assert_eq!(
        concat!(
            "root\n",
            "┃╸ A\n",
            "┃  ┃╸ A1\n",
            "┃  ┗╸ A2\n",
            "┃     ┗╸ A2.1\n",
            "┃        ┃╸ A2.1.1\n",
            "┃        ┗╸ A2.1.2\n",
            "┃╸ B\n",
            "┃  ┃╸ B1\n",
            "┃  ┃  ┃╸ B11\n",
            "┃  ┃  ┗╸ B12\n",
            "┃  ┗╸ B2\n",
            "┗╸ C"
        ),
        render(&output, Some(TreeStyle::r#box()))
    );
}

#[test]
fn testBoxDoubleStyle() {
    let output = Buffered::new();

    assert_eq!(
        concat!(
            "root\n",
            "╠═ A\n",
            "║  ╠═ A1\n",
            "║  ╚═ A2\n",
            "║     ╚═ A2.1\n",
            "║        ╠═ A2.1.1\n",
            "║        ╚═ A2.1.2\n",
            "╠═ B\n",
            "║  ╠═ B1\n",
            "║  ║  ╠═ B11\n",
            "║  ║  ╚═ B12\n",
            "║  ╚═ B2\n",
            "╚═ C"
        ),
        render(&output, Some(TreeStyle::box_double()))
    );
}

#[test]
fn testCompactStyle() {
    let output = Buffered::new();

    assert_eq!(
        concat!(
            "root\n",
            "├ A\n",
            "│ ├ A1\n",
            "│ └ A2\n",
            "│   └ A2.1\n",
            "│     ├ A2.1.1\n",
            "│     └ A2.1.2\n",
            "├ B\n",
            "│ ├ B1\n",
            "│ │ ├ B11\n",
            "│ │ └ B12\n",
            "│ └ B2\n",
            "└ C"
        ),
        render(&output, Some(TreeStyle::compact()))
    );
}

#[test]
fn testLightStyle() {
    let output = Buffered::new();

    assert_eq!(
        concat!(
            "root\n",
            "|-- A\n",
            "|   |-- A1\n",
            "|   `-- A2\n",
            "|       `-- A2.1\n",
            "|           |-- A2.1.1\n",
            "|           `-- A2.1.2\n",
            "|-- B\n",
            "|   |-- B1\n",
            "|   |   |-- B11\n",
            "|   |   `-- B12\n",
            "|   `-- B2\n",
            "`-- C"
        ),
        render(&output, Some(TreeStyle::light()))
    );
}

#[test]
fn testMinimalStyle() {
    let output = Buffered::new();

    assert_eq!(
        concat!(
            "root\n",
            ". A\n",
            ". . A1\n",
            ". . A2\n",
            ".   . A2.1\n",
            ".     . A2.1.1\n",
            ".     . A2.1.2\n",
            ". B\n",
            ". . B1\n",
            ". . . B11\n",
            ". . . B12\n",
            ". . B2\n",
            ". C"
        ),
        render(&output, Some(TreeStyle::minimal()))
    );
}

#[test]
fn testRoundedStyle() {
    let output = Buffered::new();

    assert_eq!(
        concat!(
            "root\n",
            "├─ A\n",
            "│  ├─ A1\n",
            "│  ╰─ A2\n",
            "│     ╰─ A2.1\n",
            "│        ├─ A2.1.1\n",
            "│        ╰─ A2.1.2\n",
            "├─ B\n",
            "│  ├─ B1\n",
            "│  │  ├─ B11\n",
            "│  │  ╰─ B12\n",
            "│  ╰─ B2\n",
            "╰─ C"
        ),
        render(&output, Some(TreeStyle::rounded()))
    );
}

#[test]
fn testCustomPrefix() {
    let style = TreeStyle::new("A ", "B ", "C ", "D ", "E ", "F ");
    let output = Buffered::new();

    assert_eq!(
        concat!(
            "root\n",
            "C A F A\n",
            "C D A F A1\n",
            "C D B F A2\n",
            "C D E B F A2.1\n",
            "C D E E A F A2.1.1\n",
            "C D E E B F A2.1.2\n",
            "C A F B\n",
            "C D A F B1\n",
            "C D D A F B11\n",
            "C D D B F B12\n",
            "C D B F B2\n",
            "C B F C"
        ),
        render(&output, Some(style))
    );
}
