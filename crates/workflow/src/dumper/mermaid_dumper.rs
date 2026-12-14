//! Port of Symfony\Component\Workflow\Dumper\MermaidDumper.php: a
//! workflow or a state machine as a Mermaid flowchart.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Dumper/MermaidDumper.php

use std::collections::HashMap;
use std::fmt::Write as _;

use php_value::{Key, PhpArray, Value};

use crate::arc::Arc;
use crate::definition::Definition;
use crate::dumper::DumperInterface;
use crate::exception::{Error, Result};
use crate::marking::Marking;
use crate::php;

#[derive(Debug, Clone)]
pub struct MermaidDumper {
    transition_type: String,
    direction: String,
}

impl MermaidDumper {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Dumper\\MermaidDumper";

    pub const DIRECTION_TOP_TO_BOTTOM: &'static str = "TB";
    pub const DIRECTION_TOP_DOWN: &'static str = "TD";
    pub const DIRECTION_BOTTOM_TO_TOP: &'static str = "BT";
    pub const DIRECTION_RIGHT_TO_LEFT: &'static str = "RL";
    pub const DIRECTION_LEFT_TO_RIGHT: &'static str = "LR";

    const VALID_DIRECTIONS: [&'static str; 5] = [
        Self::DIRECTION_TOP_TO_BOTTOM,
        Self::DIRECTION_TOP_DOWN,
        Self::DIRECTION_BOTTOM_TO_TOP,
        Self::DIRECTION_RIGHT_TO_LEFT,
        Self::DIRECTION_LEFT_TO_RIGHT,
    ];

    pub const TRANSITION_TYPE_STATEMACHINE: &'static str = "statemachine";
    pub const TRANSITION_TYPE_WORKFLOW: &'static str = "workflow";

    const VALID_TRANSITION_TYPES: [&'static str; 2] = [
        Self::TRANSITION_TYPE_STATEMACHINE,
        Self::TRANSITION_TYPE_WORKFLOW,
    ];

    /// `new MermaidDumper($transitionType, $direction)`.
    pub fn new(transition_type: &str, direction: &str) -> Result<Self> {
        Self::validate_direction(direction)?;
        if !Self::VALID_TRANSITION_TYPES.contains(&transition_type) {
            return Err(Error::invalid_argument(format!(
                "Transition type \"{transition_type}\" is not valid, valid types are: \"{}\".",
                Self::VALID_TRANSITION_TYPES.join(", ")
            )));
        }
        Ok(Self {
            transition_type: transition_type.to_owned(),
            direction: direction.to_owned(),
        })
    }

    /// `validateDirection($direction)`.
    pub fn validate_direction(direction: &str) -> Result<()> {
        if Self::VALID_DIRECTIONS.contains(&direction) {
            Ok(())
        } else {
            Err(Error::invalid_argument(format!(
                "Direction \"{direction}\" is not valid, valid directions are: \"{}\".",
                Self::VALID_DIRECTIONS.join(", ")
            )))
        }
    }
}

impl DumperInterface for MermaidDumper {
    fn dump(
        &self,
        definition: &Definition,
        marking: Option<&Marking>,
        _options: &PhpArray,
    ) -> String {
        let mut link_count: i64 = 0;
        let mut place_name_map: HashMap<&str, String> = HashMap::new();
        let mut output = vec![format!("graph {}", self.direction)];

        let meta = definition.get_metadata_store();

        for (place_id, place) in definition.places().iter().enumerate() {
            let (place_node_name, place_node, place_style) = prepare_place(
                place_id,
                place,
                &meta.get_place_metadata(place),
                definition.get_initial_places().contains(place),
                marking.is_some_and(|m| m.has(place)),
                marking.map_or(0, |m| m.get_token_count(place)),
            );
            output.push(place_node);
            if !place_style.is_empty() {
                output.push(place_style);
            }
            place_name_map.insert(place, place_node_name);
        }

        for (transition_id, transition) in definition.get_transitions().iter().enumerate() {
            let transition_meta = meta.get_transition_metadata(transition);
            let transition_label = match transition_meta.get(&Key::from("label")) {
                Some(label) => php::string(label),
                None => transition.get_name().to_owned(),
            };

            for from_arc in transition.froms() {
                for to_arc in transition.tos() {
                    let transition_output =
                        if self.transition_type == Self::TRANSITION_TYPE_STATEMACHINE {
                            let from = &place_name_map[from_arc.place.as_str()];
                            let to = &place_name_map[to_arc.place.as_str()];
                            style_state_machine_transition(
                                &mut link_count,
                                from,
                                to,
                                &transition_label,
                                &transition_meta,
                            )
                        } else {
                            style_workflow_transition(
                                &mut link_count,
                                &place_name_map,
                                from_arc,
                                to_arc,
                                transition_id,
                                &transition_label,
                                &transition_meta,
                            )
                        };

                    for line in transition_output {
                        let existing: Vec<Value> =
                            output.iter().map(|l| Value::string(l.as_str())).collect();
                        if php::in_array_loose(&Value::string(line.as_str()), &existing) {
                            // additional links must be decremented again to align the styling
                            if line.find("-->").is_some_and(|position| position > 0) {
                                link_count -= 1;
                            }
                            continue;
                        }
                        output.push(line);
                    }
                }
            }
        }

        output.join("\n")
    }
}

/// `preparePlace(...)`: the node name, the node and its style.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the parameters of upstream's preparePlace()"
)]
fn prepare_place(
    place_id: usize,
    place_name: &str,
    meta: &PhpArray,
    is_initial: bool,
    has_marking: bool,
    token_count: i64,
) -> (String, String, String) {
    let mut place_label = match meta.get(&Key::from("label")) {
        Some(label) => php::string(label),
        None => place_name.to_owned(),
    };
    if 1 < token_count {
        let _ = write!(place_label, " ({token_count})");
    }
    let place_label = escape(&place_label);

    let place_node_name = format!("place{place_id}");
    let place_node = if is_initial {
        format!("{place_node_name}([{place_label}])")
    } else {
        format!("{place_node_name}(({place_label}))")
    };
    let place_style = style_node(meta, &place_node_name, has_marking);
    (place_node_name, place_node, place_style)
}

/// `styleNode($meta, $nodeName, $hasMarking)`.
fn style_node(meta: &PhpArray, node_name: &str, has_marking: bool) -> String {
    let mut node_styles = Vec::new();
    if let Some(color) = meta.get(&Key::from("bg_color")) {
        node_styles.push(format!("fill:{}", php::string(color)));
    }
    if has_marking {
        node_styles.push("stroke-width:4px".to_owned());
    }
    if node_styles.is_empty() {
        return String::new();
    }
    format!("style {node_name} {}", node_styles.join(","))
}

/// `escape($label)`.
fn escape(label: &str) -> String {
    // "#" goes first so that the entity written for the quote is not escaped again
    format!("\"{}\"", label.replace('#', "#35;").replace('"', "#quot;"))
}

/// `styleStateMachineTransition(...)`.
fn style_state_machine_transition(
    link_count: &mut i64,
    from: &str,
    to: &str,
    transition_label: &str,
    transition_meta: &PhpArray,
) -> Vec<String> {
    let mut transition_output = vec![format!(
        "{from}-->|{}|{to}",
        escape(transition_label).replace('\n', " ")
    )];
    let link_style = style_link(*link_count, transition_meta);
    if !link_style.is_empty() {
        transition_output.push(link_style);
    }
    *link_count += 1;
    transition_output
}

/// `styleWorkflowTransition(...)`.
fn style_workflow_transition(
    link_count: &mut i64,
    place_name_map: &HashMap<&str, String>,
    from: &Arc,
    to: &Arc,
    transition_id: usize,
    transition_label: &str,
    transition_meta: &PhpArray,
) -> Vec<String> {
    let mut transition_output = Vec::new();

    let transition_label = escape(transition_label);
    let transition_node_name = format!("transition{transition_id}");

    transition_output.push(format!("{transition_node_name}[{transition_label}]"));

    let transition_node_style = style_node(transition_meta, &transition_node_name, false);
    if !transition_node_style.is_empty() {
        transition_output.push(transition_node_style);
    }

    let from_name = &place_name_map[from.place.as_str()];
    if from.weight > 1 {
        transition_output.push(format!(
            "{from_name}-->|{}|{transition_node_name}",
            from.weight
        ));
    } else {
        transition_output.push(format!("{from_name}-->{transition_node_name}"));
    }
    let link_style = style_link(*link_count, transition_meta);
    if !link_style.is_empty() {
        transition_output.push(link_style);
    }
    *link_count += 1;

    let to_name = &place_name_map[to.place.as_str()];
    if to.weight > 1 {
        transition_output.push(format!("{transition_node_name}-->|{}|{to_name}", to.weight));
    } else {
        transition_output.push(format!("{transition_node_name}-->{to_name}"));
    }
    let link_style = style_link(*link_count, transition_meta);
    if !link_style.is_empty() {
        transition_output.push(link_style);
    }
    *link_count += 1;

    transition_output
}

/// `styleLink($transitionMeta)`.
fn style_link(link_count: i64, transition_meta: &PhpArray) -> String {
    match transition_meta.get(&Key::from("color")) {
        Some(color) => format!("linkStyle {link_count} stroke:{}", php::string(color)),
        None => String::new(),
    }
}
