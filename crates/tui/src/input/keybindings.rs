//! `Symfony\Component\Tui\Input\Keybindings`: maps action names to key
//! identifiers, allowing customizable keybindings.
//!
//! Upstream: symfony/tui Input/Keybindings.php

use indexmap::IndexMap;

use super::KeyParser;
use crate::Result;

/// The bindings: action name to key identifiers, in PHP's insertion order.
pub type Bindings = IndexMap<String, Vec<String>>;

/// `Keybindings`.
#[derive(Debug, Clone, Default)]
pub struct Keybindings {
    bindings: Bindings,
    parser: KeyParser,
}

impl Keybindings {
    /// `new Keybindings($bindings, $parser)`: without a parser, a new one.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when a key id has no key, names an
    /// unknown modifier or an unknown key.
    pub fn new(bindings: Bindings, parser: Option<KeyParser>) -> Result<Self> {
        let parser = parser.unwrap_or_default();
        for key_id in bindings.values().flatten() {
            parser.validate_key_id(key_id)?;
        }

        Ok(Self { bindings, parser })
    }

    /// The bindings of widgets and of checked `Keybindings` put together:
    /// their keys are valid.
    pub(crate) fn validated(bindings: Bindings, parser: Option<KeyParser>) -> Self {
        Self {
            bindings,
            parser: parser.unwrap_or_default(),
        }
    }

    /// Whether the input matches one of the keys bound to the action.
    #[must_use]
    pub fn matches(&self, data: &[u8], action: &str) -> bool {
        self.bindings.get(action).is_some_and(|key_ids| {
            key_ids
                .iter()
                .any(|key_id| self.parser.matches(data, key_id))
        })
    }

    /// The keys bound to the action.
    #[must_use]
    pub fn get_bindings(&self, action: &str) -> &[String] {
        self.bindings.get(action).map_or(&[], Vec::as_slice)
    }

    /// All bindings.
    #[must_use]
    pub fn all(&self) -> &Bindings {
        &self.bindings
    }

    /// `setKittyProtocolActive()`.
    pub fn set_kitty_protocol_active(&self, active: bool) {
        self.parser.set_kitty_protocol_active(active);
    }

    /// `getParser()` (internal upstream).
    #[must_use]
    pub fn get_parser(&self) -> &KeyParser {
        &self.parser
    }
}
