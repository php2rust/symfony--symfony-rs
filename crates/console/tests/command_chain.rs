//! `CommandChainTest`, with upstream's names and assertions. An input has
//! no identity here, so each one holds its own argument.
//!
//! Upstream: symfony/console Tests/CommandChainTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::SharedCommand;
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::command::command::{Code, Command, CommandHandler};
use php2rs_rustfony_console::command::invokable_command::Function;
use php2rs_rustfony_console::command_chain::CommandChain;
use php2rs_rustfony_console::input::input::Input;

type R = Result<(), ConsoleError>;

const UP_COMMAND: &str = "Symfony\\Component\\Console\\Tests\\ChainTestUpCommand";
const INVOKABLE: &str = "Symfony\\Component\\Console\\Tests\\ChainTestInvokable";
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";

/// `ChainTestUpCommand`.
struct ChainTestUpCommand;

impl CommandHandler for ChainTestUpCommand {
    fn class(&self) -> &'static str {
        UP_COMMAND
    }
}

fn plain(name: &str) -> Result<SharedCommand, ConsoleError> {
    Ok(SharedCommand::new(Command::new(Some(name), None)?))
}

fn up_command(name: &str) -> Result<SharedCommand, ConsoleError> {
    Ok(SharedCommand::new(Command::with_handler(
        ChainTestUpCommand,
        Some(name),
    )?))
}

/// A method of a `ChainTestInvokable`, whose class has the attribute
/// `#[AsCommand(name: 'docker:compose:up')]`.
fn method(method: &str) -> Code {
    let mut code = Function::method(INVOKABLE, method, Vec::new(), |_| Ok(Value::Int(0)));
    code.class_attribute = Some(AsCommand::new("docker:compose:up"));
    Code::from(code)
}

/// `(new Command($name))->setCode($code)`.
fn with_code(name: &str, code: Code) -> Result<SharedCommand, ConsoleError> {
    let mut command = Command::new(Some(name), None)?;
    command.set_code(code);
    Ok(SharedCommand::new(command))
}

/// `new ArrayInput([$marker])`.
fn input(marker: &str) -> Result<Input, ConsoleError> {
    Input::array(php_array![marker], None)
}

fn shown(input: Option<&Input>) -> Option<String> {
    input.map(Input::to_php_string)
}

#[track_caller]
fn assert_same(expected: &SharedCommand, actual: Option<SharedCommand>) {
    assert!(actual.is_some_and(|actual| expected.ptr_eq(&actual)));
}

#[test]
fn testChainAccess() -> R {
    let docker = plain("docker")?;
    let up = up_command("docker:compose:up")?;

    let chain = CommandChain::new(vec![
        (docker.clone(), input("docker-input")?),
        (up.clone(), input("up-input")?),
    ]);

    let [first, second] = chain.get_commands().try_into().expect("two commands");
    assert_same(&docker, Some(first));
    assert_same(&up, Some(second));
    let inputs: Vec<_> = chain
        .get_inputs()
        .into_iter()
        .map(Input::to_php_string)
        .collect();
    assert_eq!(["docker-input", "up-input"], *inputs);

    for (level, expected) in [
        ("docker", Some("docker-input")),
        ("docker:compose:up", Some("up-input")),
        (UP_COMMAND, Some("up-input")),
        ("nope", None),
    ] {
        assert_eq!(
            expected,
            shown(chain.get_input(level)).as_deref(),
            "{level}"
        );
    }

    assert_same(&docker, chain.get_command("docker"));
    assert_same(&up, chain.get_command(UP_COMMAND));
    assert!(chain.get_command("nope").is_none());
    Ok(())
}

#[test]
fn testClassLookupPrefersTheDeepestLevel() -> R {
    let docker = up_command("docker")?;
    let up = up_command("docker:compose:up")?;

    let chain = CommandChain::new(vec![
        (docker.clone(), input("docker-input")?),
        (up.clone(), input("up-input")?),
    ]);

    assert_same(&up, chain.get_command(UP_COMMAND));
    assert_same(&up, chain.get_command(COMMAND));
    assert_same(&docker, chain.get_command("docker"));
    Ok(())
}

#[test]
fn testLookupByInvokableClass() -> R {
    let up = SharedCommand::new(Command::new(
        Some("docker:compose:up"),
        Some(method("__invoke")),
    )?);

    let chain = CommandChain::new(vec![
        (plain("docker")?, input("docker-input")?),
        (up.clone(), input("up-input")?),
    ]);

    assert_same(&up, chain.get_command(INVOKABLE));
    assert_eq!(
        Some("up-input"),
        shown(chain.get_input(INVOKABLE)).as_deref()
    );
    Ok(())
}

#[test]
fn testLookupByTheClassBehindAClosure() -> R {
    let up = with_code("docker:compose:up", method("__invoke"))?;
    let down = with_code("docker:compose:down", method("down"))?;

    let chain = CommandChain::new(vec![
        (plain("docker")?, input("docker-input")?),
        (up, input("up-input")?),
        (down.clone(), input("down-input")?),
    ]);

    assert_same(&down, chain.get_command(INVOKABLE));
    assert_eq!(
        Some("down-input"),
        shown(chain.get_input(INVOKABLE)).as_deref()
    );
    assert_eq!(
        Some("up-input"),
        shown(chain.get_input("docker:compose:up")).as_deref()
    );
    Ok(())
}
