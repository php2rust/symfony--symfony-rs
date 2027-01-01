//! The file loaders read the mapping files of a package inside the
//! program (`vendor://`), and the XML schema is in the program too.
//!
//! Upstream: none

use std::path::Path;

use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::{LoaderInterface, XmlFileLoader, YamlFileLoader};
use rstest::rstest;
use symfony_finder::embedded::embed;

use super::file_loader_common::{entity, mapping_file};
use crate::class_def::declare_fixtures;

/// The metadata that the loader of `file` gives to the entity.
fn load(file: String) -> Result<ClassMetadata, Error> {
    declare_fixtures();
    let mut metadata = ClassMetadata::new(&entity());
    if Path::new(&file).extension().is_some_and(|e| e == "xml") {
        XmlFileLoader::new(file).load_class_metadata(&mut metadata)?;
    } else {
        YamlFileLoader::new(file).load_class_metadata(&mut metadata)?;
    }
    Ok(metadata)
}

#[rstest]
#[case::xml("constraint-mapping.xml")]
#[case::yaml("constraint-mapping.yml")]
fn an_embedded_file_gives_the_metadata_of_the_file(#[case] name: &str) {
    let on_disk = mapping_file(name);
    let contents = std::fs::read(&on_disk).unwrap();
    let url = embed(&format!("acme/validation/{name}"), &contents);

    let metadata = load(url).unwrap();

    assert_eq!(load(on_disk).unwrap(), metadata);
}

#[rstest]
#[case::xml("vendor://acme/validation/missing.xml")]
#[case::yaml("vendor://acme/validation/missing.yaml")]
fn a_missing_embedded_file_does_not_exist(#[case] url: &str) {
    let error = load(url.to_owned()).unwrap_err();

    assert_eq!(
        format!("The mapping file \"{url}\" does not exist."),
        error.message
    );
}
