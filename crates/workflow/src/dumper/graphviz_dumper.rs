//! Port of Symfony\Component\Workflow\Dumper\GraphvizDumper.php: a
//! workflow as a Graphviz `dot` graph.
//!
//! The protected methods are this module's crate functions, so that
//! `StateMachineGraphvizDumper` (a subclass upstream) reuses them. The
//! places, transitions and their attributes are PHP arrays as upstream,
//! because their key order is the order of the attributes in the output.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Dumper/GraphvizDumper.php

use std::fmt::Write as _;
use std::sync::LazyLock;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};

use crate::definition::Definition;
use crate::dumper::DumperInterface;
use crate::marking::Marking;
use crate::metadata::MetadataSubject;
use crate::php;

/// `GraphvizDumper::$defaultOptions`.
pub(crate) static DEFAULT_OPTIONS: LazyLock<PhpArray> = LazyLock::new(|| {
    php_array![
        "graph" => php_array!["ratio" => "compress", "rankdir" => "LR"],
        "node" => php_array![
            "fontsize" => "9",
            "fontname" => "Arial",
            "color" => "#333333",
            "fillcolor" => "lightblue",
            "fixedsize" => "false",
            "width" => "1",
        ],
        "edge" => php_array![
            "fontsize" => "9",
            "fontname" => "Arial",
            "color" => "#333333",
            "arrowhead" => "normal",
            "arrowsize" => "0.5",
        ],
    ]
});

#[derive(Debug, Clone, Copy, Default)]
pub struct GraphvizDumper;

impl GraphvizDumper {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Dumper\\GraphvizDumper";
}

impl DumperInterface for GraphvizDumper {
    fn dump(
        &self,
        definition: &Definition,
        marking: Option<&Marking>,
        options: &PhpArray,
    ) -> String {
        let with_metadata = with_metadata(options);
        let empty = PhpArray::new();
        let listeners = match options.get(&Key::from("listeners")) {
            Some(Value::Array(listeners)) => listeners,
            _ => &empty,
        };

        let places = find_places(definition, with_metadata, marking);
        let transitions = find_transitions(definition, with_metadata, listeners);
        let edges = find_edges(definition);

        let options = php::array_replace_recursive(&DEFAULT_OPTIONS, options);
        let label = format_label(definition, with_metadata, &options);

        start_dot(&options, &label)
            + &add_places(&places)
            + &add_transitions(&transitions)
            + &add_edges(&edges)
            + end_dot()
    }
}

/// `$options['with-metadata'] ?? false`, as a condition.
pub(crate) fn with_metadata(options: &PhpArray) -> bool {
    options
        .get(&Key::from("with-metadata"))
        .is_some_and(Value::is_truthy)
}

fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key))
}

fn array_of(value: Option<&Value>) -> PhpArray {
    match value {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    }
}

fn not_null(value: &Value) -> bool {
    !matches!(value, Value::Null)
}

/// A place: its id (the place name) and its attributes.
pub(crate) struct Place {
    id: String,
    attributes: PhpArray,
}

/// `findPlaces($definition, $withMetadata, $marking)`.
pub(crate) fn find_places(
    definition: &Definition,
    with_metadata: bool,
    marking: Option<&Marking>,
) -> Vec<Place> {
    let workflow_metadata = definition.get_metadata_store();
    let mut places = Vec::new();
    for place in definition.places() {
        let mut attributes = PhpArray::new();
        if definition.get_initial_places().contains(place) {
            attributes.insert("style", Value::string("filled"));
        }
        if marking.is_some_and(|m| m.has(place)) {
            attributes.insert("color", Value::string("#FF0000"));
            attributes.insert("shape", Value::string("doublecircle"));
        }
        let background_color =
            workflow_metadata.get_metadata("bg_color", MetadataSubject::Place(place));
        if not_null(&background_color) {
            attributes.insert("style", Value::string("filled"));
            attributes.insert("fillcolor", background_color);
        }
        let mut metadata = if with_metadata {
            workflow_metadata.get_place_metadata(place)
        } else {
            PhpArray::new()
        };
        let label = workflow_metadata.get_metadata("label", MetadataSubject::Place(place));
        if not_null(&label) {
            attributes.insert("name", label);
            if with_metadata {
                // Don't include label in metadata if already used as name
                metadata.remove(&Key::from("label"));
            }
        }
        insert_before_name(&mut attributes, metadata);
        places.push(Place {
            id: place.clone(),
            attributes,
        });
    }
    places
}

/// `$attributes['metadata'] = ...` is set before `$attributes['name']`
/// upstream: keep that key order.
fn insert_before_name(attributes: &mut PhpArray, metadata: PhpArray) {
    let name = attributes.remove(&Key::from("name"));
    attributes.insert("metadata", Value::Array(metadata));
    if let Some(name) = name {
        attributes.insert("name", name);
    }
}

/// A transition box.
pub(crate) struct TransitionNode {
    attributes: PhpArray,
    name: Value,
    metadata: PhpArray,
}

/// `findTransitions($definition, $withMetadata, $listeners)`.
pub(crate) fn find_transitions(
    definition: &Definition,
    with_metadata: bool,
    listeners: &PhpArray,
) -> Vec<TransitionNode> {
    let workflow_metadata = definition.get_metadata_store();
    let mut transitions = Vec::new();
    for (k, transition) in definition.get_transitions().iter().enumerate() {
        let mut attributes = php_array!["shape" => "box", "regular" => true];
        let subject = MetadataSubject::Transition(transition);
        let background_color = workflow_metadata.get_metadata("bg_color", subject);
        if not_null(&background_color) {
            attributes.insert("style", Value::string("filled"));
            attributes.insert("fillcolor", background_color);
        }
        let mut name = workflow_metadata.get_metadata("label", subject);
        if !not_null(&name) {
            name = Value::string(transition.get_name());
        }

        let mut metadata = PhpArray::new();
        if with_metadata {
            metadata = workflow_metadata.get_transition_metadata(transition);
            metadata.remove(&Key::from("label"));
            metadata.remove(&Key::from("bg_color"));
        }
        let transition_listeners = array_of(get(listeners, &format!("transition__{k}")));
        let mut i = 0;
        for (_, event_listeners) in transition_listeners.iter() {
            let Value::Array(event_listeners) = event_listeners else {
                continue;
            };
            for (_, details) in event_listeners.iter() {
                let Value::Array(details) = details else {
                    continue;
                };
                let title = if let Some(Value::Array(expressions)) =
                    get(details, "guardExpressions")
                {
                    let expressions: Vec<String> = expressions.values().map(php::string).collect();
                    Value::string(format!("Guard: {}", expressions.join(" && ")))
                } else {
                    get(details, "title").cloned().unwrap_or(Value::Null)
                };
                metadata.insert(format!("Listener #{i}"), title);
                i += 1;
            }
        }

        transitions.push(TransitionNode {
            attributes,
            name,
            metadata,
        });
    }
    transitions
}

/// `addPlaces($places)`.
pub(crate) fn add_places(places: &[Place]) -> String {
    let mut code = String::new();
    for place in places {
        let mut attributes = place.attributes.clone();
        let place_name = match attributes.remove(&Key::from("name")) {
            Some(name) => name,
            None => Value::string(place.id.as_str()),
        };
        let mut metadata = array_of(attributes.get(&Key::from("metadata")));
        metadata.remove(&Key::from("bg_color"));
        let description = metadata
            .remove(&Key::from("description"))
            .unwrap_or(Value::Null);
        let description_label = description_label(&description);
        let escaped_label = format!(
            "<<B>{}</B>{}{}>",
            escape_html(&place_name),
            add_metadata(&metadata, true),
            description_label
        );
        // Don't include metadata in default attributes used to format the place
        attributes.remove(&Key::from("metadata"));

        let _ = writeln!(
            code,
            "  place_{} [label={}, shape=circle{}];",
            dotize(&place.id),
            escaped_label,
            add_attributes(&attributes)
        );
    }
    code
}

/// `sprintf('<BR/><I>%s</I>', ...)` of a description, or nothing.
fn description_label(description: &Value) -> String {
    if not_null(description) {
        format!("<BR/><I>{}</I>", escape_html(description))
    } else {
        String::new()
    }
}

/// `addTransitions($transitions)`.
fn add_transitions(transitions: &[TransitionNode]) -> String {
    let mut code = String::new();
    for (i, transition) in transitions.iter().enumerate() {
        let mut metadata = transition.metadata.clone();
        let description = metadata
            .remove(&Key::from("description"))
            .unwrap_or(Value::Null);
        let escaped_label = format!(
            "<<B>{}</B>{}{}>",
            escape_html(&transition.name),
            add_metadata(&metadata, true),
            description_label(&description)
        );
        let _ = writeln!(
            code,
            "  transition_{} [label={},{}];",
            dotize(&i.to_string()),
            escaped_label,
            add_attributes(&transition.attributes)
        );
    }
    code
}

/// An edge between a place and a transition box.
struct Edge {
    from: String,
    to: String,
    from_place: bool,
    transition_number: usize,
    weight: i64,
}

/// `findEdges($definition)`.
fn find_edges(definition: &Definition) -> Vec<Edge> {
    let workflow_metadata = definition.get_metadata_store();
    let mut edges = Vec::new();
    for (i, transition) in definition.get_transitions().iter().enumerate() {
        let label =
            workflow_metadata.get_metadata("label", MetadataSubject::Transition(transition));
        let transition_name = if not_null(&label) {
            php::string(&label)
        } else {
            transition.get_name().to_owned()
        };
        for arc in transition.froms() {
            edges.push(Edge {
                from: arc.place.clone(),
                to: transition_name.clone(),
                from_place: true,
                transition_number: i,
                weight: arc.weight,
            });
        }
        for arc in transition.tos() {
            edges.push(Edge {
                from: transition_name.clone(),
                to: arc.place.clone(),
                from_place: false,
                transition_number: i,
                weight: arc.weight,
            });
        }
    }
    edges
}

/// `addEdges($edges)`.
fn add_edges(edges: &[Edge]) -> String {
    let mut code = String::new();
    for edge in edges {
        let weight = if edge.weight > 1 {
            format!(",label=\"{}\"", escape(&Value::Int(edge.weight)))
        } else {
            String::new()
        };
        let number = dotize(&edge.transition_number.to_string());
        if edge.from_place {
            let _ = writeln!(
                code,
                "  place_{} -> transition_{} [style=\"solid\"{}];",
                dotize(&edge.from),
                number,
                weight
            );
        } else {
            let _ = writeln!(
                code,
                "  transition_{} -> place_{} [style=\"solid\"{}];",
                number,
                dotize(&edge.to),
                weight
            );
        }
    }
    code
}

/// `startDot($options, $label)`.
pub(crate) fn start_dot(options: &PhpArray, label: &str) -> String {
    format!(
        "digraph workflow {{\n  {}{}\n  node [{}];\n  edge [{}];\n\n",
        add_options(&array_of(get(options, "graph"))),
        if label != "\"\"" && label != "<>" {
            format!(" label={label}")
        } else {
            String::new()
        },
        add_options(&array_of(get(options, "node"))),
        add_options(&array_of(get(options, "edge")))
    )
}

/// `endDot()`.
pub(crate) fn end_dot() -> &'static str {
    "}\n"
}

/// `dotize($id)`: `hash('sha1', $id)`.
pub(crate) fn dotize(id: &str) -> String {
    php::sha1(id)
}

/// `escape(string|bool $value)`.
pub(crate) fn escape(value: &Value) -> String {
    match value {
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) => "0".to_owned(),
        other => php::addslashes(&php::string(other)),
    }
}

/// `escapeHtml($value)`.
pub(crate) fn escape_html(value: &Value) -> String {
    let string = match value {
        Value::Bool(true) => return "1".to_owned(),
        Value::Bool(false) => return "0".to_owned(),
        Value::Null => return String::new(),
        Value::Array(_) => php::json_encode(value),
        Value::Object(object) if object.to_php_string().is_none() => php::json_encode(value),
        other => php::string(other),
    };
    // Graphviz interprets escape sequences like \N in HTML labels too
    php::htmlspecialchars_xml1(&string).replace('\\', "\\\\")
}

/// `addAttributes($attributes)`.
pub(crate) fn add_attributes(attributes: &PhpArray) -> String {
    let code: Vec<String> = attributes
        .iter()
        .map(|(k, v)| format!("{}=\"{}\"", key_string(k), escape(v)))
        .collect();
    if code.is_empty() {
        String::new()
    } else {
        format!(" {}", code.join(" "))
    }
}

fn key_string(key: &Key) -> String {
    php::string(&key.to_value())
}

/// `formatLabel($definition, $withMetadata, $options)`.
pub(crate) fn format_label(
    definition: &Definition,
    with_metadata: bool,
    options: &PhpArray,
) -> String {
    let current_label = match get(options, "label") {
        None | Some(Value::Null) => Value::string(""),
        Some(label) => label.clone(),
    };

    if !with_metadata {
        // Only currentLabel to handle. If null, will be translated to empty string
        return format!("\"{}\"", escape(&current_label));
    }
    let mut workflow_metadata = definition.get_metadata_store().get_workflow_metadata();
    workflow_metadata.remove(&Key::from("bg_color"));
    let description = workflow_metadata
        .remove(&Key::from("description"))
        .unwrap_or(Value::Null);
    let description = if not_null(&description) {
        format!("<I>{}</I>", escape_html(&description))
    } else {
        String::new()
    };

    if php::string(&current_label).is_empty() {
        let metadata = add_metadata(&workflow_metadata, false);
        let separator = if !metadata.is_empty() && !description.is_empty() {
            "<BR/>"
        } else {
            ""
        };
        return format!("<{metadata}{separator}{description}>");
    }

    format!(
        "<<B>{}</B>{}{}{}>",
        escape_html(&current_label),
        add_metadata(&workflow_metadata, true),
        if description.is_empty() { "" } else { "<BR/>" },
        description
    )
}

/// `addOptions($options)`.
fn add_options(options: &PhpArray) -> String {
    let code: Vec<String> = options
        .iter()
        .map(|(k, v)| format!("{}=\"{}\"", key_string(k), php::string(v)))
        .collect();
    code.join(" ")
}

/// `addMetadata($metadata, $lineBreakFirstIfNotEmpty)`.
fn add_metadata(metadata: &PhpArray, line_break_first_if_not_empty: bool) -> String {
    let mut code = String::new();
    let mut skip_separator = !line_break_first_if_not_empty;
    for (key, value) in metadata.iter() {
        if !skip_separator {
            code.push_str("<BR/>");
        }
        skip_separator = false;
        let _ = write!(
            code,
            "{}: {}",
            escape_html(&key.to_value()),
            escape_html(value)
        );
    }
    code
}
