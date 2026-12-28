//! Port of Symfony\Component\DependencyInjection\Compiler\BeforeAfterSorter.php:
//! reorders items to satisfy "before" and "after" constraints, keeping
//! the seed order everywhere else.
//!
//! PHP's arrays are [`IdMap`]s, and an item's constraints are a
//! [`Constraint`]. The names of the two kinds of constraints (`$before`
//! and `$after`) only show in the messages: they are a [`Names`].
//!
//! [`resolve_container_aliases`] is the loop that upstream repeats in
//! `PriorityTaggedServiceUtil`, `DecoratorServicePass` and
//! `RegisterListenersPass`: a container alias designates the items of the
//! service it points to.
//!
//! Upstream: symfony/dependency-injection Compiler/BeforeAfterSorter.php

use std::cmp::Reverse;
use std::collections::HashMap;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_deprecation_contracts::trigger_deprecation;

use crate::container_builder::ContainerBuilder;
use crate::exception::{Error, Result};
use crate::id_map::IdMap;

/// The items an item goes before and after.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Constraint {
    pub before: Vec<String>,
    pub after: Vec<String>,
}

impl Constraint {
    pub fn new(before: &[&str], after: &[&str]) -> Self {
        let strings = |items: &[&str]| items.iter().map(|&item| item.to_owned()).collect();
        Self {
            before: strings(before),
            after: strings(after),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.before.is_empty() && self.after.is_empty()
    }
}

/// The names of the two kinds of constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Names {
    pub before: &'static str,
    pub after: &'static str,
}

impl Default for Names {
    fn default() -> Self {
        Self {
            before: "before",
            after: "after",
        }
    }
}

/// `(array) $value` as a list of names: a string is one name, `null` is
/// none, and the values of an array are as many.
pub fn targets(value: Option<&Value>) -> Vec<String> {
    let text = |value: &Value| {
        value
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned())
    };
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(array)) => array.values().filter_map(text).collect(),
        Some(value) => text(value).into_iter().collect(),
    }
}

/// The "before" and "after" keys of an array of attributes, under `names`.
pub fn constraint_of(attributes: &PhpArray, names: Names) -> Constraint {
    Constraint {
        before: targets(attributes.get(&Key::from(names.before))),
        after: targets(attributes.get(&Key::from(names.after))),
    }
}

/// `BeforeAfterSorter`.
#[derive(Debug, Clone, Copy)]
pub struct BeforeAfterSorter;

impl BeforeAfterSorter {
    /// `sort($seed, $constraints, $aliases, $before, $after)`: the items
    /// of `seed`, in the order they would have without any constraint,
    /// moved where the constraints need it. An alias stands for the items
    /// it lists; a name without an alias stands for the item bearing it.
    pub fn sort(
        seed: &[String],
        constraints: &IdMap<Constraint>,
        aliases: &IdMap<Vec<String>>,
        names: Names,
    ) -> Result<Vec<String>> {
        if constraints.is_empty() {
            return Ok(seed.to_vec());
        }

        let mut predecessors: IdMap<Vec<String>> = seed
            .iter()
            .map(|item| (item.as_str(), Vec::new()))
            .collect();

        for (item, constraint) in constraints.iter() {
            if !predecessors.contains_key(item) {
                continue;
            }
            for (is_before, targets) in [(true, &constraint.before), (false, &constraint.after)] {
                for target in targets {
                    for target_item in designated(aliases, target) {
                        if target_item == item || !predecessors.contains_key(target_item) {
                            continue;
                        }
                        let (first, second) = if is_before {
                            (item, target_item)
                        } else {
                            (target_item, item)
                        };
                        if let Some(list) = predecessors.get_mut(second) {
                            list.push(first.to_owned());
                        }
                    }
                }
            }
        }

        let mut visit = Visit {
            predecessors: &predecessors,
            states: HashMap::new(),
            sorted: Vec::with_capacity(seed.len()),
            path: Vec::new(),
            names,
        };
        for item in seed {
            visit.visit(item)?;
        }
        Ok(visit.sorted)
    }

    /// `sortWithPriorities($priorities, $constraints, $aliases, $before,
    /// $after)`: sorts items by priority first, then applies the
    /// constraints; gives each item, in the final order, its effective
    /// priority.
    ///
    /// An explicit priority is a claim: constraints reorder such an item
    /// only among the items sharing its priority. An item without one is
    /// free: it adopts the priority its place requires, 0 when that fits.
    pub fn sort_with_priorities(
        priorities: &IdMap<Option<i64>>,
        constraints: &IdMap<Constraint>,
        aliases: &IdMap<Vec<String>>,
        names: Names,
    ) -> Result<Vec<(String, i64)>> {
        let mut seed: Vec<String> = priorities.keys().map(str::to_owned).collect();
        let default = |item: &str| priorities.get(item).copied().flatten().unwrap_or(0);
        seed.sort_by_key(|item| Reverse(default(item)));

        if constraints.is_empty() {
            return Ok(seed
                .into_iter()
                .map(|item| {
                    let priority = default(&item);
                    (item, priority)
                })
                .collect());
        }

        // detects cycles before the bounds below are computed, so that a cycle is reported as such
        Self::sort(&seed, constraints, aliases, names)?;

        let edges = edges(priorities, constraints, aliases, names)?;
        let resolved = resolve_priorities(priorities, &edges, names)?;
        let place = |item: &str| resolved.get(item).copied().unwrap_or(0);

        // with every item in the bucket its constraints allow, the sort only reorders inside buckets
        let mut seed: Vec<String> = priorities.keys().map(str::to_owned).collect();
        seed.sort_by_key(|item| Reverse(place(item)));
        let sorted = Self::sort(&seed, constraints, aliases, names)?;

        for pair in sorted.windows(2) {
            let (previous, item) = (&pair[0], &pair[1]);
            if place(item) > place(previous) {
                return Err(Error::invalid_argument(format!(
                    "The \"{}\"/\"{}\" constraints put \"{previous}\" (priority {}) ahead of \"{item}\" (priority {}), which their priorities do not allow.",
                    names.before,
                    names.after,
                    place(previous),
                    place(item)
                )));
            }
        }

        Ok(sorted
            .into_iter()
            .map(|item| {
                let priority = place(&item);
                (item, priority)
            })
            .collect())
    }
}

/// `$aliases[$target] ?? [$target]`.
fn designated<'a>(
    aliases: &'a IdMap<Vec<String>>,
    target: &'a str,
) -> impl Iterator<Item = &'a str> {
    let listed = aliases.get(target);
    listed
        .into_iter()
        .flatten()
        .map(String::as_str)
        .chain(listed.is_none().then_some(target))
}

/// Every edge is `(first, second)` with `first` going before `second`; a
/// declared priority must already agree with it.
fn edges(
    priorities: &IdMap<Option<i64>>,
    constraints: &IdMap<Constraint>,
    aliases: &IdMap<Vec<String>>,
    names: Names,
) -> Result<Vec<(String, String)>> {
    let mut edges = Vec::new();
    for (item, constraint) in constraints.iter() {
        let Some(&priority) = priorities.get(item) else {
            continue;
        };
        for (is_before, targets) in [(true, &constraint.before), (false, &constraint.after)] {
            for target in targets {
                for target_item in designated(aliases, target) {
                    let Some(&target_priority) =
                        priorities.get(target_item).filter(|_| target_item != item)
                    else {
                        continue;
                    };
                    edges.push(if is_before {
                        (item.to_owned(), target_item.to_owned())
                    } else {
                        (target_item.to_owned(), item.to_owned())
                    });

                    let (Some(priority), Some(target_priority)) = (priority, target_priority)
                    else {
                        continue;
                    };
                    let (name, remedy) = if is_before && priority < target_priority {
                        (
                            names.before,
                            format!("raise it to {target_priority} or more"),
                        )
                    } else if !is_before && priority > target_priority {
                        (
                            names.after,
                            format!("lower it to {target_priority} or less"),
                        )
                    } else {
                        continue;
                    };
                    return Err(Error::invalid_argument(format!(
                        "The priority of \"{item}\" ({priority}) contradicts its \"{name}\" constraint on \"{target_item}\" ({target_priority}): {remedy}, remove it, or drop the constraint."
                    )));
                }
            }
        }
    }
    Ok(edges)
}

/// The bounds of an item without priority, and the items they come from.
struct Bounds {
    low: i64,
    high: i64,
    low_from: String,
    high_from: String,
}

/// The effective priority of each item: its declared one, or the one
/// nearest to 0 between the items it must run before and after. The
/// bounds go through other free items too, so they are propagated until
/// they settle.
fn resolve_priorities(
    priorities: &IdMap<Option<i64>>,
    edges: &[(String, String)],
    names: Names,
) -> Result<IdMap<i64>> {
    let mut bounds: IdMap<Bounds> = priorities
        .iter()
        .filter(|(_, priority)| priority.is_none())
        .map(|(item, _)| {
            (
                item,
                Bounds {
                    low: i64::MIN,
                    high: i64::MAX,
                    low_from: String::new(),
                    high_from: String::new(),
                },
            )
        })
        .collect();
    let declared = |item: &str| priorities.get(item).copied().flatten();

    loop {
        let mut settled = true;
        for (first, second) in edges {
            let low = declared(second).or_else(|| bounds.get(second).map(|b| b.low));
            if let (Some(low), Some(b)) = (low, bounds.get_mut(first))
                && low > b.low
            {
                b.low = low;
                b.low_from.clone_from(second);
                settled = false;
            }
            let high = declared(first).or_else(|| bounds.get(first).map(|b| b.high));
            if let (Some(high), Some(b)) = (high, bounds.get_mut(second))
                && high < b.high
            {
                b.high = high;
                b.high_from.clone_from(first);
                settled = false;
            }
        }
        if settled {
            break;
        }
    }

    let mut resolved = IdMap::new();
    for (item, priority) in priorities.iter() {
        let priority = match (priority, bounds.get(item)) {
            (Some(priority), _) => *priority,
            (None, Some(b)) if b.low > b.high => {
                return Err(Error::invalid_argument(format!(
                    "The \"{before}\"/\"{after}\" constraints on \"{item}\" cannot be satisfied: it would need a priority of at least {} to run {before} \"{}\" and at most {} to run {after} \"{}\".",
                    b.low,
                    b.low_from,
                    b.high,
                    b.high_from,
                    before = names.before,
                    after = names.after,
                )));
            }
            (None, Some(b)) => b.high.min(b.low.max(0)),
            (None, None) => 0,
        };
        resolved.insert(item, priority);
    }
    Ok(resolved)
}

/// The depth-first walk that emits the items (`visit()`).
struct Visit<'a> {
    predecessors: &'a IdMap<Vec<String>>,
    /// `false` while the item is being visited, `true` once it is emitted.
    states: HashMap<&'a str, bool>,
    sorted: Vec<String>,
    path: Vec<&'a str>,
    names: Names,
}

impl<'a> Visit<'a> {
    fn visit(&mut self, item: &'a str) -> Result<()> {
        match self.states.get(item) {
            Some(true) => return Ok(()),
            Some(false) => {
                let start = self.path.iter().position(|i| *i == item).unwrap_or(0);
                let mut cycle = self.path[start..].to_vec();
                cycle.push(item);
                return Err(Error::invalid_argument(format!(
                    "Cycle detected in the \"{}\"/\"{}\" constraints: \"{}\".",
                    self.names.before,
                    self.names.after,
                    cycle.join("\" -> \"")
                )));
            }
            None => {}
        }
        self.states.insert(item, false);
        self.path.push(item);
        let predecessors = self.predecessors;
        for predecessor in predecessors.get(item).into_iter().flatten() {
            self.visit(predecessor)?;
        }
        self.path.pop();
        self.states.insert(item, true);
        self.sorted.push(item.to_owned());
        Ok(())
    }
}

/// Follows the container aliases from `id` to the service they name,
/// each alias once.
pub fn follow_aliases(container: &ContainerBuilder, id: &str) -> Result<String> {
    let mut id = id.to_owned();
    let mut seen: Vec<String> = Vec::new();
    while container.has_alias(&id) && !seen.contains(&id) {
        let next = container.get_alias(&id)?.id();
        seen.push(std::mem::replace(&mut id, next));
    }
    Ok(id)
}

/// Triggers the deprecation of the container alias `service`, which a
/// constraint of the definition `id` names, unless that definition is
/// deprecated too.
pub fn trigger_alias_deprecation(
    container: &ContainerBuilder,
    service: &str,
    constraint: &str,
    id: &str,
) -> Result<()> {
    let alias = container.get_alias(service)?;
    if alias.is_deprecated()
        && !container.get_definition(id)?.is_deprecated()
        && let Some(deprecation) = alias.deprecation(service)
    {
        trigger_deprecation(
            deprecation.package.as_bytes(),
            deprecation.version.as_bytes(),
            format!(
                "{}. It is being referenced by the \"{constraint}\" constraint of the \"{id}\" service.",
                deprecation.message.trim_end_matches(['.', ' '])
            )
            .as_bytes(),
        );
    }
    Ok(())
}

/// A container alias among the targets of `constraints` designates the
/// items of the service it points to (`keys_by_id`): it is added to
/// `aliases`. `service_of` gives the service id of an item.
pub fn resolve_container_aliases(
    container: &ContainerBuilder,
    constraints: &IdMap<Constraint>,
    keys_by_id: &IdMap<Vec<String>>,
    names: Names,
    service_of: impl Fn(&str) -> String,
    aliases: &mut IdMap<Vec<String>>,
) -> Result<()> {
    for (key, constraint) in constraints.iter() {
        for (name, targets) in [
            (names.before, &constraint.before),
            (names.after, &constraint.after),
        ] {
            for target in targets {
                if !container.has_alias(target) {
                    continue;
                }
                trigger_alias_deprecation(container, target, name, &service_of(key))?;
                if let Some(keys) = keys_by_id.get(&follow_aliases(container, target)?) {
                    aliases.insert(target.as_str(), keys.clone());
                }
            }
        }
    }
    Ok(())
}

/// `new InvalidArgumentException($prefix.lcfirst($e->getMessage()),
/// previous: $e)`.
pub fn prefixed_error(prefix: &str, error: Error) -> Error {
    let message = error.message();
    let mut chars = message.chars();
    let message = match chars.next() {
        Some(first) => format!("{prefix}{}{}", first.to_ascii_lowercase(), chars.as_str()),
        None => prefix.to_owned(),
    };
    Error::invalid_argument(message).with_previous(error)
}
