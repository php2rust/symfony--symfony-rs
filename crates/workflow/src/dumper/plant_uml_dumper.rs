//! Port of Symfony\Component\Workflow\Dumper\PlantUmlDumper.php: a
//! workflow or a state machine as a `PlantUML` diagram.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Dumper/PlantUmlDumper.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};

use crate::definition::Definition;
use crate::dumper::DumperInterface;
use crate::exception::{Error, Result};
use crate::marking::Marking;
use crate::metadata::{MetadataStoreInterface, MetadataSubject};
use crate::php;
use crate::transition::Transition;

const INITIAL: &str = "<<initial>>";
const MARKED: &str = "<<marked>>";

/// `PHP_EOL` on Linux.
const EOL: &str = "\n";

/// `PlantUmlDumper::DEFAULT_OPTIONS`.
pub static DEFAULT_OPTIONS: LazyLock<PhpArray> = LazyLock::new(|| {
    php_array![
        "skinparams" => php_array![
            "titleBorderRoundCorner" => 15,
            "titleBorderThickness" => 2,
            "state" => php_array![
                format!("BackgroundColor{INITIAL}") => "#87b741",
                format!("BackgroundColor{MARKED}") => "#3887C6",
                "BorderColor" => "#3887C6",
                format!("BorderColor{MARKED}") => "Black",
                format!("FontColor{MARKED}") => "White",
            ],
            "agent" => php_array![
                "BackgroundColor" => "#ffffff",
                "BorderColor" => "#3887C6",
            ],
        ],
    ]
});

#[derive(Debug, Clone)]
pub struct PlantUmlDumper {
    transition_type: String,
}

impl PlantUmlDumper {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Dumper\\PlantUmlDumper";

    pub const STATEMACHINE_TRANSITION: &'static str = "arrow";
    pub const WORKFLOW_TRANSITION: &'static str = "square";
    pub const TRANSITION_TYPES: [&'static str; 2] =
        [Self::STATEMACHINE_TRANSITION, Self::WORKFLOW_TRANSITION];

    /// `new PlantUmlDumper($transitionType)`: PHP's own
    /// `\InvalidArgumentException` for another type.
    pub fn new(transition_type: &str) -> Result<Self> {
        if !Self::TRANSITION_TYPES.contains(&transition_type) {
            return Err(Error::spl_invalid_argument(format!(
                "Transition type '{transition_type}' does not exist."
            )));
        }
        Ok(Self {
            transition_type: transition_type.to_owned(),
        })
    }

    fn is_workflow_transition_type(&self) -> bool {
        self.transition_type == Self::WORKFLOW_TRANSITION
    }

    /// `initialize($options, $definition)`.
    fn initialize(&self, options: &PhpArray, definition: &Definition) -> Vec<String> {
        let workflow_metadata = definition.get_metadata_store();
        let mut options = options.clone();

        let mut code = Vec::new();
        if let Some(title) = isset(&options, "title") {
            code.push(format!("title {}", php::string(title)));
        }
        if let Some(name) = isset(&options, "name") {
            code.push(format!("title {}", php::string(name)));
        }

        // Add style from nodes
        for place in definition.places() {
            let background_color =
                workflow_metadata.get_metadata("bg_color", MetadataSubject::Place(place));
            if !matches!(background_color, Value::Null) {
                let key = format!(
                    "BackgroundColor<<{}>>",
                    color_id(&php::string(&background_color))
                );
                let mut skinparams = array_of(options.get(&Key::from("skinparams")));
                let mut state = array_of(skinparams.get(&Key::from("state")));
                state.insert(key, background_color);
                skinparams.insert("state", Value::Array(state));
                options.insert("skinparams", Value::Array(skinparams));
            }
        }

        if let Some(Value::Array(skinparams)) = options.get(&Key::from("skinparams")) {
            for (skinparam_key, skinparam_value) in skinparams.iter() {
                let skinparam_key = php::string(&skinparam_key.to_value());
                if !self.is_workflow_transition_type() && skinparam_key == "agent" {
                    continue;
                }
                let Value::Array(values) = skinparam_value else {
                    code.push(format!(
                        "skinparam {skinparam_key} {}",
                        php::string(skinparam_value)
                    ));
                    continue;
                };
                code.push(format!("skinparam {skinparam_key} {{"));
                for (key, value) in values.iter() {
                    code.push(format!(
                        "    {} {}",
                        php::string(&key.to_value()),
                        php::string(value)
                    ));
                }
                code.push("}".to_owned());
            }
        }

        code
    }
}

impl DumperInterface for PlantUmlDumper {
    fn dump(
        &self,
        definition: &Definition,
        marking: Option<&Marking>,
        options: &PhpArray,
    ) -> String {
        let options = php::array_replace_recursive(&DEFAULT_OPTIONS, options);

        let workflow_metadata = definition.get_metadata_store();

        let mut code = self.initialize(&options, definition);

        for place in definition.places() {
            code.push(get_state(place, definition, marking));
        }
        let mut transition_ids = Vec::new();
        if self.is_workflow_transition_type() {
            let mut names: HashMap<String, usize> = HashMap::new();
            let places = definition.places().iter().map(|place| escape(place));
            let transitions = definition
                .get_transitions()
                .iter()
                .map(|transition| escape(transition.get_name()));
            for name in places.chain(transitions) {
                *names.entry(name).or_default() += 1;
            }

            for (i, transition) in definition.get_transitions().iter().enumerate() {
                let transition_escaped = escape(transition.get_name());
                if names.get(&transition_escaped) == Some(&1) {
                    code.push(format!("agent {transition_escaped}"));
                    transition_ids.push(transition_escaped);
                } else {
                    let id = format!("transition_{i}");
                    code.push(format!("agent {transition_escaped} as {id}"));
                    transition_ids.push(id);
                }
            }
        }
        for (i, transition) in definition.get_transitions().iter().enumerate() {
            let transition_escaped = escape(transition.get_name());
            for from_arc in transition.froms() {
                let from_escaped = escape(&from_arc.place);
                for to_arc in transition.tos() {
                    let to_escaped = escape(&to_arc.place);
                    let transition_escaped_with_style = transition_escaped_with_style(
                        workflow_metadata.as_ref(),
                        transition,
                        &transition_escaped,
                    );

                    let arrow_color = workflow_metadata
                        .get_metadata("arrow_color", MetadataSubject::Transition(transition));
                    let transition_color = if matches!(arrow_color, Value::Null) {
                        String::new()
                    } else {
                        transition_color(&php::string(&arrow_color))
                    };

                    // The ids are those of the workflow transition type only.
                    if let Some(transition_id) = transition_ids.get(i) {
                        // Add label only if it has a style
                        let transition_label = if loose_equals(
                            &Value::string(transition_escaped_with_style.as_str()),
                            &Value::string(transition_escaped.as_str()),
                        ) {
                            String::new()
                        } else {
                            format!(": {transition_escaped_with_style}")
                        };

                        let lines = [
                            format!(
                                "{from_escaped} -{transition_color}-> {transition_id}{transition_label}"
                            ),
                            format!(
                                "{transition_id} -{transition_color}-> {to_escaped}{transition_label}"
                            ),
                        ];
                        for line in lines {
                            let existing: Vec<Value> =
                                code.iter().map(|l| Value::string(l.as_str())).collect();
                            if !php::in_array_loose(&Value::string(line.as_str()), &existing) {
                                code.push(line);
                            }
                        }
                    } else {
                        code.push(format!(
                            "{from_escaped} -{transition_color}-> {to_escaped}: {transition_escaped_with_style}"
                        ));
                    }
                }
            }
        }

        format!(
            "@startuml{EOL}allow_mixing{EOL}{}{EOL}@enduml",
            code.join(EOL)
        )
    }
}

/// `isset($options[$key])`.
fn isset<'a>(options: &'a PhpArray, key: &str) -> Option<&'a Value> {
    options
        .get(&Key::from(key))
        .filter(|v| !matches!(v, Value::Null))
}

fn array_of(value: Option<&Value>) -> PhpArray {
    match value {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    }
}

/// `escape($string)`.
fn escape(string: &str) -> String {
    // It's not possible to escape property double quote, so let's remove it
    format!("\"{}\"", string.replace('"', ""))
}

/// `getState($place, $definition, $marking)`.
fn get_state(place: &str, definition: &Definition, marking: Option<&Marking>) -> String {
    let workflow_metadata = definition.get_metadata_store();

    let place_escaped = escape(place).replace('\n', " ");

    let mut output = format!("state {place_escaped}");
    if definition.get_initial_places().iter().any(|p| p == place) {
        let _ = write!(output, " {INITIAL}");
    }
    if marking.is_some_and(|m| m.has(place)) {
        let _ = write!(output, " {MARKED}");
    }

    let background_color =
        workflow_metadata.get_metadata("bg_color", MetadataSubject::Place(place));
    if !matches!(background_color, Value::Null) {
        let _ = write!(output, " <<{}>>", color_id(&php::string(&background_color)));
    }

    let description = workflow_metadata.get_metadata("description", MetadataSubject::Place(place));
    if !matches!(description, Value::Null) {
        // array_filter(explode("\n", $description)): "" and "0" are dropped.
        for line in php::string(&description)
            .split('\n')
            .filter(|l| !l.is_empty() && *l != "0")
        {
            let _ = write!(output, "\n{place_escaped} : {line}");
        }
    }

    output
}

/// `getTransitionEscapedWithStyle($workflowMetadata, $transition, $to)`.
fn transition_escaped_with_style(
    workflow_metadata: &dyn MetadataStoreInterface,
    transition: &std::sync::Arc<Transition>,
    to: &str,
) -> String {
    let label = workflow_metadata.get_metadata("label", MetadataSubject::Transition(transition));
    let mut to = if matches!(label, Value::Null) {
        to.to_owned()
    } else {
        php::string(&label)
    };

    // Change new lines symbols to actual '\n' string,
    // PUML will render them as new lines
    to = to.replace('\n', "\\n");

    let color = workflow_metadata.get_metadata("color", MetadataSubject::Transition(transition));
    if !matches!(color, Value::Null) {
        let color = php::string(&color);
        // Close and open <font> before and after every '\n' string,
        // so that the style is applied properly on every line
        to = to.replace("\\n", &format!("</font>\\n<font color={color}>"));
        to = format!("<font color={color}>{to}</font>");
    }

    escape(&to)
}

/// `getTransitionColor($color)`.
fn transition_color(color: &str) -> String {
    // PUML format requires that color in transition have to be prefixed with “#”.
    if color.starts_with('#') {
        format!("[{color}]")
    } else {
        format!("[#{color}]")
    }
}

/// `getColorId($color)`: `ltrim($color, '#')`.
fn color_id(color: &str) -> &str {
    color.trim_start_matches('#')
}
