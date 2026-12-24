//! A command as a container's service: the setters
//! `AddConsoleCommandPass` adds as method calls (`setName()`,
//! `setAliases()`, `setHidden()`, `setHelp()`, `addUsage()`,
//! `setDescription()`) change the command and return it.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpObject as _, Value, php_array};
use php2rs_rustfony_console::application::SharedCommand;
use php2rs_rustfony_console::command::command::Command;

#[test]
fn the_container_setters_change_the_command() {
    let shared = SharedCommand::new(Command::new(None, None).unwrap());
    let calls = [
        ("setName", vec![Value::from("app:run")]),
        ("setAliases", vec![Value::Array(php_array!["run"])]),
        ("setHidden", vec![Value::Bool(true)]),
        ("setHelp", vec![Value::from("Runs.")]),
        ("addUsage", vec![Value::from("--fast")]),
        ("setDescription", vec![Value::from("Runs the app")]),
    ];
    for (method, arguments) in calls {
        let returned = shared.call_method(method, &arguments).unwrap().unwrap();
        assert!(
            SharedCommand::from_value(&returned)
                .unwrap()
                .ptr_eq(&shared),
            "{method}"
        );
    }

    assert_eq!(shared.name().as_deref(), Some("app:run"));
    assert_eq!(shared.aliases(), ["run"]);
    assert!(shared.is_hidden());
    assert_eq!(shared.description(), "Runs the app");
    let command = shared.lock();
    assert_eq!(command.get_help(), "Runs.");
    assert_eq!(command.get_usages(), ["app:run --fast"]);
}

#[test]
fn an_invalid_name_is_refused() {
    let shared = SharedCommand::new(Command::new(None, None).unwrap());
    let error = shared
        .call_method("setName", &[Value::from("")])
        .unwrap()
        .unwrap_err();
    assert_eq!(
        error.message.to_string_lossy(),
        "Command name \"\" is invalid."
    );
}
