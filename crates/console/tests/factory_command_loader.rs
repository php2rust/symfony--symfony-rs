//! `FactoryCommandLoaderTest`, with upstream's names and assertions.
//!
//! Upstream: symfony/console Tests/CommandLoader/FactoryCommandLoaderTest.php

use std::sync::Arc;

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::SharedCommand;
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::command_loader::command_loader_interface::CommandLoaderInterface;
use php2rs_rustfony_console::command_loader::factory_command_loader::{
    CommandFactory, FactoryCommandLoader,
};

type R = Result<(), ConsoleError>;

fn factory(name: &'static str) -> CommandFactory {
    Arc::new(move || Ok(SharedCommand::new(Command::new(Some(name), None)?)))
}

fn loader() -> FactoryCommandLoader {
    FactoryCommandLoader::new(vec![
        ("foo".to_owned(), factory("foo")),
        ("bar".to_owned(), factory("bar")),
    ])
}

#[test]
fn testHas() -> R {
    let loader = loader();

    assert!(loader.has("foo")?);
    assert!(loader.has("bar")?);
    assert!(!loader.has("baz")?);
    Ok(())
}

#[test]
fn testGet() -> R {
    let loader = loader();

    assert_eq!(Some("foo"), loader.get("foo")?.lock().get_name());
    assert_eq!(Some("bar"), loader.get("bar")?.lock().get_name());
    Ok(())
}

#[test]
fn testGetUnknownCommandThrows() {
    let error = FactoryCommandLoader::new(Vec::new())
        .get("unknown")
        .err()
        .map(|e| e.class().to_owned());
    assert_eq!(
        Some("Symfony\\Component\\Console\\Exception\\CommandNotFoundException".to_owned()),
        error
    );
}

#[test]
fn testGetCommandNames() -> R {
    let loader = loader();

    assert_eq!(vec!["foo", "bar"], loader.get_names()?);
    Ok(())
}
