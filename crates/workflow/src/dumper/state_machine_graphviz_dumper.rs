//! Port of Symfony\Component\Workflow\Dumper\StateMachineGraphvizDumper.php:
//! a state machine as a Graphviz graph, with the transitions as edges
//! between places.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Dumper/StateMachineGraphvizDumper.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::definition::Definition;
use crate::dumper::DumperInterface;
use crate::dumper::graphviz_dumper::{
    DEFAULT_OPTIONS, add_attributes, add_places, dotize, end_dot, escape, find_places,
    format_label, start_dot, with_metadata,
};
use crate::marking::Marking;
use crate::metadata::MetadataSubject;
use crate::php;

#[derive(Debug, Clone, Copy, Default)]
pub struct StateMachineGraphvizDumper;

impl StateMachineGraphvizDumper {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\Dumper\\StateMachineGraphvizDumper";
}

impl DumperInterface for StateMachineGraphvizDumper {
    fn dump(
        &self,
        definition: &Definition,
        marking: Option<&Marking>,
        options: &PhpArray,
    ) -> String {
        let with_metadata = with_metadata(options);

        let places = find_places(definition, with_metadata, marking);
        let edges = find_edges(definition);

        let options = php::array_replace_recursive(&DEFAULT_OPTIONS, options);
        let label = format_label(definition, with_metadata, &options);

        start_dot(&options, &label) + &add_places(&places) + &add_edges(&edges) + end_dot()
    }
}

/// An edge from a place: the transition's name, the place it goes to and
/// its attributes.
struct Edge {
    name: Value,
    to: String,
    attributes: PhpArray,
}

/// `findEdges($definition)`: the edges by place, in the order PHP's
/// `$edges[$fromArc->place][]` keys them.
fn find_edges(definition: &Definition) -> Vec<(String, Vec<Edge>)> {
    let workflow_metadata = definition.get_metadata_store();
    let mut edges: Vec<(String, Vec<Edge>)> = Vec::new();
    for transition in definition.get_transitions() {
        let subject = MetadataSubject::Transition(transition);
        let mut attributes = PhpArray::new();

        let mut transition_name = workflow_metadata.get_metadata("label", subject);
        if matches!(transition_name, Value::Null) {
            transition_name = Value::string(transition.get_name());
        }
        let label_color = workflow_metadata.get_metadata("color", subject);
        if !matches!(label_color, Value::Null) {
            attributes.insert("fontcolor", label_color);
        }
        let arrow_color = workflow_metadata.get_metadata("arrow_color", subject);
        if !matches!(arrow_color, Value::Null) {
            attributes.insert("color", arrow_color);
        }

        for from_arc in transition.froms() {
            for to_arc in transition.tos() {
                let edge = Edge {
                    name: transition_name.clone(),
                    to: to_arc.place.clone(),
                    attributes: attributes.clone(),
                };
                match edges.iter_mut().find(|(place, _)| *place == from_arc.place) {
                    Some((_, list)) => list.push(edge),
                    None => edges.push((from_arc.place.clone(), vec![edge])),
                }
            }
        }
    }
    edges
}

/// `addEdges($edges)`.
fn add_edges(edges: &[(String, Vec<Edge>)]) -> String {
    let mut code = String::new();
    for (id, edges) in edges {
        for edge in edges {
            let _ = writeln!(
                code,
                "  place_{} -> place_{} [label=\"{}\" style=\"solid\"{}];",
                dotize(id),
                dotize(&edge.to),
                escape(&edge.name),
                add_attributes(&edge.attributes)
            );
        }
    }
    code
}
