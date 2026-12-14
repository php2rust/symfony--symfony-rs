//! Port of Symfony\Component\Workflow\TransitionBlockerList.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow TransitionBlockerList.php

use crate::transition_blocker::TransitionBlocker;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransitionBlockerList {
    blockers: Vec<TransitionBlocker>,
}

impl TransitionBlockerList {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\TransitionBlockerList";

    /// `new TransitionBlockerList($blockers)`.
    pub fn new(blockers: impl IntoIterator<Item = TransitionBlocker>) -> Self {
        Self {
            blockers: blockers.into_iter().collect(),
        }
    }

    /// `add($blocker)`.
    pub fn add(&mut self, blocker: TransitionBlocker) {
        self.blockers.push(blocker);
    }

    /// `has($code)`.
    pub fn has(&self, code: &str) -> bool {
        self.blockers.iter().any(|b| b.get_code() == code)
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.blockers.clear();
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.blockers.is_empty()
    }

    /// `count()`.
    pub fn count(&self) -> usize {
        self.blockers.len()
    }

    /// `getIterator()`.
    pub fn iter(&self) -> std::slice::Iter<'_, TransitionBlocker> {
        self.blockers.iter()
    }
}

impl<'a> IntoIterator for &'a TransitionBlockerList {
    type Item = &'a TransitionBlocker;
    type IntoIter = std::slice::Iter<'a, TransitionBlocker>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
