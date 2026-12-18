//! Shared test data: the `Fixtures/Symfony-locale.zip` archive, built from
//! its text entries when a test runs (the repository keeps no binary
//! file).
//!
//! Upstream: none

use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// `en/no_filename.xliff` of the fixture archive.
pub const EN_XLIFF: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"1.2\" xsi:schemaLocation=\"urn:oasis:names:tc:xliff:document:1.2 http://docs.oasis-open.org/xliff/v1.2/os/xliff-core-1.2-strict.xsd\">\n\t<file original=\"\" datatype=\"plaintext\" xml:space=\"preserve\" source-language=\"es\" target-language=\"en\">\n\t\t<header>\n\t\t\t<tool tool-id=\"lokalise.com\" tool-name=\"Lokalise\"></tool>\n\t\t</header>\n\t\t<body>\n\t\t\t<trans-unit id=\"how are you\" resname=\"how are you\">\n\t\t\t\t<source>Como estas?</source>\n\t\t\t\t<target>How are you?</target>\n\t\t\t</trans-unit>\n\t\t\t<trans-unit id=\"welcome_header\" resname=\"welcome_header\">\n\t\t\t\t<source>Hola mundo!</source>\n\t\t\t\t<target>Hello world!</target>\n\t\t\t</trans-unit>\n\t\t</body>\n\t</file>\n</xliff>\n";

/// `es/no_filename.xliff` of the fixture archive.
pub const ES_XLIFF: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:1.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"1.2\" xsi:schemaLocation=\"urn:oasis:names:tc:xliff:document:1.2 http://docs.oasis-open.org/xliff/v1.2/os/xliff-core-1.2-strict.xsd\">\n\t<file original=\"\" datatype=\"plaintext\" xml:space=\"preserve\" source-language=\"es\" target-language=\"es\">\n\t\t<header>\n\t\t\t<tool tool-id=\"lokalise.com\" tool-name=\"Lokalise\"></tool>\n\t\t</header>\n\t\t<body>\n\t\t\t<trans-unit id=\"how are you\" resname=\"how are you\">\n\t\t\t\t<source>Como estas?</source>\n\t\t\t\t<target>Como estas?</target>\n\t\t\t</trans-unit>\n\t\t\t<trans-unit id=\"welcome_header\" resname=\"welcome_header\">\n\t\t\t\t<source>Hola mundo!</source>\n\t\t\t\t<target>Hola mundo!</target>\n\t\t\t</trans-unit>\n\t\t</body>\n\t</file>\n</xliff>\n";

/// `file_get_contents('Fixtures/Symfony-locale.zip')`: the directories
/// `en/` and `es/`, each with a deflated `no_filename.xliff`.
pub fn symfony_locale_zip() -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (lang, content) in [("en", EN_XLIFF), ("es", ES_XLIFF)] {
        zip.add_directory(format!("{lang}/"), options).unwrap();
        zip.start_file(format!("{lang}/no_filename.xliff"), options)
            .unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
