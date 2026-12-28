//! Port of Symfony\Component\Workflow\Command\WorkflowDumpCommand.php:
//! `workflow:dump`, the graph of a workflow in the DOT, `PlantUML` or
//! Mermaid format.
//!
//! The `ServiceProviderInterface` of the workflows is [`Workflows`]: the
//! names, in order, with what gives each workflow.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Command/WorkflowDumpCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, REQUIRED};
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_event_dispatcher::ListenerIntrospectionInterface;

use crate::debug::{ListenerExtractor, TraceableWorkflow};
use crate::dumper::{
    DumperInterface, GraphvizDumper, MermaidDumper, PlantUmlDumper, StateMachineGraphvizDumper,
};
use crate::marking::Marking;
use crate::workflow::Workflow;
use crate::workflow_interface::WorkflowInterface;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// What gives a workflow (a service locator's factory).
pub type WorkflowFactory = Arc<dyn Fn() -> Arc<dyn WorkflowInterface> + Send + Sync>;

/// `ServiceProviderInterface $workflows`: name => factory, in order.
pub type Workflows = Vec<(String, WorkflowFactory)>;

/// `WorkflowDumpCommand::DUMP_FORMAT_OPTIONS`.
const DUMP_FORMAT_OPTIONS: [&str; 3] = ["puml", "mermaid", "dot"];

/// `class WorkflowDumpCommand extends Command` (`@final`).
pub struct WorkflowDumpCommand {
    workflows: Workflows,
    listener_extractor: Option<ListenerExtractor>,
}

impl WorkflowDumpCommand {
    /// `WorkflowDumpCommand::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Command\\WorkflowDumpCommand";

    /// `new WorkflowDumpCommand($workflows, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `Command::__construct()` throws.
    pub fn command(
        workflows: Workflows,
        dispatcher: Option<Arc<dyn ListenerIntrospectionInterface>>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                workflows,
                listener_extractor: dispatcher.map(|d| ListenerExtractor::new(Some(d))),
            },
            None,
        )
    }
}

/// A workflow error thrown out of the command.
#[expect(
    clippy::needless_pass_by_value,
    reason = "used as map_err(workflow_error)"
)]
fn workflow_error(error: crate::Error) -> ConsoleError {
    ConsoleError::Other {
        class: error.class_name().to_owned(),
        message: error.message().to_owned(),
    }
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl CommandHandler for WorkflowDumpCommand {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "workflow:dump",
            Some("Dump a workflow"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "name",
                Some(REQUIRED),
                "A workflow name",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_argument(
                "marking",
                Some(IS_ARRAY),
                "A marking (a list of places)",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "label",
                Shortcut::One("l"),
                Some(VALUE_REQUIRED),
                "Label a graph",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "with-metadata",
                Shortcut::None,
                Some(VALUE_NONE),
                "Include the workflow's metadata in the dumped graph",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "with-listeners",
                Shortcut::None,
                Some(VALUE_NONE),
                "Include the workflow's listeners in the dumped graph",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "dump-format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!("The dump format [{}]", DUMP_FORMAT_OPTIONS.join("|")),
                Value::from("dot"),
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command dumps the graphical representation of a\n",
                "workflow in different formats\n",
                "\n",
                "<info>DOT</info>:  %command.invocation% <workflow name> | dot -Tpng > workflow.png\n",
                "<info>PUML</info>: %command.invocation% <workflow name> --dump-format=puml | java -jar plantuml.jar -p > workflow.png\n",
                "<info>MERMAID</info>: %command.invocation% <workflow name> --dump-format=mermaid | mmdc -o workflow.svg",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let workflow_name = text(&input.get_argument("name")?);

        let Some((_, factory)) = self
            .workflows
            .iter()
            .find(|(name, _)| *name == workflow_name)
        else {
            return Err(ConsoleError::InvalidArgument(format!(
                "The workflow named \"{workflow_name}\" cannot be found."
            )));
        };
        let mut workflow = factory();
        if let Some(traceable) = workflow.as_ref().downcast_ref::<TraceableWorkflow>() {
            workflow = traceable.get_inner().clone();
        }
        let is_state_machine = workflow
            .as_ref()
            .downcast_ref::<Workflow>()
            .is_some_and(Workflow::is_state_machine)
            || workflow.class() == Workflow::STATE_MACHINE_CLASS;
        let definition = workflow.get_definition();

        let dumper: Box<dyn DumperInterface> =
            match text(&input.get_option("dump-format")?).as_str() {
                "puml" => {
                    let transition_type = if is_state_machine {
                        PlantUmlDumper::STATEMACHINE_TRANSITION
                    } else {
                        PlantUmlDumper::WORKFLOW_TRANSITION
                    };
                    Box::new(PlantUmlDumper::new(transition_type).map_err(workflow_error)?)
                }
                "mermaid" => {
                    let transition_type = if is_state_machine {
                        MermaidDumper::TRANSITION_TYPE_STATEMACHINE
                    } else {
                        MermaidDumper::TRANSITION_TYPE_WORKFLOW
                    };
                    Box::new(
                        MermaidDumper::new(transition_type, MermaidDumper::DIRECTION_LEFT_TO_RIGHT)
                            .map_err(workflow_error)?,
                    )
                }
                _ if is_state_machine => Box::new(StateMachineGraphvizDumper),
                _ => Box::new(GraphvizDumper),
            };

        let mut marking = Marking::new();

        if let Value::Array(places) = input.get_argument("marking")? {
            for place in places.values() {
                marking.mark(&text(place));
            }
        }

        let listeners = if input.get_option("with-listeners")?.is_truthy() {
            let Some(listener_extractor) = &self.listener_extractor else {
                return Err(ConsoleError::InvalidArgument(
                    "You cannot use the \"--with-listeners\" option if a dispatcher is not injected in the constructor.".to_owned(),
                ));
            };
            listener_extractor
                .extract_listeners(&workflow_name, definition)
                .map_err(workflow_error)?
        } else {
            PhpArray::new()
        };

        let options = php_array![
            "name" => workflow_name.as_str(),
            "with-metadata" => input.get_option("with-metadata")?,
            "listeners" => listeners,
            "nofooter" => true,
            "label" => input.get_option("label")?,
        ];
        output.writeln(&dumper.dump(definition, Some(&marking), &options))?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("name") {
            let names: Vec<Value> = self
                .workflows
                .iter()
                .map(|(name, _)| Value::from(name.as_str()))
                .collect();
            suggestions.suggest_values(&names);
        }

        if input.must_suggest_option_values_for("dump-format") {
            let formats: Vec<Value> = DUMP_FORMAT_OPTIONS
                .iter()
                .map(|f| Value::from(*f))
                .collect();
            suggestions.suggest_values(&formats);
        }
        Ok(())
    }
}
