//! Port of Symfony\Component\Translation\Tests\Dumper\FileDumperTest.php.
//! Names and assertions are PHPUnit's. `sys_get_temp_dir()` is a
//! directory of each test's own (the tests run in parallel).
//!
//! Upstream: symfony/translation Tests/Dumper/FileDumperTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_translation::dumper::{DumperInterface, FileDumper};
use php2rs_rustfony_translation::{Error, MessageCatalogue};

use crate::common::{TmpDir, messages};

/// `ConcreteFileDumper`: `http_build_query()` of the messages.
struct ConcreteFileDumper {
    relative_path_template: String,
}

impl Default for ConcreteFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: "%domain%.%locale%.%extension%".to_owned(),
        }
    }
}

impl FileDumper for ConcreteFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        _options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        // http_build_query() of plain ASCII words
        let pairs: Vec<Vec<u8>> = messages
            .all(Some(domain))
            .iter()
            .map(|(k, v)| {
                let mut pair = k.bytes().into_owned();
                pair.push(b'=');
                pair.extend_from_slice(v.to_php_string().unwrap_or_default().as_bytes());
                pair
            })
            .collect();
        Ok(pairs.join(&b'&'))
    }

    fn get_extension(&self) -> &'static str {
        "concrete"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}

fn temp_dir() -> TmpDir {
    let dir = TmpDir::new("sf_file_dumper");
    std::fs::create_dir_all(&dir.0).unwrap();
    dir
}

fn path_option(dir: &TmpDir) -> PhpArray {
    php_array!["path" => dir.0.to_string_lossy().into_owned()]
}

#[test]
fn testDump() {
    let temp_dir = temp_dir();

    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    catalogue.add(&messages(&[("foo", "bar")]), b"messages");

    let dumper = ConcreteFileDumper::default();
    dumper.dump(&catalogue, &path_option(&temp_dir)).unwrap();

    assert!(temp_dir.0.join("messages.en.concrete").is_file());
}

#[test]
fn testDumpIntl() {
    let temp_dir = temp_dir();

    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    catalogue.add(&messages(&[("foo", "bar")]), b"d1");
    catalogue.add(&messages(&[("bar", "foo")]), b"d1+intl-icu");
    catalogue.add(&messages(&[("bar", "foo")]), b"d2+intl-icu");

    let dumper = ConcreteFileDumper::default();
    dumper.dump(&catalogue, &path_option(&temp_dir)).unwrap();

    let read = |name: &str| std::fs::read_to_string(temp_dir.0.join(name)).unwrap();
    assert_eq!("foo=bar", read("d1.en.concrete"));

    assert_eq!("bar=foo", read("d1+intl-icu.en.concrete"));

    assert!(!temp_dir.0.join("d2.en.concrete").exists());
    assert_eq!("bar=foo", read("d2+intl-icu.en.concrete"));
}

#[test]
fn testDumpCreatesNestedDirectoriesAndFile() {
    let temp_dir = temp_dir();
    let file = temp_dir.0.join("test/translations/messages.en.concrete");

    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    catalogue.add(&messages(&[("foo", "bar")]), b"messages");

    // setRelativePathTemplate()
    let dumper = ConcreteFileDumper {
        relative_path_template: "test/translations/%domain%.%locale%.%extension%".to_owned(),
    };
    dumper.dump(&catalogue, &path_option(&temp_dir)).unwrap();

    assert!(file.is_file());
}

#[test]
fn testDumpCreatesTheDirectoryForTheIntlDomain() {
    let temp_dir = temp_dir();
    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    catalogue.add(&messages(&[("foo", "bar")]), b"messages+intl-icu");
    let dumper = ConcreteFileDumper {
        relative_path_template: "%domain%/%locale%.%extension%".to_owned(),
    };

    dumper.dump(&catalogue, &path_option(&temp_dir)).unwrap();

    assert_eq!(
        "foo=bar",
        std::fs::read_to_string(temp_dir.0.join("messages+intl-icu/en.concrete")).unwrap()
    );
}
