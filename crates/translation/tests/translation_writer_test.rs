//! Port of Symfony\Component\Translation\Tests\Writer\TranslationWriterTest.php.
//! Names and assertions are PHPUnit's; the `DumperInterface` mock counts
//! its `dump()` calls.
//!
//! Upstream: symfony/translation Tests/Writer/TranslationWriterTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_translation::dumper::{DumperInterface, XliffFileDumper, YamlFileDumper};
use php2rs_rustfony_translation::writer::{TranslationWriter, TranslationWriterInterface};
use php2rs_rustfony_translation::{Class, Error, MessageCatalogue};

#[derive(Default)]
struct DumperMock {
    calls: AtomicUsize,
}

impl DumperInterface for DumperMock {
    fn dump(&self, _messages: &MessageCatalogue, _options: &PhpArray) -> Result<(), Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn catalogue() -> MessageCatalogue {
    MessageCatalogue::new("en", PhpArray::new())
}

#[test]
fn testWrite() {
    let dumper = Arc::new(DumperMock::default());

    let mut writer = TranslationWriter::new();
    writer.add_dumper("test", Arc::clone(&dumper) as Arc<dyn DumperInterface>);
    writer
        .write(&catalogue(), "test", &PhpArray::new())
        .unwrap();

    assert_eq!(1, dumper.calls.load(Ordering::SeqCst));
}

#[test]
fn testGetFormats() {
    let mut writer = TranslationWriter::new();
    writer.add_dumper("foo", Arc::new(YamlFileDumper::default()));
    writer.add_dumper("bar", Arc::new(XliffFileDumper::default()));

    assert_eq!(vec!["foo", "bar"], writer.get_formats());
}

#[test]
fn testFormatIsNotSupported() {
    let writer = TranslationWriter::new();

    let error = writer
        .write(&catalogue(), "foo", &PhpArray::new())
        .unwrap_err();
    assert!(matches!(error.class(), Class::InvalidArgument));
    assert_eq!(
        b"There is no dumper associated with format \"foo\".".as_slice(),
        error.get_message()
    );
}

#[test]
fn testUnwritableDirectory() {
    let mut writer = TranslationWriter::new();
    writer.add_dumper("foo", Arc::new(YamlFileDumper::default()));

    // tempnam(sys_get_temp_dir(), '') and an empty file there
    let path = std::env::temp_dir().join(format!("sf_writer_{}_unwritable", std::process::id()));
    std::fs::write(&path, "").unwrap();
    let path_string = path.to_string_lossy().into_owned();

    let error = writer
        .write(
            &catalogue(),
            "foo",
            &php_array!["path" => path_string.clone()],
        )
        .unwrap_err();
    let _ = std::fs::remove_file(&path);
    assert!(matches!(error.class(), Class::Runtime));
    assert_eq!(
        format!("Translation Writer was not able to create directory \"{path_string}\"."),
        String::from_utf8_lossy(error.get_message())
    );
}
