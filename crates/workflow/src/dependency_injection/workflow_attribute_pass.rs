//! Port of Symfony\Component\Workflow\DependencyInjection\WorkflowAttributePass.php:
//! registers the workflows defined with the `#[AsWorkflow]` attribute.
//!
//! The classes, their attributes and their traits are read from the
//! container's class registry. A listener attribute is one of
//! `BuildEventNameTrait` when its class uses that trait in the registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow DependencyInjection/WorkflowAttributePass.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::ConfigurationInterface as _;
use symfony_config::definition::loader::ContainerFileTracker;
use symfony_config::definition::{Configuration, Node, Processor};
use symfony_dependency_injection::bundle_support::config::{get, key, opt_string, string};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::extension::extension_trait::{ContainerTracker, with_shared};
use symfony_dependency_injection::loader::from_config_error;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, ErrorKind, Reference, Result,
};

use super::attribute_reader::{new_as_workflow, new_instance};
use super::services::{AS_EVENT_LISTENER, BUILD_EVENT_NAME_TRAIT, WORKFLOW_TRAIT};
use super::{AttributeReader, WorkflowServiceRegistrar};
use crate::attribute::AsWorkflow;
use crate::bundle::WorkflowBundle;

/// The tag of a service whose class has the attribute.
const ATTRIBUTE_TAG: &str = ".workflow.attribute";
const LISTENER_TAG: &str = "kernel.event_listener";

/// `final class WorkflowAttributePass implements CompilerPassInterface`
/// (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct WorkflowAttributePass;

/// `$tag['event']` or `$tag['method']`, `''` without one.
fn tag_text(tag: &PhpArray, key: &str) -> String {
    string(get(tag, key))
}

/// `sprintf('workflow.%s.', AsWorkflow::NAME_PLACEHOLDER)`.
fn placeholder_prefix() -> String {
    format!("workflow.{}.", AsWorkflow::NAME_PLACEHOLDER)
}

impl WorkflowAttributePass {
    /// `WorkflowAttributePass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\DependencyInjection\\WorkflowAttributePass";

    /// `new WorkflowAttributePass()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

/// The `workflows` node of the bundle's configuration, for the classes of
/// `container`.
fn workflows_node(container: &mut ContainerBuilder) -> Result<Node> {
    let mut node = None;
    with_shared(container, |shared| {
        let tracker: Arc<dyn ContainerFileTracker> = Arc::new(ContainerTracker(shared.clone()));
        let configuration = Configuration::new(Arc::new(WorkflowBundle), Some(tracker), "workflow");
        node = Some(
            configuration
                .get_config_tree_builder()
                .and_then(|tree| tree.get_root_node().find("workflows")?.get_node(true))
                .map_err(|e| from_config_error(&e))?,
        );
        Ok(())
    })?;
    node.ok_or_else(|| Error::logic("The \"workflow\" configuration has no \"workflows\" node."))
}

/// The one `#[AsWorkflow]` attribute of the class, or of a class that
/// extends it.
fn as_workflow(
    classes: &ClassRegistry,
    id: &str,
    class: &ClassMetadata,
) -> Result<Arc<AsWorkflow>> {
    let mut attributes = class
        .attributes
        .iter()
        .filter(|attribute| classes.is_a(&attribute.class, AsWorkflow::CLASS));
    let first = attributes.next();
    if attributes.next().is_some() {
        return Err(Error::logic(format!(
            "\"{}\" cannot have several \"#[{}]\" attributes, including the ones extending it.",
            class.name,
            AsWorkflow::CLASS
        )));
    }
    let Some(attribute) = first else {
        return Err(Error::logic(format!(
            "The \"{id}\" service is tagged \"{ATTRIBUTE_TAG}\" but its class \"{}\" does not use the \"#[{}]\" attribute.",
            class.name,
            AsWorkflow::CLASS
        )));
    };
    new_instance(classes, attribute, AsWorkflow::CLASS, new_as_workflow)
}

/// `usesWorkflowTrait($class)`.
fn uses_workflow_trait(classes: &ClassRegistry, class: &ClassMetadata) -> bool {
    class.traits.iter().any(|name| {
        name.trim_start_matches('\\')
            .eq_ignore_ascii_case(WORKFLOW_TRAIT)
            || classes
                .class(name)
                .is_some_and(|used| uses_workflow_trait(classes, &used))
    }) || class
        .parent
        .as_deref()
        .and_then(|parent| classes.class(parent))
        .is_some_and(|parent| uses_workflow_trait(classes, &parent))
}

/// The attributes of the class (without a method name) and of its
/// methods, inherited ones included.
fn listener_attributes(
    classes: &ClassRegistry,
    class: &ClassMetadata,
) -> Vec<(AttributeMetadata, Option<String>)> {
    let mut found: Vec<_> = class
        .attributes
        .iter()
        .map(|attribute| (attribute.clone(), None))
        .collect();
    let mut seen: Vec<String> = Vec::new();
    let mut current = Some(Arc::new(class.clone()));
    while let Some(declaring) = current {
        for method in &declaring.methods {
            let name = method.name.to_ascii_lowercase();
            if !seen.contains(&name) {
                seen.push(name);
                found.extend(
                    method
                        .attributes
                        .iter()
                        .map(|attribute| (attribute.clone(), Some(method.name.clone()))),
                );
            }
        }
        current = declaring
            .parent
            .as_deref()
            .and_then(|parent| classes.class(parent));
    }
    found
}

/// The listeners that were built to listen to the events of all the
/// workflows: their attribute has no transition or place.
fn unscoped_listeners(
    classes: &ClassRegistry,
    class: &ClassMetadata,
) -> Result<Vec<(String, String)>> {
    if classes.class(AS_EVENT_LISTENER).is_none() {
        return Ok(Vec::new());
    }
    let mut unscoped = Vec::new();
    for (attribute, method) in listener_attributes(classes, class) {
        let Some(attribute_class) = classes.class(&attribute.class) else {
            continue;
        };
        if !classes.is_a(&attribute.class, AS_EVENT_LISTENER)
            || !attribute_class
                .traits
                .iter()
                .any(|name| name == BUILD_EVENT_NAME_TRAIT)
        {
            continue;
        }
        let Some(constructor) = &attribute_class.constructor else {
            continue;
        };
        let listener = constructor.call(&attribute.arguments)?;
        let properties = listener
            .as_object()
            .map_or_default(|listener| listener.properties());
        let event = tag_text(&properties, "event");
        if event.matches('.').count() == 1 {
            let method = opt_string(&properties, "method")
                .or(method)
                .unwrap_or_default();
            unscoped.push((event, method));
        }
    }
    Ok(unscoped)
}

/// `resolveListeners($definition, $class, $workflowName)`: makes the
/// listeners of a workflow class listen to the events of its workflow when
/// their attribute does not define the "workflow" argument.
fn resolve_listeners(
    definition: &Definition,
    classes: &ClassRegistry,
    class: &ClassMetadata,
    workflow_name: &str,
) -> Result<()> {
    let unscoped = unscoped_listeners(classes, class)?;
    let prefix = placeholder_prefix();
    let mut resolved = false;
    let tags: Vec<PhpArray> = definition
        .tag(LISTENER_TAG)
        .values()
        .map(|tag| {
            let mut tag = tag.as_array().cloned().unwrap_or_default();
            let event = tag_text(&tag, "event");
            let scoped = event.strip_prefix(&prefix).or_else(|| {
                let method = tag_text(&tag, "method");
                unscoped
                    .iter()
                    .any(|(e, m)| *e == event && *m == method)
                    .then(|| event.strip_prefix("workflow."))
                    .flatten()
            });
            if let Some(event) = scoped {
                tag.insert(
                    "event",
                    Value::from(format!("workflow.{workflow_name}.{event}")),
                );
                resolved = true;
            }
            tag
        })
        .collect();

    if resolved {
        definition.clear_tag(LISTENER_TAG);
        for tag in tags {
            definition.add_tag(LISTENER_TAG, tag);
        }
    }
    Ok(())
}

/// The ids of the workflow services, by the name of the workflow.
fn workflow_ids(container: &mut ContainerBuilder) -> Result<Vec<(String, String)>> {
    let mut ids = Vec::new();
    for (id, tags) in container.find_tagged_service_ids("workflow", false)?.iter() {
        for tag in tags.values().filter_map(Value::as_array) {
            if let Some(name) = opt_string(tag, "name") {
                ids.retain(|(existing, _)| *existing != name);
                ids.push((name, id.to_owned()));
            }
        }
    }
    Ok(ids)
}

impl CompilerPassInterface for WorkflowAttributePass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let mut workflow_ids = workflow_ids(container)?;
        let mut node = None;
        let tagged = container.find_tagged_service_ids(ATTRIBUTE_TAG, true)?;
        for (id, _) in tagged.iter() {
            let definition = container.get_definition(id)?;
            definition.clear_tag(ATTRIBUTE_TAG);

            if !container.has_definition("workflow.registry") {
                return Err(Error::logic(format!(
                    "The \"{id}\" service uses the \"#[{}]\" attribute but workflows are disabled; enable them in the \"workflow\" configuration.",
                    AsWorkflow::CLASS
                )));
            }

            let class = container
                .get_parameter_bag()
                .resolve_value(&definition.class().map_or(Value::Null, Value::from), &[])?;
            let class = string(&class);
            let reflection = container
                .get_reflection_class(Some(&class), true)?
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::Other("Error".to_owned()),
                        "Call to a member function getAttributes() on null",
                    )
                })?;
            let classes = container.class_registry();
            let attribute = as_workflow(&classes, id, &reflection)?;

            if node.is_none() {
                node = Some(workflows_node(container)?);
            }
            let config =
                AttributeReader::new().read(&attribute, &reflection, &classes, Some(container))?;
            let workflows = match &node {
                Some(node) => Processor::new()
                    .process(node, &PhpArray::list([Value::Array(config)]))
                    .map_err(|e| {
                        let error = from_config_error(&e);
                        if !e.class().is_invalid_configuration() {
                            return error;
                        }
                        Error::logic(format!(
                            "The workflow defined by \"{class}\" is invalid: {}",
                            error.message()
                        ))
                        .with_previous(error)
                    })?,
                None => config,
            };
            let Some((name, Value::Array(workflow))) = workflows.iter().next() else {
                continue;
            };
            let name = key(name);

            if let Some((_, existing)) = workflow_ids.iter().find(|(n, _)| *n == name) {
                return Err(Error::logic(format!(
                    "The workflow \"{name}\" defined by \"{class}\" is already defined by the \"{existing}\" service."
                )));
            }
            workflow_ids.push((name.clone(), id.to_owned()));
            let workflow_id = WorkflowServiceRegistrar::new().register(
                container,
                &name,
                workflow,
                Some(&class),
            )?;

            if uses_workflow_trait(&classes, &reflection) {
                definition.add_method_call(
                    "setWorkflow",
                    php_array![Reference::new(workflow_id.as_str())],
                    false,
                )?;
            }

            resolve_listeners(&definition, &classes, &reflection, &name)?;
        }

        let prefix = placeholder_prefix();
        for (id, definition) in container.get_definitions().iter() {
            for tag in definition.tag(LISTENER_TAG).values() {
                let Some(tag) = tag.as_array() else { continue };
                if tag_text(tag, "event").starts_with(&prefix) {
                    return Err(Error::logic(format!(
                        "The \"{}()\" listener of the \"{id}\" service listens to a transition or a place without defining the \"workflow\" argument of its attribute; set it, or move the listener to a class using the \"#[{}]\" attribute.",
                        opt_string(tag, "method").unwrap_or_else(|| "__invoke".to_owned()),
                        AsWorkflow::CLASS
                    )));
                }
            }
        }
        Ok(())
    }
}
