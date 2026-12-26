//! Port of Symfony\Component\HtmlSanitizer\HtmlSanitizer.php: parses the
//! input in its context and renders the sanitized tree.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer HtmlSanitizer.php HtmlSanitizerInterface.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use indexmap::IndexMap;

use crate::html_sanitizer_config::{HtmlSanitizerAction, HtmlSanitizerConfig};
use crate::parser::{NativeParser, Parser};
use crate::reference::{
    BODY_ELEMENTS, CONTEXT_BODY, CONTEXT_HEAD, CONTEXT_TEXT, HEAD_ELEMENTS, contains, context_for,
};
use crate::text_sanitizer::string_sanitizer::{encode_html_entities, html_lower};
use crate::visitor::dom_visitor::{DomVisitor, ElementConfig};

/// `HtmlSanitizer`.
#[derive(Debug)]
pub struct HtmlSanitizer {
    config: HtmlSanitizerConfig,
    parser: Arc<dyn Parser>,
    dom_visitors: Mutex<HashMap<&'static str, Arc<DomVisitor>>>,
}

impl HtmlSanitizer {
    /// A sanitizer with the [`NativeParser`].
    pub fn new(config: HtmlSanitizerConfig) -> Self {
        Self::with_parser(config, Arc::new(NativeParser))
    }

    pub fn with_parser(config: HtmlSanitizerConfig, parser: Arc<dyn Parser>) -> Self {
        Self {
            config,
            parser,
            dom_visitors: Mutex::new(HashMap::new()),
        }
    }

    /// `sanitize()`: the input sanitized for the `body` context.
    pub fn sanitize(&self, input: impl AsRef<[u8]>) -> String {
        self.sanitize_for(CONTEXT_BODY, input)
    }

    /// `sanitizeFor()`: the input sanitized to be the content of
    /// `element`.
    pub fn sanitize_for(&self, element: &str, input: impl AsRef<[u8]>) -> String {
        let mut input = input.as_ref();
        let element = html_lower(element);
        let context = context_for(&element).unwrap_or(CONTEXT_BODY);
        let element = if contains(BODY_ELEMENTS, &element) {
            element
        } else {
            context.to_owned()
        };
        // Prevent a DOS attack by extremely long HTML strings.
        if let Ok(max) = usize::try_from(self.config.get_max_input_length())
            && input.len() > max
        {
            // A multibyte character is not cut: the input would no longer be
            // UTF-8.
            let end = (1..=max)
                .rev()
                .find(|&end| input[end] & 0xc0 != 0x80)
                .unwrap_or(0);
            input = &input[..end];
        }
        // Text context: HTML encoding only.
        if context == CONTEXT_TEXT {
            return encode_html_entities(input);
        }
        let visitor = Arc::clone(
            self.dom_visitors
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(context)
                .or_insert_with(|| Arc::new(self.create_dom_visitor_for_context(context))),
        );
        // Only operate on valid UTF-8 strings.
        let Ok(input) = std::str::from_utf8(input) else {
            return String::new();
        };
        // Remove the NULL character.
        let input = input.replace('\0', "\u{FFFD}");
        if input
            .trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
            .is_empty()
        {
            return String::new();
        }
        // Plain text needs no parsing, only the normalization of line breaks
        // that the parser would do.
        if element == CONTEXT_BODY && self.parser.is_native() && !input.contains(['<', '&']) {
            let input = input.replace("\r\n", "\n").replace('\r', "\n");
            return encode_html_entities(input.as_bytes());
        }
        let Some(parsed) = self.parser.parse(&input, &element) else {
            return String::new();
        };
        visitor.visit(&parsed).render()
    }

    /// `createDomVisitorForContext()`: the head context allows only head
    /// elements, the body context everything else.
    ///
    /// Elements are dropped in both contexts. They are blocked in both too,
    /// unless the default action drops the elements of the other context.
    fn create_dom_visitor_for_context(&self, context: &str) -> DomVisitor {
        let head = context == CONTEXT_HEAD;
        let keep = |element: &str| contains(HEAD_ELEMENTS, element) == head;
        let block_in_every_context = self.config.get_default_action() != HtmlSanitizerAction::Drop;
        let mut elements = IndexMap::new();
        for (element, attributes) in self.config.get_allowed_elements() {
            if keep(element) {
                elements.insert(element.clone(), ElementConfig::Allow(attributes.clone()));
            }
        }
        for element in self.config.get_blocked_elements() {
            if block_in_every_context || keep(element) {
                elements.insert(
                    element.clone(),
                    ElementConfig::Action(HtmlSanitizerAction::Block),
                );
            }
        }
        for element in self.config.get_dropped_elements() {
            elements.insert(
                element.clone(),
                ElementConfig::Action(HtmlSanitizerAction::Drop),
            );
        }
        DomVisitor::new(self.config.clone(), elements)
    }
}
