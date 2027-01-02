//! Port of Symfony\Component\CssSelector\XPath\XPathExpr.php.
//!
//! Upstream: symfony/css-selector XPath/XPathExpr.php

use super::Translator;
use crate::php::cat;

/// An XPath expression being built: path, element and condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XPathExpr {
    path: Vec<u8>,
    element: Vec<u8>,
    condition: Vec<u8>,
    /// The conditions added to `condition`: `) and (...)` each.
    next_conditions: Vec<Vec<u8>>,
    name_test: Vec<u8>,
}

impl Default for XPathExpr {
    fn default() -> Self {
        Self::new(b"", b"*", b"", false)
    }
}

impl XPathExpr {
    pub fn new(path: &[u8], element: &[u8], condition: &[u8], star_prefix: bool) -> Self {
        let mut expr = Self {
            path: path.to_vec(),
            element: element.to_vec(),
            condition: condition.to_vec(),
            next_conditions: Vec::new(),
            name_test: b"*".to_vec(),
        };
        if star_prefix {
            expr.add_star_prefix();
        }
        expr
    }

    pub fn get_element(&self) -> &[u8] {
        &self.element
    }

    /// The type of the element, also when [`Self::add_name_test`] moved it
    /// to the condition.
    pub fn get_element_type(&self) -> &[u8] {
        if self.element == b"*" {
            &self.name_test
        } else {
            &self.element
        }
    }

    /// Adds a condition on `position()` and `last()` among the siblings of
    /// the same type.
    pub fn add_condition_of_type(&mut self, condition: &[u8]) -> &mut Self {
        if self.element == b"*" && self.name_test != b"*" {
            // after the name test, position() and last() would count the siblings of any type
            let condition = Self::positions_to_siblings(condition, &self.name_test);
            return self.and(&condition);
        }

        self.add_star_prefix().and(condition)
    }

    /// ANDs (or `operator`s) a condition onto the one there is.
    pub fn add_condition(&mut self, condition: &[u8], operator: &[u8]) -> &mut Self {
        if self.next_conditions.is_empty() && self.condition.is_empty() {
            self.condition = condition.to_vec();
        } else {
            self.next_conditions
                .push(cat(&[b") ", operator, b" (", condition, b")"]));
        }
        self
    }

    /// [`Self::add_condition`] with `and`.
    pub fn and(&mut self, condition: &[u8]) -> &mut Self {
        self.add_condition(condition, b"and")
    }

    pub fn get_condition(&self) -> Vec<u8> {
        cat(&[
            &b"(".repeat(self.next_conditions.len()),
            &self.condition,
            &self.next_conditions.concat(),
        ])
    }

    /// Whether the condition calls `position()` or `last()`:
    /// `/\b(?:position|last)\(\)/`.
    pub(crate) fn uses_positions(&self) -> bool {
        let condition = self.get_condition();
        (0..condition.len()).any(|i| {
            let at_word_start =
                i == 0 || !(condition[i - 1].is_ascii_alphanumeric() || condition[i - 1] == b'_');
            at_word_start
                && [&b"position()"[..], b"last()"]
                    .iter()
                    .any(|call| condition[i..].starts_with(call))
        })
    }

    pub fn add_name_test(&mut self) -> &mut Self {
        if self.element != b"*" {
            if self.path == b"*/" {
                // after the name test, position() and last() would count the siblings of any type
                self.condition = Self::positions_to_siblings(&self.get_condition(), &self.element);
                self.next_conditions = Vec::new();
            }

            // name() returns the prefix used by the document, which may not be the prefix of the selector
            let test = if self.element.contains(&b':') {
                cat(&[b"self::", &self.element])
            } else {
                cat(&[b"name() = ", &Translator::get_xpath_literal(&self.element)])
            };
            self.and(&test);
            self.name_test = std::mem::replace(&mut self.element, b"*".to_vec());
        }
        self
    }

    pub fn add_star_prefix(&mut self) -> &mut Self {
        if self.path != b"*/" {
            self.path.extend_from_slice(b"*/");
        }
        self
    }

    /// Joins another expression with a combiner.
    pub fn join(&mut self, combiner: &[u8], expr: &Self) -> &mut Self {
        self.path = cat(&[&self.to_php_string(), combiner]);
        if expr.path != b"*/" {
            self.path.extend_from_slice(&expr.path);
        }
        self.element.clone_from(&expr.element);
        self.name_test.clone_from(&expr.name_test);
        self.condition.clone_from(&expr.condition);
        self.next_conditions.clone_from(&expr.next_conditions);
        self
    }

    /// Replaces `position()` and `last()` by tests on the siblings of the
    /// context node.
    pub fn positions_to_siblings(condition: &[u8], element: &[u8]) -> Vec<u8> {
        // [1] stops at the first sibling found: count() is used only when An+B needs it
        let first = cat(&[b"not(preceding-sibling::", element, b"[1])"]);
        let last = cat(&[b"not(following-sibling::", element, b"[1])"]);
        let before = cat(&[b"count(preceding-sibling::", element, b")"]);
        let after = cat(&[b"count(following-sibling::", element, b")"]);
        let mut depth = 0;
        let mut result = Vec::with_capacity(condition.len());
        let mut rest = condition;

        while !rest.is_empty() {
            let Some(length) = position_token(rest) else {
                result.push(rest[0]);
                rest = &rest[1..];
                continue;
            };
            let (part, tail) = rest.split_at(length);
            rest = tail;
            match part {
                b"[" => depth += 1,
                b"]" => depth -= 1,
                _ => {}
            }
            result.extend(match part {
                _ if depth != 0 => part.to_vec(),
                b"position() = 1" => first.clone(),
                b"position() = last()" | b"position() = last() - 0" => last.clone(),
                b"last() = 1" => cat(&[&first, b" and ", &last]),
                b"last() - position()" => after.clone(),
                b"position()" => cat(&[b"(", &before, b" + 1)"]),
                b"last()" => cat(&[b"(", &before, b" + ", &after, b" + 1)"]),
                _ => part.to_vec(),
            });
        }
        result
    }

    /// `__toString()`.
    pub fn to_php_string(&self) -> Vec<u8> {
        let condition = self.get_condition();
        if condition.is_empty() {
            cat(&[&self.path, &self.element])
        } else {
            cat(&[&self.path, &self.element, b"[", &condition, b"]"])
        }
    }
}

/// The length of the token `positionsToSiblings()` splits at the start of
/// `rest`: a string literal, a bracket, or an expression with
/// `position()` or `last()`.
fn position_token(rest: &[u8]) -> Option<usize> {
    // (?![\d-]| -)
    let ends = |length: usize| {
        !matches!(rest.get(length), Some(b'0'..=b'9' | b'-')) && !rest[length..].starts_with(b" -")
    };
    match rest.first()? {
        quote @ (b'\'' | b'"') => {
            let end = rest[1..].iter().position(|b| b == quote)?;
            return Some(end + 2);
        }
        b'[' | b']' => return Some(1),
        b'p' | b'l' => {}
        _ => return None,
    }
    for equality in [
        &b"position() = 1"[..],
        b"position() = last() - 0",
        b"position() = last()",
    ] {
        if rest.starts_with(equality) && ends(equality.len()) {
            return Some(equality.len());
        }
    }
    let only = b"last() = 1";
    if rest.starts_with(only) && !rest.get(only.len()).is_some_and(u8::is_ascii_digit) {
        return Some(only.len());
    }
    [&b"last() - position()"[..], b"position()", b"last()"]
        .into_iter()
        .find(|call| rest.starts_with(call))
        .map(<[u8]>::len)
}
