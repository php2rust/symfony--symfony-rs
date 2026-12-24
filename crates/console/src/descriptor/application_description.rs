//! Port of Symfony\Component\Console\Descriptor\ApplicationDescription.php:
//! an application's visible commands, aliases and namespaces, sorted.
//!
//! PHP keeps the application in the object; here each call that may
//! inspect it takes it, as the describing code holds it. The command
//! names are PHP array keys there: they sort as keys do (`ksort()`), and
//! a numeric namespace keeps its string form here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Descriptor/ApplicationDescription.php

use php2rs_compatibility_tools::value::Key;
use php2rs_compatibility_tools::value::array::compare_keys;

use super::descriptor::truthy_opt;
use crate::application::{Application, SharedCommand};
use crate::exception::{ConsoleError, Result};

/// `ApplicationDescription::GLOBAL_NAMESPACE`.
pub const GLOBAL_NAMESPACE: &str = "_global";

/// One entry of `getNamespaces()`: `['id' => ..., 'commands' => [...]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamespaceDescription {
    pub id: String,
    pub commands: Vec<String>,
}

#[derive(Default)]
struct Inspected {
    namespaces: Vec<NamespaceDescription>,
    commands: Vec<(String, SharedCommand)>,
    aliases: Vec<(String, SharedCommand)>,
}

/// `ApplicationDescription`.
pub struct ApplicationDescription {
    namespace: Option<String>,
    show_hidden: bool,
    inspected: Option<Inspected>,
}

impl ApplicationDescription {
    /// `new ApplicationDescription($application, $namespace, $showHidden)`.
    pub fn new(namespace: Option<&str>, show_hidden: bool) -> Self {
        Self {
            namespace: namespace.map(str::to_owned),
            show_hidden,
            inspected: None,
        }
    }

    /// `getNamespaces()`.
    ///
    /// # Errors
    ///
    /// What `Application::findNamespace()` or `all()` throws.
    pub fn get_namespaces(
        &mut self,
        application: &mut Application,
    ) -> Result<&[NamespaceDescription]> {
        Ok(&self.inspect(application)?.namespaces)
    }

    /// `getCommands()`: the commands by name (aliases are left out).
    ///
    /// # Errors
    ///
    /// What `Application::findNamespace()` or `all()` throws.
    pub fn get_commands(
        &mut self,
        application: &mut Application,
    ) -> Result<&[(String, SharedCommand)]> {
        Ok(&self.inspect(application)?.commands)
    }

    /// `getCommand($name)`: a command by its name or an alias.
    ///
    /// # Errors
    ///
    /// A `CommandNotFoundException` for a name this description does not
    /// hold.
    pub fn get_command(&self, name: &str) -> Result<SharedCommand> {
        let inspected = self.inspected.as_ref();
        let found = |list: &[(String, SharedCommand)]| {
            list.iter().find(|(n, _)| n == name).map(|(_, c)| c.clone())
        };
        inspected
            .and_then(|i| found(&i.commands).or_else(|| found(&i.aliases)))
            .ok_or_else(|| {
                ConsoleError::CommandNotFound(
                    format!("Command \"{name}\" does not exist."),
                    Vec::new(),
                )
            })
    }

    fn inspect(&mut self, application: &mut Application) -> Result<&Inspected> {
        if self.inspected.is_none() {
            self.inspected = Some(self.inspect_application(application)?);
        }
        Ok(self.inspected.get_or_insert_default())
    }

    /// `inspectApplication()`.
    fn inspect_application(&self, application: &mut Application) -> Result<Inspected> {
        let namespace = match &self.namespace {
            Some(namespace) if truthy_opt(Some(namespace)) => {
                Some(application.find_namespace(namespace)?)
            }
            _ => None,
        };
        let all = application.all(namespace.as_deref())?;

        let mut inspected = Inspected::default();
        for (namespace, commands) in sort_commands(application, all) {
            let mut names = Vec::new();

            for (name, command) in commands {
                let command_name = command.name();
                if !truthy_opt(command_name.as_deref())
                    || (!self.show_hidden && command.is_hidden())
                {
                    continue;
                }

                let list = if command_name.as_deref() == Some(name.as_str()) {
                    &mut inspected.commands
                } else {
                    &mut inspected.aliases
                };
                set(list, name.clone(), command);

                names.push(name);
            }

            inspected.namespaces.push(NamespaceDescription {
                id: namespace,
                commands: names,
            });
        }
        Ok(inspected)
    }
}

/// `$array[$name] = $command`: replaced in place, or appended.
fn set(list: &mut Vec<(String, SharedCommand)>, name: String, command: SharedCommand) {
    match list.iter_mut().find(|(n, _)| *n == name) {
        Some(slot) => slot.1 = command,
        None => list.push((name, command)),
    }
}

type Commands = Vec<(String, SharedCommand)>;

/// `sortCommands($commands)`: the global commands first, then each
/// namespace's, names in `ksort()` order.
fn sort_commands(application: &Application, commands: Commands) -> Vec<(String, Commands)> {
    let mut namespaced: Vec<(String, Commands)> = Vec::new();
    let mut global: Commands = Vec::new();
    for (name, command) in commands {
        let key = application.extract_namespace(&name, Some(1));
        if key.is_empty() || key == GLOBAL_NAMESPACE {
            global.push((name, command));
        } else {
            match namespaced.iter_mut().find(|(k, _)| *k == key) {
                Some((_, set)) => set.push((name, command)),
                None => namespaced.push((key, vec![(name, command)])),
            }
        }
    }

    let ksort = |set: &mut Commands| {
        set.sort_by(|(a, _), (b, _)| compare_keys(&Key::from(a.as_str()), &Key::from(b.as_str())));
    };

    let mut sorted = Vec::new();
    if !global.is_empty() {
        ksort(&mut global);
        sorted.push((GLOBAL_NAMESPACE.to_owned(), global));
    }

    // ksort($namespacedCommands, \SORT_STRING)
    namespaced.sort_by(|(a, _), (b, _)| a.as_bytes().cmp(b.as_bytes()));
    for (key, mut set) in namespaced {
        ksort(&mut set);
        sorted.push((key, set));
    }

    sorted
}
