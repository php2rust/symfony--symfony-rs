//! Port of Symfony\Component\Workflow\Marking.php: the tokens in each
//! place, in the order the places were first marked.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Marking.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::{Error, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marking {
    places: Vec<(String, i64)>,
    context: Option<PhpArray>,
}

impl Marking {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Marking";

    /// `new Marking()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `new Marking($representation)`: place name => number of tokens.
    pub fn from_places<'a>(
        representation: impl IntoIterator<Item = (&'a str, i64)>,
    ) -> Result<Self> {
        let mut marking = Self::new();
        for (place, tokens) in representation {
            marking.mark_tokens(place, tokens)?;
        }
        Ok(marking)
    }

    /// `mark($place)`.
    pub fn mark(&mut self, place: &str) {
        self.add(place, 1);
    }

    /// `mark($place, $nbToken)`.
    pub fn mark_tokens(&mut self, place: &str, tokens: i64) -> Result<()> {
        if tokens < 1 {
            return Err(Error::spl_invalid_argument(format!(
                "The number of tokens must be greater than 0, \"{tokens}\" given."
            )));
        }
        self.add(place, tokens);
        Ok(())
    }

    fn add(&mut self, place: &str, tokens: i64) {
        match self.places.iter_mut().find(|(p, _)| p == place) {
            Some((_, count)) => *count += tokens,
            None => self.places.push((place.to_owned(), tokens)),
        }
    }

    /// `unmark($place)`.
    pub fn unmark(&mut self, place: &str) -> Result<()> {
        self.unmark_tokens(place, 1)
    }

    /// `unmark($place, $nbToken)`.
    pub fn unmark_tokens(&mut self, place: &str, tokens: i64) -> Result<()> {
        if tokens < 1 {
            return Err(Error::spl_invalid_argument(format!(
                "The number of tokens must be greater than 0, \"{tokens}\" given."
            )));
        }
        let Some(index) = self.places.iter().position(|(p, _)| p == place) else {
            return Err(Error::spl_invalid_argument(format!(
                "The place \"{place}\" is not marked."
            )));
        };
        let initial = self.places[index].1;
        let count = initial - tokens;
        if count < 0 {
            return Err(Error::spl_invalid_argument(format!(
                "The place \"{place}\" could not contain a negative token number: \"{initial}\" (initial) - \"{tokens}\" (nbToken) = \"{count}\"."
            )));
        }
        if count == 0 {
            self.places.remove(index);
        } else {
            self.places[index].1 = count;
        }
        Ok(())
    }

    /// `has($place)`.
    pub fn has(&self, place: &str) -> bool {
        self.places.iter().any(|(p, _)| p == place)
    }

    /// `getTokenCount($place)`.
    pub fn get_token_count(&self, place: &str) -> i64 {
        self.places
            .iter()
            .find(|(p, _)| p == place)
            .map_or(0, |(_, c)| *c)
    }

    /// `getPlaces()`, in marking order.
    pub fn places(&self) -> &[(String, i64)] {
        &self.places
    }

    /// `getPlaces()` as the PHP array (an integer-like place name is an
    /// integer key, as PHP makes it).
    pub fn get_places(&self) -> PhpArray {
        let mut array = PhpArray::new();
        for (place, count) in &self.places {
            array.insert(Key::from(place.as_str()), Value::Int(*count));
        }
        array
    }

    /// `setContext($context)`.
    pub fn set_context(&mut self, context: PhpArray) {
        self.context = Some(context);
    }

    /// `getContext()`.
    pub fn get_context(&self) -> Option<&PhpArray> {
        self.context.as_ref()
    }
}
