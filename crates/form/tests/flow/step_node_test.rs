//! Port of Flow/StepNodeTest.php.
//!
//! Upstream: symfony/form Tests/Flow/StepNodeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::flow::step_flow_builder::{StepFlowBuilder, StepRef};
use php2rs_rustfony_form::flow::step_flow_node::StepFlowNode;

use super::steps::{add, builder, config};
use crate::common::assert_exception;

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// A step of `createNodes()`: a name and its child steps.
struct Step(&'static str, Vec<Self>);

/// A step without child steps.
const fn leaf(name: &'static str) -> Step {
    Step(name, Vec::new())
}

/// Steps without child steps.
fn leaves(names: &[&'static str]) -> Vec<Step> {
    names.iter().map(|name| leaf(name)).collect()
}

fn build(step: Step) -> Result<StepRef> {
    let builder = builder(step.0);
    for child in step.1 {
        builder.add_step_builder(build(child)?)?;
    }
    Ok(builder)
}

/// `createNodes($steps)`.
fn create_nodes(steps: Vec<Step>) -> Result<Vec<StepFlowNode>> {
    let builders = steps.into_iter().map(build).collect::<Result<Vec<_>>>()?;
    StepFlowNode::from_config(&config(&builders)?)
}

/// `StepFlowNode::fromConfig([$name => $step->getStepConfig()])`.
fn from_builder(step: &StepRef) -> Result<Vec<StepFlowNode>> {
    StepFlowNode::from_config(&config(std::slice::from_ref(step))?)
}

/// `static fn () => $skipped`.
#[expect(clippy::unnecessary_wraps, reason = "the type of the `skip` argument")]
fn skip(skipped: bool) -> Option<Callable> {
    Some(Callable::new(move |_| Ok(Value::Bool(skipped))))
}

fn names(first: &StepFlowNode, next: fn(&StepFlowNode) -> Option<StepFlowNode>) -> Vec<String> {
    std::iter::successors(Some(first.clone()), next)
        .map(|node| node.get_name().to_owned())
        .collect()
}

/// `isGroupOrSkipped(null)`.
fn is_skipped(node: &StepFlowNode) -> Result<bool> {
    node.is_group_or_skipped(&Value::Null)
}

#[test]
fn testFlatSteps() -> Result {
    let roots = create_nodes(leaves(&["personal", "professional", "account"]))?;

    assert_eq!(3, roots.len());
    assert_eq!("personal", roots[0].get_name());
    assert_eq!("professional", roots[1].get_name());
    assert_eq!("account", roots[2].get_name());

    for root in &roots {
        assert_eq!(None, root.get_parent());
        assert_eq!(0, root.get_children().len());
    }
    Ok(())
}

#[test]
fn testNestedSteps() -> Result {
    let roots = create_nodes(vec![
        leaf("intro"),
        Step("personal", leaves(&["name", "contact"])),
        leaf("summary"),
    ])?;

    assert_eq!(3, roots.len());

    assert_eq!("intro", roots[0].get_name());
    assert_eq!(0, roots[0].get_children().len());

    let children = roots[1].get_children();
    assert_eq!("personal", roots[1].get_name());
    assert_eq!(2, children.len());
    assert_eq!("name", children[0].get_name());
    assert_eq!("contact", children[1].get_name());

    assert_eq!(Some(&roots[1]), children[0].get_parent().as_ref());
    assert_eq!(Some(&roots[1]), children[1].get_parent().as_ref());

    assert_eq!("summary", roots[2].get_name());
    assert_eq!(0, roots[2].get_children().len());
    Ok(())
}

#[test]
fn testDeepNesting() -> Result {
    let roots = create_nodes(vec![Step(
        "work",
        vec![
            leaf("company"),
            Step("position", leaves(&["title", "department"])),
        ],
    )])?;

    assert_eq!(1, roots.len());
    let work = &roots[0];
    assert_eq!("work", work.get_name());
    assert_eq!(2, work.get_children().len());

    let company = &work.get_children()[0];
    assert_eq!("company", company.get_name());
    assert_eq!(0, company.get_children().len());

    let position = &work.get_children()[1];
    let children = position.get_children();
    assert_eq!("position", position.get_name());
    assert_eq!(2, children.len());
    assert_eq!("title", children[0].get_name());
    assert_eq!("department", children[1].get_name());

    assert_eq!(Some(work), company.get_parent().as_ref());
    assert_eq!(Some(work), position.get_parent().as_ref());
    assert_eq!(Some(position), children[0].get_parent().as_ref());
    assert_eq!(Some(position), children[1].get_parent().as_ref());
    Ok(())
}

#[test]
fn testParentLinksAcrossMultipleLevels() -> Result {
    let roots = create_nodes(vec![Step(
        "root",
        vec![Step("l1", vec![Step("l2", leaves(&["l3a", "l3b"]))])],
    )])?;

    let root = &roots[0];
    let l1 = &root.get_children()[0];
    let l2 = &l1.get_children()[0];
    let l3a = &l2.get_children()[0];
    let l3b = &l2.get_children()[1];

    assert_eq!(None, root.get_parent());
    assert_eq!(Some(root), l1.get_parent().as_ref());
    assert_eq!(Some(l1), l2.get_parent().as_ref());
    assert_eq!(Some(l2), l3a.get_parent().as_ref());
    assert_eq!(Some(l2), l3b.get_parent().as_ref());

    assert_eq!(
        ["l3a", "l2", "l1", "root"].as_slice(),
        names(l3a, StepFlowNode::get_parent)
    );
    Ok(())
}

#[test]
fn testSiblingLinks() -> Result {
    let roots = create_nodes(leaves(&["a", "b", "c"]))?;

    assert_siblings(&roots);
    Ok(())
}

/// Each of three nodes has the ones beside it as siblings.
#[track_caller]
fn assert_siblings(nodes: &[StepFlowNode]) {
    assert_eq!(None, nodes[0].get_previous_sibling());
    assert_eq!(Some(&nodes[1]), nodes[0].get_next_sibling().as_ref());

    assert_eq!(Some(&nodes[0]), nodes[1].get_previous_sibling().as_ref());
    assert_eq!(Some(&nodes[2]), nodes[1].get_next_sibling().as_ref());

    assert_eq!(Some(&nodes[1]), nodes[2].get_previous_sibling().as_ref());
    assert_eq!(None, nodes[2].get_next_sibling());
}

#[test]
fn testSiblingLinksForChildren() -> Result {
    let roots = create_nodes(vec![Step("personal", leaves(&["name", "email", "phone"]))])?;

    assert_siblings(&roots[0].get_children());
    Ok(())
}

#[test]
fn testNextInTraversalDFSOrder() -> Result {
    let roots = create_nodes(vec![
        leaf("intro"),
        Step("personal", leaves(&["name", "contact"])),
        leaf("summary"),
    ])?;

    assert_eq!(
        ["intro", "personal", "name", "contact", "summary"].as_slice(),
        names(&roots[0], StepFlowNode::get_next_in_traversal)
    );
    Ok(())
}

#[test]
fn testPreviousInTraversalOrder() -> Result {
    let roots = create_nodes(vec![
        leaf("intro"),
        Step("personal", leaves(&["name", "contact"])),
        leaf("summary"),
    ])?;

    assert_eq!("summary", roots[2].get_name());
    assert_eq!(
        ["summary", "contact", "name", "personal", "intro"].as_slice(),
        names(&roots[2], StepFlowNode::get_previous_in_traversal)
    );
    Ok(())
}

#[test]
fn testNextInTraversalWithDeepNesting() -> Result {
    let roots = create_nodes(vec![
        leaf("intro"),
        Step(
            "work",
            vec![
                leaf("company"),
                Step("position", leaves(&["title", "department"])),
            ],
        ),
        leaf("summary"),
    ])?;

    assert_eq!(
        [
            "intro",
            "work",
            "company",
            "position",
            "title",
            "department",
            "summary"
        ]
        .as_slice(),
        names(&roots[0], StepFlowNode::get_next_in_traversal)
    );
    Ok(())
}

#[test]
fn testNextInTraversalFromLastNodeReturnsNull() -> Result {
    let roots = create_nodes(leaves(&["a", "b"]))?;

    assert_eq!(None, roots[1].get_next_in_traversal());
    Ok(())
}

#[test]
fn testPreviousInTraversalFromFirstNodeReturnsNull() -> Result {
    let roots = create_nodes(leaves(&["a", "b"]))?;

    assert_eq!(None, roots[0].get_previous_in_traversal());
    Ok(())
}

#[test]
fn testIsSkippedWithNullSkip() -> Result {
    let roots = create_nodes(leaves(&["step"]))?;

    assert!(roots[0].get_skip().is_none());
    assert!(!roots[0].is_group_or_skipped(&Value::from("data"))?);
    Ok(())
}

#[test]
fn testGroupNodeIsSkipped() -> Result {
    let step = builder("stepA");
    step.set_group(true)?;
    add(&step, &["stepA1", "stepA2"])?;
    let roots = from_builder(&step)?;

    assert!(roots[0].is_group());
    assert!(is_skipped(&roots[0])?);

    assert!(!is_skipped(&roots[0].get_children()[0])?);
    assert!(!is_skipped(&roots[0].get_children()[1])?);
    Ok(())
}

#[test]
fn testSkipPropagatesToChildren() -> Result {
    let step = builder("stepB");
    step.set_skip(skip(true))?;
    add(&step, &["stepB1", "stepB2"])?;
    let roots = from_builder(&step)?;

    assert!(is_skipped(&roots[0])?);
    assert!(is_skipped(&roots[0].get_children()[0])?);
    assert!(is_skipped(&roots[0].get_children()[1])?);
    Ok(())
}

#[test]
fn testSkipPropagatesAcrossMultipleLevels() -> Result {
    let step = builder("stepA");
    step.set_skip(skip(true))?;
    let child = builder("stepA1");
    add(&child, &["stepA11"])?;
    step.add_step_builder(child)?;
    let roots = from_builder(&step)?;

    assert!(is_skipped(&roots[0])?);
    let child = &roots[0].get_children()[0];
    assert!(is_skipped(child)?);
    assert!(is_skipped(&child.get_children()[0])?);
    Ok(())
}

#[test]
fn testSkipDoesNotPropagateWhenParentNotSkipped() -> Result {
    let step = builder("stepA");
    let child = builder("stepA1");
    child.set_skip(skip(true))?;
    add(&child, &["stepA11"])?;
    step.add_step_builder(child)?;
    add(&step, &["stepA2"])?;
    let roots = from_builder(&step)?;

    assert!(!is_skipped(&roots[0])?);

    let child = &roots[0].get_children()[0];
    assert!(is_skipped(child)?);
    assert!(is_skipped(&child.get_children()[0])?);

    assert!(!is_skipped(&roots[0].get_children()[1])?);
    Ok(())
}

#[test]
fn testChildSkipCannotCancelSkippedParent() -> Result {
    let step = builder("stepB");
    step.set_skip(skip(true))?;
    step.add_step("stepB1", None, PhpArray::new(), skip(false), 0)?;
    let child = builder("stepB2");
    child.set_skip(skip(false))?;
    add(&child, &["stepB21"])?;
    step.add_step_builder(child)?;
    let roots = from_builder(&step)?;

    assert!(is_skipped(&roots[0])?);
    assert!(is_skipped(&roots[0].get_children()[0])?);
    let child = &roots[0].get_children()[1];
    assert!(is_skipped(child)?);
    assert!(is_skipped(&child.get_children()[0])?);
    Ok(())
}

#[test]
fn testGroupWithSkipOnChildrenAreSkipped() -> Result {
    let step = builder("stepA");
    step.set_group(true)?.set_skip(skip(true))?;
    add(&step, &["stepA1", "stepA2"])?;
    let roots = from_builder(&step)?;

    assert!(is_skipped(&roots[0])?);
    assert!(is_skipped(&roots[0].get_children()[0])?);
    assert!(is_skipped(&roots[0].get_children()[1])?);
    Ok(())
}

#[test]
fn testGroupWithNoChildrenThrows() -> Result {
    let step: StepRef = StepFlowBuilder::new("stepA", "type", PhpArray::new());
    step.set_group(true)?;

    let result = from_builder(&step);
    assert_eq!(
        Some("Step \"stepA\" is marked as group but has no child steps."),
        result.as_ref().err().map(|e| e.message.as_str())
    );
    assert_exception("LogicException", result);
    Ok(())
}

#[test]
fn testMultipleForests() -> Result {
    let roots = create_nodes(vec![
        leaf("intro"),
        Step("personal", leaves(&["name", "email"])),
        leaf("middle"),
        Step("work", leaves(&["company", "role"])),
        leaf("summary"),
    ])?;

    assert_eq!(
        [
            "intro", "personal", "name", "email", "middle", "work", "company", "role", "summary"
        ]
        .as_slice(),
        names(&roots[0], StepFlowNode::get_next_in_traversal)
    );
    Ok(())
}
