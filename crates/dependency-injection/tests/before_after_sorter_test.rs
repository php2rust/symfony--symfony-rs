//! Tests/Compiler/BeforeAfterSorterTest.php at symfony/dependency-injection
//! v8.2.2. Names and assertions are PHPUnit's; the data provider's rows run
//! in a loop.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/BeforeAfterSorterTest.php

use php2rs_rustfony_dependency_injection::compiler::before_after_sorter::{
    BeforeAfterSorter, Constraint, Names,
};
use php2rs_rustfony_dependency_injection::{ErrorKind, IdMap, Result};

type Constraints<'a> = &'a [(&'a str, &'a [&'a str], &'a [&'a str])];

const NAMED: Names = Names {
    before: "within",
    after: "around",
};

/// The item, what it goes before and what it goes after.
fn constraints(constraints: Constraints<'_>) -> IdMap<Constraint> {
    constraints
        .iter()
        .map(|&(item, before, after)| (item, Constraint::new(before, after)))
        .collect()
}

fn aliases(aliases: &[(&str, &[&str])]) -> IdMap<Vec<String>> {
    aliases
        .iter()
        .map(|&(alias, items)| (alias, items.iter().map(|&i| i.to_owned()).collect()))
        .collect()
}

fn sort_aliased(
    seed: &[&str],
    rules: Constraints<'_>,
    named: &[(&str, &[&str])],
) -> Result<Vec<String>> {
    let seed: Vec<String> = seed.iter().map(|&item| item.to_owned()).collect();
    BeforeAfterSorter::sort(
        &seed,
        &constraints(rules),
        &aliases(named),
        Names::default(),
    )
}

fn sort(seed: &[&str], rules: Constraints<'_>) -> Vec<String> {
    sort_aliased(seed, rules, &[]).unwrap()
}

fn with_priorities(
    priorities: &[(&str, Option<i64>)],
    rules: Constraints<'_>,
    aliased: &[(&str, &[&str])],
    names: Names,
) -> Result<Vec<(String, i64)>> {
    let priorities = priorities.iter().copied().collect();
    BeforeAfterSorter::sort_with_priorities(
        &priorities,
        &constraints(rules),
        &aliases(aliased),
        names,
    )
}

#[track_caller]
fn assert_priorities(
    expected: &[(&str, i64)],
    priorities: &[(&str, Option<i64>)],
    rules: Constraints<'_>,
) {
    let expected: Vec<_> = expected
        .iter()
        .map(|&(item, priority)| (item.to_owned(), priority))
        .collect();
    let actual = with_priorities(priorities, rules, &[], Names::default()).unwrap();
    assert_eq!(expected, actual);
}

#[track_caller]
fn assert_refused<T: std::fmt::Debug>(result: Result<T>, message: &str) {
    let e = result.unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, e.kind());
    assert!(e.message().contains(message), "{}", e.message());
}

#[test]
fn testSeedOrderIsKeptWhenThereIsNoConstraint() {
    assert_eq!(["a", "b", "c"], *sort(&["a", "b", "c"], &[]));
}

#[test]
fn testBeforeMovesTheConstrainedItemNotItsTarget() {
    assert_eq!(
        ["c", "a", "b"],
        *sort(&["a", "b", "c"], &[("c", &["a"], &[])])
    );
}

#[test]
fn testAfterMovesTheConstrainedItemNotItsTarget() {
    assert_eq!(
        ["b", "a", "c"],
        *sort(&["a", "b", "c"], &[("a", &[], &["b"])])
    );
}

#[test]
fn testAfterIsTheMirrorOfBefore() {
    let with_before = sort(&["a", "b", "c"], &[("c", &["a"], &[])]);
    let with_after = sort(&["a", "b", "c"], &[("a", &[], &["c"])]);

    assert_eq!(with_before, with_after);
    assert_eq!(["c", "a", "b"], *with_after);
}

#[test]
fn testAnItemIsInsertedBetweenTwoOthers() {
    assert_eq!(
        ["b", "e", "c"],
        *sort(&["b", "c", "e"], &[("e", &["c"], &["b"])])
    );
}

#[test]
fn testOnlyTheConstrainedItemMovesInALongerList() {
    assert_eq!(
        ["a", "j", "b", "c", "d", "e"],
        *sort(&["a", "b", "c", "d", "e", "j"], &[("j", &["b"], &[])])
    );
}

#[test]
fn testConstraintsAreTransitive() {
    assert_eq!(
        ["c", "b", "a"],
        *sort(&["a", "b", "c"], &[("b", &["a"], &[]), ("c", &["b"], &[])])
    );
}

#[test]
fn testReferencesToUnknownItemsAreIgnored() {
    assert_eq!(
        ["a", "b"],
        *sort(
            &["a", "b"],
            &[
                ("a", &["not_in_the_collection"], &[]),
                ("b", &[], &["gone_too"]),
            ],
        )
    );
}

#[test]
fn testConstraintsOnUnknownItemsAreIgnored() {
    assert_eq!(
        ["a", "b"],
        *sort(&["a", "b"], &[("not_in_the_collection", &["a"], &[])])
    );
}

#[test]
fn testMultipleTargetsAreSupported() {
    assert_eq!(
        ["c", "a", "b"],
        *sort(&["a", "b", "c"], &[("c", &["a", "b"], &[])])
    );
}

#[test]
fn testPrioritiesSeedTheOrderAndAMissingOneCountsAsZero() {
    assert_priorities(
        &[("b", 5), ("a", 0), ("c", -5)],
        &[("a", None), ("b", Some(5)), ("c", Some(-5))],
        &[],
    );
}

#[test]
fn testAnItemWithoutPriorityAdoptsTheOneItsPlacementNeeds() {
    assert_priorities(
        &[("b", 10), ("a", 10), ("d", 5)],
        &[("a", Some(10)), ("b", None), ("d", Some(5))],
        &[("b", &["a"], &[])],
    );
    assert_priorities(
        &[("a", 10), ("d", -5), ("b", -5)],
        &[("a", Some(10)), ("b", None), ("d", Some(-5))],
        &[("b", &[], &["d"])],
    );
}

#[test]
fn testPromotedPriorityKeepsTheSeedOrderAmongUnrelatedItems() {
    assert_priorities(
        &[("free", 1), ("peer", 1), ("anchor", 1)],
        &[("free", None), ("peer", Some(1)), ("anchor", Some(1))],
        &[("free", &["anchor"], &[])],
    );
}

#[test]
fn testAnItemWithoutPriorityStaysAtZeroWhenThatFits() {
    assert_priorities(
        &[("a", 10), ("b", 0), ("d", -5)],
        &[("a", Some(10)), ("b", None), ("d", Some(-5))],
        &[("b", &["d"], &["a"])],
    );
}

#[test]
fn testAnItemWithoutPriorityBetweenTwoOthersTakesTheClosestToZero() {
    assert_priorities(
        &[("a", 100), ("b", 50), ("d", 50)],
        &[("a", Some(100)), ("b", None), ("d", Some(50))],
        &[("b", &["d"], &["a"])],
    );
}

#[test]
fn testAnItemWithoutPriorityCanBeMovedByTheConstraintOfAnother() {
    assert_priorities(
        &[("b", 10), ("a", 10)],
        &[("a", Some(10)), ("b", None)],
        &[("a", &[], &["b"])],
    );
}

#[test]
fn testExplicitPrioritiesAreNeverChanged() {
    assert_priorities(
        &[("c", 0), ("a", 0), ("b", 0)],
        &[("a", Some(0)), ("b", Some(0)), ("c", Some(0))],
        &[("c", &["a"], &[])],
    );
}

#[test]
fn testAConstraintAlreadySatisfiedByPrioritiesChangesNothing() {
    assert_priorities(
        &[("a", 10), ("b", 0)],
        &[("a", Some(10)), ("b", Some(0))],
        &[("a", &["b"], &[])],
    );
}

#[test]
fn testABeforeConstraintContradictedByAnExplicitPriorityIsReported() {
    assert_refused(
        with_priorities(
            &[("a", Some(10)), ("b", Some(0))],
            &[("b", &["a"], &[])],
            &[],
            Names::default(),
        ),
        "The priority of \"b\" (0) contradicts its \"before\" constraint on \"a\" (10): raise it to 10 or more, remove it, or drop the constraint.",
    );
}

#[test]
fn testAnAfterConstraintContradictedByAnExplicitPriorityIsReported() {
    assert_refused(
        with_priorities(
            &[("a", Some(10)), ("b", Some(0))],
            &[("a", &[], &["b"])],
            &[],
            Names::default(),
        ),
        "The priority of \"a\" (10) contradicts its \"after\" constraint on \"b\" (0): lower it to 0 or less, remove it, or drop the constraint.",
    );
}

#[test]
fn testAContradictionThroughAnItemWithoutPriorityIsReported() {
    assert_refused(
        with_priorities(
            &[("a", Some(100)), ("b", Some(50)), ("f", None)],
            &[("f", &["a"], &["b"])],
            &[],
            Names::default(),
        ),
        "The \"before\"/\"after\" constraints on \"f\" cannot be satisfied: it would need a priority of at least 100 to run before \"a\" and at most 50 to run after \"b\".",
    );
}

#[test]
fn testAliasesAreResolvedForTheContradictionCheck() {
    assert_refused(
        with_priorities(
            &[("a", Some(10)), ("b", Some(0))],
            &[("b", &["Some\\Class"], &[])],
            &[("Some\\Class", &["a"])],
            Names::default(),
        ),
        "The priority of \"b\" (0) contradicts its \"before\" constraint on \"a\" (10)",
    );
}

#[test]
fn testAnExplicitPriorityConstrainingAFreeItemMovesTheFreeOne() {
    assert_priorities(
        &[("x", 100), ("a", -200), ("b", -200)],
        &[("x", Some(100)), ("b", None), ("a", Some(-200))],
        &[("a", &["b"], &[])],
    );
}

#[test]
fn testBoundsPropagateThroughFreeItems() {
    assert_priorities(
        &[("f1", 100), ("f2", 100), ("a", 100), ("z", 0)],
        &[("z", None), ("f1", None), ("f2", None), ("a", Some(100))],
        &[("f1", &["f2"], &[]), ("f2", &["a"], &[])],
    );
}

#[test]
fn testADirectCycleIsReported() {
    assert_refused(
        sort_aliased(&["a", "b"], &[("a", &["b"], &[]), ("b", &["a"], &[])], &[]),
        "Cycle detected in the \"before\"/\"after\" constraints: \"a\" -> \"b\" -> \"a\".",
    );
}

#[test]
fn testAnIndirectCycleIsReported() {
    assert_refused(
        sort_aliased(
            &["a", "b", "c"],
            &[("a", &["b"], &[]), ("b", &["c"], &[]), ("c", &["a"], &[])],
            &[],
        ),
        "Cycle detected in the \"before\"/\"after\" constraints: \"a\" -> \"c\" -> \"b\" -> \"a\".",
    );
}

#[test]
fn testAnItemReferencingItselfIsIgnored() {
    assert_eq!(["a", "b"], *sort(&["a", "b"], &[("a", &["a"], &[])]));
}

#[test]
fn testAnAliasDesignatesTheItemsItStandsFor() {
    let sorted = sort_aliased(
        &["a", "b", "c"],
        &[("c", &["Some\\Class"], &[])],
        &[("Some\\Class", &["a"])],
    );
    assert_eq!(["c", "a", "b"], *sorted.unwrap());
}

#[test]
fn testAnAliasCanDesignateSeveralItems() {
    let sorted = sort_aliased(
        &["a", "b", "c"],
        &[("c", &["Some\\Class"], &[])],
        &[("Some\\Class", &["a", "b"])],
    );
    assert_eq!(["c", "a", "b"], *sorted.unwrap());
}

#[test]
fn testAnAliasResolvingToTheItemItselfIsIgnored() {
    let sorted = sort_aliased(
        &["a", "b"],
        &[("a", &["Some\\Class"], &[])],
        &[("Some\\Class", &["a"])],
    );
    assert_eq!(["a", "b"], *sorted.unwrap());
}

/// PHP reads the constraints under the names given by the caller; here a
/// [`Constraint`] has no names, and `constraint_of()` reads them.
#[test]
fn testConstraintsCanBeNamedByTheCaller() {
    use php2rs_compatibility_tools::value::{PhpArray, php_array};
    use php2rs_rustfony_dependency_injection::compiler::before_after_sorter::constraint_of;

    let sort = |item: &str, attributes: &PhpArray| {
        let seed = ["a", "b", "c"].map(str::to_owned);
        let constraints = std::iter::once((item, constraint_of(attributes, NAMED))).collect();
        BeforeAfterSorter::sort(&seed, &constraints, &IdMap::new(), NAMED).unwrap()
    };
    assert_eq!(
        ["c", "a", "b"],
        *sort("c", &php_array!["within" => php_array!["a"]])
    );
    assert_eq!(
        ["b", "a", "c"],
        *sort("a", &php_array!["around" => php_array!["b"]])
    );
    assert_eq!(
        ["a", "b", "c"],
        *sort("c", &php_array!["before" => php_array!["a"]])
    );
}

#[test]
fn testErrorsUseTheNamesOfTheConstraints() {
    type Row<'a> = (&'a str, &'a [(&'a str, Option<i64>)], Constraints<'a>);
    let rows: [Row<'_>; 4] = [
        (
            "Cycle detected in the \"within\"/\"around\" constraints: \"a\" -> \"b\" -> \"a\".",
            &[("a", None), ("b", None)],
            &[("a", &["b"], &[]), ("b", &["a"], &[])],
        ),
        (
            "The priority of \"b\" (0) contradicts its \"within\" constraint on \"a\" (10): raise it to 10 or more, remove it, or drop the constraint.",
            &[("a", Some(10)), ("b", Some(0))],
            &[("b", &["a"], &[])],
        ),
        (
            "The priority of \"a\" (10) contradicts its \"around\" constraint on \"b\" (0): lower it to 0 or less, remove it, or drop the constraint.",
            &[("a", Some(10)), ("b", Some(0))],
            &[("a", &[], &["b"])],
        ),
        (
            "The \"within\"/\"around\" constraints on \"f\" cannot be satisfied: it would need a priority of at least 100 to run within \"a\" and at most 50 to run around \"b\".",
            &[("a", Some(100)), ("b", Some(50)), ("f", None)],
            &[("f", &["a"], &["b"])],
        ),
    ];
    for (message, priorities, rules) in rows {
        assert_refused(with_priorities(priorities, rules, &[], NAMED), message);
    }
}
