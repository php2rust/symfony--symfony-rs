//! The file loaders read the mapping files of a package inside the
//! program (`vendor://`), and the XML schema is in the program too.
//!
//! Upstream: none

use std::path::Path;

use php2rs_rustfony_serializer::Result;
use php2rs_rustfony_serializer::mapping::ClassMetadata;
use php2rs_rustfony_serializer::mapping::loader::{LoaderInterface, XmlFileLoader, YamlFileLoader};
use rstest::rstest;
use symfony_finder::embedded::embed;

use crate::declared;
use crate::mapping::test_class_metadata_factory::{ATTRIBUTES, create_xml_class_metadata};

/// The metadata that the loader of `file` gives to `GroupDummy`.
fn load(file: &str) -> Result<ClassMetadata> {
    let mut metadata = ClassMetadata::new(&format!("{ATTRIBUTES}GroupDummy"), None);
    if Path::new(file).extension().is_some_and(|e| e == "xml") {
        XmlFileLoader::new(file)?.load_class_metadata(&mut metadata)?;
    } else {
        YamlFileLoader::new(file)?.load_class_metadata(&mut metadata)?;
    }
    Ok(metadata)
}

#[rstest]
#[case::xml("serialization.xml")]
#[case::yaml("serialization.yml")]
fn an_embedded_file_gives_the_metadata_of_the_file(#[case] name: &str) {
    let on_disk = declared::upstream_tests().join("Fixtures").join(name);
    let contents = std::fs::read(on_disk).unwrap();
    let url = embed(&format!("acme/serialization/{name}"), &contents);

    assert_eq!(create_xml_class_metadata(), load(&url).unwrap());
}

#[rstest]
#[case::xml("vendor://acme/serialization/missing.xml")]
#[case::yaml("vendor://acme/serialization/missing.yaml")]
fn a_missing_embedded_file_does_not_exist(#[case] url: &str) {
    let error = load(url).unwrap_err();

    assert_eq!(
        format!("The mapping file \"{url}\" does not exist."),
        error.message
    );
}
