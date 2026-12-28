//! NumberHandlerTest.php (through AbstractHandlerTestCase.php) at
//! symfony/css-selector v8.1.14, on upstream's provider rows.
//!
//! Upstream: symfony/css-selector Tests/Parser/Handler/NumberHandlerTest.php Tests/Parser/Handler/AbstractHandlerTestCase.php
#[allow(unused_imports)]
use php2rs_rustfony_css_selector::parser::handler::*;

#[allow(unused_imports)]
use super::{common::provider, escaping, patterns};

const CLASS: &str = "Parser/Handler/NumberHandlerTest";

fn generate_handler() -> Box<dyn HandlerInterface> {
    Box::new(NumberHandler::new(patterns()))
}

#[test]
fn testHandleValue() {
    super::handle_value(
        generate_handler().as_ref(),
        &provider(CLASS, "testHandleValue"),
    );
}

#[test]
fn testDontHandleValue() {
    super::dont_handle_value(
        generate_handler().as_ref(),
        &provider(CLASS, "testDontHandleValue"),
    );
}
