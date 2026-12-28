//! The `Tests/Block/` tests.
//!
//! Upstream: none

mod slack_actions_block_test;
mod slack_context_block_test;
mod slack_header_block_test;
mod slack_plain_text_input_block_test;
mod slack_section_block_test;

/// A PHP array from its JSON text (`json_decode($json, true)`).
pub fn arr(json: &str) -> php2rs_compatibility_tools::value::PhpArray {
    match php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false) {
        Ok(php2rs_compatibility_tools::value::Value::Array(array)) => array,
        other => panic!("not a JSON array: {other:?}"),
    }
}

/// `expectException(\LogicException::class)` + message.
pub fn assert_php_logic_exception(error: &symfony_notifier::Error, message: &str) {
    assert!(error.is_a("LogicException"));
    assert!(!error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert_eq!(message, error.message());
}
