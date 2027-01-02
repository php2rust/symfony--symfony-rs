//! Port of Symfony\Component\Console\Helper\TreeStyle.php: the prefixes a
//! tree is drawn with.
//!
//! PHP's `applyPrefixes()` sets them on a `RecursiveTreeIterator`; here
//! [`TreeStyle::prefix`] builds a line's prefix as that iterator does:
//! the left part, then for each ancestor level the "mid" part (whether that
//! level has a next sibling), then the "end" part (whether the node has a
//! next sibling), then the right part.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/TreeStyle.php

/// `TreeStyle`.
#[expect(clippy::struct_field_names, reason = "upstream's property names")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeStyle {
    prefix_end_has_next: String,
    prefix_end_last: String,
    prefix_left: String,
    prefix_mid_has_next: String,
    prefix_mid_last: String,
    prefix_right: String,
}

impl TreeStyle {
    /// `new TreeStyle($prefixEndHasNext, $prefixEndLast, $prefixLeft,
    /// $prefixMidHasNext, $prefixMidLast, $prefixRight)`.
    pub fn new(
        prefix_end_has_next: &str,
        prefix_end_last: &str,
        prefix_left: &str,
        prefix_mid_has_next: &str,
        prefix_mid_last: &str,
        prefix_right: &str,
    ) -> Self {
        Self {
            prefix_end_has_next: prefix_end_has_next.to_owned(),
            prefix_end_last: prefix_end_last.to_owned(),
            prefix_left: prefix_left.to_owned(),
            prefix_mid_has_next: prefix_mid_has_next.to_owned(),
            prefix_mid_last: prefix_mid_last.to_owned(),
            prefix_right: prefix_right.to_owned(),
        }
    }

    pub fn r#box() -> Self {
        Self::new("┃╸ ", "┗╸ ", "", "┃  ", "   ", "")
    }

    pub fn box_double() -> Self {
        Self::new("╠═ ", "╚═ ", "", "║  ", "   ", "")
    }

    pub fn compact() -> Self {
        Self::new("├ ", "└ ", "", "│ ", "  ", "")
    }

    pub fn light() -> Self {
        Self::new("|-- ", "`-- ", "", "|   ", "    ", "")
    }

    pub fn minimal() -> Self {
        Self::new(". ", ". ", "", ". ", "  ", "")
    }

    pub fn rounded() -> Self {
        Self::new("├─ ", "╰─ ", "", "│  ", "   ", "")
    }

    /// The prefix of a node's line: `ancestors` says, for each level above
    /// the node (outermost first), whether that level has a next sibling.
    pub fn prefix(&self, ancestors: &[bool], has_next: bool) -> String {
        let mut prefix = self.prefix_left.clone();
        for &ancestor_has_next in ancestors {
            prefix.push_str(if ancestor_has_next {
                &self.prefix_mid_has_next
            } else {
                &self.prefix_mid_last
            });
        }
        prefix.push_str(if has_next {
            &self.prefix_end_has_next
        } else {
            &self.prefix_end_last
        });
        prefix.push_str(&self.prefix_right);
        prefix
    }
}

/// `TreeStyle::default()`.
impl Default for TreeStyle {
    fn default() -> Self {
        Self::new("├── ", "└── ", "", "│   ", "    ", "")
    }
}
