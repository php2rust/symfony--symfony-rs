//! Port of Symfony\Component\CssSelector\XPath\Extension\RelationExtension.php.
//!
//! Upstream: symfony/css-selector XPath/Extension/RelationExtension.php

use std::any::Any;
#[expect(
    clippy::disallowed_types,
    reason = "translators share their extension, as PHP's [$this, 'method'] callables do"
)]
use std::rc::Rc;

use super::{CombinationTranslator, ExtensionInterface, entry, positions_to_siblings};
use crate::xpath::XPathExpr;

#[derive(Debug, Clone, Copy, Default)]
pub struct RelationExtension;

#[expect(
    clippy::needless_pass_by_value,
    reason = "one signature for every relation translator, as upstream"
)]
impl RelationExtension {
    pub fn translate_relation_descendant(
        mut xpath: XPathExpr,
        combined_xpath: XPathExpr,
    ) -> XPathExpr {
        xpath.join(b"descendant-or-self::*/", &combined_xpath);
        xpath
    }

    pub fn translate_relation_child(mut xpath: XPathExpr, combined_xpath: XPathExpr) -> XPathExpr {
        xpath.join(b"./", &combined_xpath);
        xpath
    }

    pub fn translate_relation_direct_adjacent(
        mut xpath: XPathExpr,
        combined_xpath: XPathExpr,
    ) -> XPathExpr {
        let combined_xpath = positions_to_siblings(combined_xpath);

        // position() and last() are evaluated on the following-sibling step, keep it
        if combined_xpath.uses_positions() {
            xpath
                .join(b"following-sibling::", &combined_xpath)
                .add_name_test()
                .and(b"position() = 1");
        } else {
            // libxml stops at the first sibling only when [1] is the last predicate of the step
            xpath.join(b"following-sibling::*[1]/self::", &combined_xpath);
        }
        xpath
    }

    pub fn translate_relation_indirect_adjacent(
        mut xpath: XPathExpr,
        combined_xpath: XPathExpr,
    ) -> XPathExpr {
        xpath.join(
            b"following-sibling::",
            &positions_to_siblings(combined_xpath),
        );
        xpath
    }
}

impl ExtensionInterface for RelationExtension {
    #[expect(
        clippy::disallowed_types,
        reason = "translators share their extension, as PHP's [$this, 'method'] callables do"
    )]
    fn get_relative_combination_translators(&self) -> Vec<(Vec<u8>, CombinationTranslator)> {
        vec![
            entry(
                " ",
                Rc::new(|x, c| Ok(Self::translate_relation_descendant(x, c))),
            ),
            entry(
                ">",
                Rc::new(|x, c| Ok(Self::translate_relation_child(x, c))),
            ),
            entry(
                "+",
                Rc::new(|x, c| Ok(Self::translate_relation_direct_adjacent(x, c))),
            ),
            entry(
                "~",
                Rc::new(|x, c| Ok(Self::translate_relation_indirect_adjacent(x, c))),
            ),
        ]
    }

    fn get_name(&self) -> String {
        "relation".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
