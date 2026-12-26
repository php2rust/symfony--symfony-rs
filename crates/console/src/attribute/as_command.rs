//! Port of Symfony\Component\Console\Attribute\AsCommand.php.
//!
//! PHP reads the attribute by reflection when a command is built; here
//! a command states it as a value (`CommandHandler::attribute()`), which a
//! converter writes from the attribute at build time.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/AsCommand.php

use crate::input::input_option::InputOption;

/// `#[AsCommand]`. PHP also takes a callable for the description and the
/// help, which its constructor calls: here the converter writes the text
/// that the call gives.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AsCommand {
    /// The name, with the aliases and the hidden marker folded in
    /// (`"|name|alias"`), as the constructor leaves it.
    pub name: String,
    pub description: Option<String>,
    pub help: Option<String>,
    pub usages: Vec<String>,
    /// Options to add after the ones the parameters of the command
    /// declare.
    pub options: Vec<InputOption>,
}

impl AsCommand {
    /// `new AsCommand($name)`.
    pub fn new(name: &str) -> Self {
        Self::with(name, None, &[], false, None, &[])
    }

    /// `new AsCommand($name, $description, $aliases, $hidden, $help, $usages)`.
    pub fn with(
        name: &str,
        description: Option<&str>,
        aliases: &[&str],
        hidden: bool,
        help: Option<&str>,
        usages: &[&str],
    ) -> Self {
        let name = if !hidden && aliases.is_empty() {
            name.to_owned()
        } else {
            let mut names: Vec<&str> = name.split('|').collect();
            names.extend_from_slice(aliases);
            if hidden && !names[0].is_empty() {
                names.insert(0, "");
            }
            names.join("|")
        };
        Self {
            name,
            description: description.map(str::to_owned),
            help: help.map(str::to_owned),
            usages: usages.iter().map(|u| (*u).to_owned()).collect(),
            options: Vec::new(),
        }
    }

    /// The attribute with the constructor's `$options`.
    #[must_use]
    pub fn with_options(mut self, options: Vec<InputOption>) -> Self {
        self.options = options;
        self
    }
}
