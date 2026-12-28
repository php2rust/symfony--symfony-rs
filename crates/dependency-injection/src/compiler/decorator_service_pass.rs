//! Port of Symfony\Component\DependencyInjection\Compiler\DecoratorServicePass.php.
//!
//! Overwrites a service but keeps the overridden one: each decorator
//! takes the decorated id (an alias to the decorator), the decorated
//! service moves to the inner id, and role-describing tags move to the
//! outermost decorator.
//!
//! Upstream: symfony/dependency-injection Compiler/DecoratorServicePass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_recursive_pass::{AbstractRecursivePass, RecursivePassState};
use super::before_after_sorter::{
    BeforeAfterSorter, Constraint, Names, constraint_of, prefixed_error, resolve_container_aliases,
    targets,
};
use super::compiler_pass_interface::CompilerPassInterface;
use crate::alias::Alias;
use crate::container_builder::ContainerBuilder;
use crate::container_interface::InvalidBehavior;
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::id_map::IdMap;
use crate::reference::Reference;

/// `DecoratorServicePass`.
#[derive(Debug)]
pub struct DecoratorServicePass {
    state: RecursivePassState,
}

impl Default for DecoratorServicePass {
    fn default() -> Self {
        let mut state = RecursivePassState::default();
        state.skip_scalars = true;
        Self { state }
    }
}

/// The behaviour-describing tags kept on the decorated service when the
/// `container.behavior_describing_tags` parameter is not set.
const DEFAULT_TAGS_TO_KEEP: [&str; 5] = [
    "proxy",
    "container.do_not_inline",
    "container.service_locator",
    "container.service_subscriber",
    "container.service_subscriber.locator",
];

/// `!$value` for an optional id.
fn is_falsy(id: Option<&str>) -> bool {
    id.is_none_or(|id| id.is_empty() || id == "0")
}

/// `array_merge($a, $b)`.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (k, v) in a.iter().chain(b.iter()) {
        match k {
            Key::Int(_) => {
                let _ = merged.push(v.clone());
            }
            Key::Str(_) => merged.insert(k.clone(), v.clone()),
        }
    }
    merged
}

/// `delayDecoratorsOfDecorators($container, $definitions)`: delays the
/// decorators of a decorator until all the decorators of the service it
/// decorates are processed. Tags move from a decorated service to its
/// outermost decorator one decorator at a time, and decorating a
/// decorator too early would strand them on it.
fn delay_decorators_of_decorators(
    container: &ContainerBuilder,
    definitions: Vec<(String, Definition)>,
) -> Vec<(String, Definition)> {
    let mut decorated_ids: IdMap<String> = IdMap::new();
    let mut remaining: IdMap<i64> = IdMap::new();

    for (id, definition) in &definitions {
        let inner = definition.decorated_service().map_or_default(|d| d.id);
        decorated_ids.insert(id.as_str(), inner.clone());
        *remaining.get_or_insert_with(&inner, || 0) += 1;
    }

    let mut sorted: Vec<(String, Definition)> = Vec::new();
    let mut delayed: Vec<(String, Definition)> = Vec::new();

    for entry in definitions {
        delayed.push(entry);

        loop {
            let count = sorted.len();

            let mut still_delayed = Vec::new();
            for entry in std::mem::take(&mut delayed) {
                let inner = decorated_ids.get(&entry.0).cloned().unwrap_or_default();

                // a missing service has no tags to move, and delaying would change which decorators end up ignored
                if let Some(inner_of_inner) = decorated_ids.get(&inner)
                    && remaining.get(inner_of_inner).is_some_and(|r| *r != 0)
                    && container.has(inner_of_inner)
                {
                    still_delayed.push(entry);
                    continue;
                }

                sorted.push(entry);
                *remaining.get_or_insert_with(&inner, || 0) -= 1;
            }
            delayed = still_delayed;

            if delayed.is_empty() || count >= sorted.len() {
                break;
            }
        }
    }

    sorted.extend(delayed);
    sorted
}

/// The names of the decorators' constraints.
const WITHIN_AROUND: Names = Names {
    before: "within",
    after: "around",
};

/// The decorators of one service, for [`sort_by_order_constraints`]:
/// their priorities and constraints, and the names they answer to.
#[derive(Default)]
struct DecoratorGroup {
    priorities: IdMap<Option<i64>>,
    constraints: IdMap<Constraint>,
    keys_by_id: IdMap<Vec<String>>,
    aliases: IdMap<Vec<String>>,
}

impl DecoratorGroup {
    fn add(
        &mut self,
        container: &ContainerBuilder,
        id: &str,
        definition: &Definition,
        tags: Option<&PhpArray>,
    ) -> Result<()> {
        let tags: Vec<&PhpArray> = tags
            .into_iter()
            .flat_map(PhpArray::values)
            .filter_map(Value::as_array)
            .collect();
        for tag in &tags {
            let constraint = constraint_of(tag, WITHIN_AROUND);
            if !constraint.is_empty() {
                let all = self.constraints.get_or_insert_with(id, Constraint::default);
                all.before.extend(constraint.before);
                all.after.extend(constraint.after);
            }
            for alias in targets(tag.get(&Key::from("alias"))) {
                self.aliases
                    .get_or_insert_with(&alias, Vec::new)
                    .push(id.to_owned());
            }
        }

        // a "priority" in the tag replaces the decoration priority, null letting the constraints decide
        let declared = tags.iter().find_map(|tag| tag.get(&Key::from("priority")));
        let priority = match declared {
            Some(Value::Int(priority)) => Some(*priority),
            Some(_) => None,
            None => definition.decorated_service().map(|d| d.priority),
        };
        self.priorities.insert(id, priority);
        self.keys_by_id.insert(id, vec![id.to_owned()]);

        if let Some(class) = definition.class() {
            let class = container
                .get_parameter_bag()
                .resolve_value(&Value::from(class), &[])?;
            if class.is_truthy()
                && let Some(class) = class.to_php_string()
            {
                self.aliases
                    .get_or_insert_with(&class.to_string_lossy(), Vec::new)
                    .push(id.to_owned());
            }
        }
        Ok(())
    }
}

/// `sortByOrderConstraints($container, $queue, $orderTags)`: puts the
/// decorators of each service in the order that their "within" and
/// "around" constraints need, and gives the priorities of the reordered
/// ones.
fn sort_by_order_constraints(
    container: &ContainerBuilder,
    definitions: &mut [(String, Definition)],
    order_tags: &IdMap<PhpArray>,
) -> Result<IdMap<i64>> {
    let mut groups: IdMap<Vec<usize>> = IdMap::new();
    let mut priorities: IdMap<i64> = IdMap::new();

    for (i, (_, definition)) in definitions.iter().enumerate() {
        if let Some(decorated) = definition.decorated_service() {
            groups.get_or_insert_with(&decorated.id, Vec::new).push(i);
        }
    }

    for (inner, slots) in groups.iter() {
        let mut group = DecoratorGroup::default();
        for &i in slots {
            let (id, definition) = &definitions[i];
            group.add(container, id, definition, order_tags.get(id))?;
        }
        let DecoratorGroup {
            priorities: declared,
            constraints,
            mut keys_by_id,
            mut aliases,
        } = group;
        if constraints.is_empty() {
            continue;
        }

        // a container alias designates the decorator it points to
        resolve_container_aliases(
            container,
            &constraints,
            &keys_by_id,
            WITHIN_AROUND,
            str::to_owned,
            &mut aliases,
        )?;
        keys_by_id.union(&aliases);

        let sorted = BeforeAfterSorter::sort_with_priorities(
            &declared,
            &constraints,
            &keys_by_id,
            WITHIN_AROUND,
        )
        .map_err(|e| prefixed_error(&format!("Cannot order the decorators of \"{inner}\": "), e))?;

        // the group takes back the slots it had, so that decorators of other services keep their place
        let entries: IdMap<Definition> = slots.iter().map(|&i| definitions[i].clone()).collect();
        for (&slot, (id, priority)) in slots.iter().zip(sorted) {
            if let Some(definition) = entries.get(&id) {
                definitions[slot] = (id.clone(), definition.clone());
            }
            if !priorities.contains_key(&id) {
                priorities.insert(id, priority);
            }
        }
    }

    Ok(priorities)
}

impl DecoratorServicePass {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Compiler\\DecoratorServicePass";

    pub fn new() -> Self {
        Self::default()
    }
}

impl CompilerPassInterface for DecoratorServicePass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        // `SplPriorityQueue` with `[$priority, --$order]`: by priority, then
        // in the order of the definitions.
        let mut definitions: Vec<(i64, String, Definition)> = Vec::new();
        let mut order_tags: IdMap<PhpArray> = IdMap::new();
        for (id, definition) in container.get_definitions().iter() {
            if definition.has_tag("container.decoration_order") {
                order_tags.insert(id, definition.tag("container.decoration_order"));
                definition.clear_tag("container.decoration_order");
            }
            let Some(decorated) = definition.decorated_service() else {
                continue;
            };
            definitions.push((decorated.priority, id.to_string(), definition.clone()));
        }
        definitions.sort_by_key(|d| std::cmp::Reverse(d.0));
        let mut definitions: Vec<(String, Definition)> = definitions
            .into_iter()
            .map(|(_, id, definition)| (id, definition))
            .collect();
        let priorities = if order_tags.is_empty() {
            IdMap::new()
        } else {
            sort_by_order_constraints(container, &mut definitions, &order_tags)?
        };

        let mut decorating_definitions: IdMap<Definition> = IdMap::new();
        let mut decorated_ids: IdMap<String> = IdMap::new();

        // Behavior-describing tags must stay on the decorated service;
        // role-describing tags (e.g. "kernel.event_listener") move to its decorators.
        // The parameter is consumed and removed by ResolveInstanceofConditionalsPass, which runs
        // before this pass; it's read here for container builders that keep it around.
        let tags_to_keep: Vec<String> =
            if container.has_parameter("container.behavior_describing_tags") {
                let tags = container.get_parameter("container.behavior_describing_tags")?;
                tags.as_array()
                    .into_iter()
                    .flat_map(PhpArray::values)
                    .filter_map(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect()
            } else {
                DEFAULT_TAGS_TO_KEEP
                    .iter()
                    .map(|t| (*t).to_string())
                    .collect()
            };

        for (id, definition) in delay_decorators_of_decorators(container, definitions) {
            let Some(decorated_service) = definition.decorated_service() else {
                continue;
            };
            let inner = decorated_service.id.clone();
            let invalid_behavior = decorated_service
                .invalid_behavior
                .unwrap_or(InvalidBehavior::Exception);

            definition.set_decorated_service(None, None, 0, InvalidBehavior::Exception)?;

            let renamed_id = match decorated_service.renamed_id.as_deref() {
                Some(renamed) if !is_falsy(Some(renamed)) => renamed.to_string(),
                _ => format!("{id}.inner"),
            };

            decorated_ids.get_or_insert_with(&inner, || renamed_id.clone());
            self.state.current_id = Some(renamed_id.clone());
            self.process_value(container, definition.to_value(), false)?;

            definition.set_inner_service_id(Some(&renamed_id));
            definition.set_decoration_on_invalid(Some(invalid_behavior));
            definition.set_decoration_priority(Some(
                priorities
                    .get(&id)
                    .copied()
                    .unwrap_or(decorated_service.priority),
            ));

            // we create a new alias/service for the service we are replacing
            // to be able to reference it in the new one
            let public;
            let decorated_definition;
            if container.has_alias(&inner) {
                let alias = container.get_alias(&inner)?;
                public = alias.is_public();
                container.set_alias(&renamed_id, Alias::new(alias.id(), false))?;
                decorated_definition = Some(container.find_definition(&alias.id())?);
            } else if container.has_definition(&inner) {
                let decorated = container.get_definition(&inner)?;
                public = decorated.is_public();
                decorated.set_public(false);
                container.set_definition(&renamed_id, decorated.clone())?;
                decorating_definitions.insert(inner.as_str(), decorated.clone());
                decorated_definition = Some(decorated);
            } else if invalid_behavior == InvalidBehavior::Ignore {
                container.remove_definition(&id);
                continue;
            } else if invalid_behavior == InvalidBehavior::Null {
                public = definition.is_public();
                decorated_definition = None;
            } else {
                return Err(Error::service_not_found(inner, Some(id), Vec::new(), None));
            }

            if decorated_definition.is_some_and(|d| d.is_synthetic()) {
                return Err(Error::invalid_argument(format!(
                    "A synthetic service cannot be decorated: service \"{id}\" cannot decorate \"{inner}\"."
                )));
            }

            if let Some(decorating_definition) = decorating_definitions.get(&inner).cloned() {
                let mut decorating_tags = decorating_definition.tags();
                let mut reset_tags = PhpArray::new();

                for container_tag in &tags_to_keep {
                    let key = Key::from(container_tag.as_str());
                    if let Some(tag) = decorating_tags.remove(&key) {
                        reset_tags.insert(key, tag);
                    }
                }

                definition.set_tags(array_merge(&decorating_tags, &definition.tags()));
                decorating_definition.set_tags(reset_tags);
                decorating_definitions.insert(inner.as_str(), definition);
            }

            container.set_alias(&inner, id.as_str())?.set_public(public);
        }

        for (inner, definition) in decorating_definitions.iter() {
            let mut attributes = PhpArray::new();
            attributes.insert("id", Value::from(inner));
            attributes.insert(
                "inner",
                Value::from(decorated_ids.get(inner).map_or("", String::as_str)),
            );
            definition.add_tag("container.decorator", attributes);
        }
        Ok(())
    }
}

impl AbstractRecursivePass for DecoratorServicePass {
    fn state(&mut self) -> &mut RecursivePassState {
        &mut self.state
    }

    fn process_value(
        &mut self,
        container: &mut ContainerBuilder,
        value: Value,
        is_root: bool,
    ) -> Result<Value> {
        if let Some(reference) = Reference::from_value(&value)
            && reference.id() == ".inner"
        {
            let current_id = self.state.current_id.clone().unwrap_or_default();
            return Ok(Reference::with_behavior(current_id, reference.invalid_behavior()).into());
        }
        self.parent_process_value(container, value, is_root)
    }
}
