//! LoggingTranslatorTest.php at symfony/translation v8.1.15. Names and
//! assertions are PHPUnit's; the logger mock records its calls.
//!
//! Upstream: symfony/translation Tests/LoggingTranslatorTest.php

use std::sync::{Arc, Mutex};

use php_value::PhpArray;
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_translation::Translator;
use symfony_translation::logging_translator::LoggingTranslator;
use symfony_translation_contracts::TranslatorInterface;

/// `createMock(LoggerInterface::class)`: the level and message of each
/// call.
#[derive(Default)]
struct RecordingLogger(Mutex<Vec<(LogLevel, String)>>);

impl LoggerInterface for RecordingLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.0.lock().unwrap().push((level, message.to_owned()));
    }
}

#[rstest]
fn testTransWithNoTranslationIsLogged() {
    let logger = Arc::new(RecordingLogger::default());
    let translator = Translator::new("ar", None, None, false, PhpArray::new()).unwrap();
    let loggable_translator = LoggingTranslator::new(Arc::new(translator), logger.clone());
    loggable_translator
        .trans(Some(b"bar"), &PhpArray::new(), None, None)
        .unwrap();

    // `expects($this->exactly(1))->method('warning')->with('Translation not found.')`.
    let warnings: Vec<String> = logger
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|(level, _)| *level == LogLevel::Warning)
        .map(|(_, message)| message.clone())
        .collect();
    assert_eq!(warnings, ["Translation not found."]);
}
