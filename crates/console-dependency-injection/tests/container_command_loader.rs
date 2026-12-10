//! `ContainerCommandLoaderTest`, in this crate because it builds the
//! loader on symfony-dependency-injection's `ServiceLocator`.
//!
//! Upstream: symfony/console Tests/CommandLoader/ContainerCommandLoaderTest.php

use std::sync::Arc;

use symfony_console::ConsoleError;
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_console::command_loader::command_loader_interface::CommandLoaderInterface;
use symfony_console::command_loader::container_command_loader::ContainerCommandLoader;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};

type R = Result<(), ConsoleError>;

/// `static fn () => new Command($name)`.
fn command_factory(name: &'static str) -> LocatorEntry {
    LocatorEntry::new(move |_| {
        Ok(SharedCommand::new(Command::new(Some(name), None).unwrap()).to_value())
    })
}

/// `new ContainerCommandLoader(new ServiceLocator([...]), ['foo' => 'foo-service', 'bar' => 'bar-service'])`.
fn loader() -> ContainerCommandLoader {
    ContainerCommandLoader::new(
        Arc::new(ServiceLocator::new(vec![
            ("foo-service".to_owned(), command_factory("foo")),
            ("bar-service".to_owned(), command_factory("bar")),
        ])),
        vec![
            ("foo".to_owned(), "foo-service".to_owned()),
            ("bar".to_owned(), "bar-service".to_owned()),
        ],
    )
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

    assert_eq!(Some("foo"), loader.get("foo")?.name().as_deref());
    assert_eq!(Some("bar"), loader.get("bar")?.name().as_deref());
    Ok(())
}

#[test]
fn testGetUnknownCommandThrows() {
    let error = ContainerCommandLoader::new(Arc::new(ServiceLocator::new(Vec::new())), Vec::new())
        .get("unknown")
        .unwrap_err();
    assert!(matches!(error, ConsoleError::CommandNotFound(..)));
}

#[test]
fn testGetCommandNames() -> R {
    let loader = loader();

    assert_eq!(vec!["foo", "bar"], loader.get_names()?);
    Ok(())
}
