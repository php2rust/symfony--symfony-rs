//! LoggingTranslatorTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's; the logger mock records its calls.
//!
//! Upstream: symfony/translation Tests/LoggingTranslatorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::Translator;
use php2rs_rustfony_translation::data_collector_translator::{
    DataCollectorTranslator, TranslatorBag,
};
use php2rs_rustfony_translation::logging_translator::LoggingTranslator;
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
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

#[rstest]
fn testGetGlobalParametersIsVisibleToOuterDecorators() {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_global_parameter("%site%", Value::from("Symfony"));

    let logging =
        LoggingTranslator::new(Arc::new(translator), Arc::new(RecordingLogger::default()));
    assert_eq!(
        Some(php_array!["%site%" => "Symfony"]),
        DataCollectorTranslator::new(Arc::new(logging)).get_global_parameters()
    );
}
