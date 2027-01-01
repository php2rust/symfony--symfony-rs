//! The files that a program contains have the order of the same files in
//! a directory.
//!
//! Upstream: none (the directory is read as `GlobResource` of PHP does)

use std::path::Path;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_config::Error;
use php2rs_rustfony_config::resource::GlobResource;
use rstest::rstest;
use symfony_finder::embedded;

use crate::common::fs::TempDir;

const FILES: [&str; 8] = [
    "form.yaml",
    "form/address.yaml",
    "form/type10.yaml",
    "form/type9.yaml",
    "form/type/choice.yaml",
    "form-extra/a.yaml",
    "menu.yaml",
    "menu/a.yaml",
];

/// The names of the files that `pattern` finds below `prefix`.
fn names(prefix: &str, pattern: &str, recursive: bool) -> Result<Vec<String>, Error> {
    let resource = GlobResource::new(
        prefix.as_bytes(),
        pattern.as_bytes(),
        recursive,
        false,
        PhpArray::new(),
    )?;
    let paths = resource.get_iterator()?;
    Ok(paths
        .iter()
        .map(|path| String::from_utf8_lossy(&path[prefix.len()..]).into_owned())
        .collect())
}

#[rstest]
#[case::files("/*.yaml", false, 2)]
#[case::all_directories("/**/*.yaml", false, 8)]
#[case::one_level("/*/*.yaml", false, 5)]
#[case::entries("/*", true, 8)]
#[case::braces("/{form,menu}/**/*.yaml", false, 5)]
#[case::whole_directory("", true, 8)]
fn embedded_files_have_the_order_of_a_directory(
    #[case] pattern: &str,
    #[case] recursive: bool,
    #[case] count: usize,
) {
    let directory = TempDir::new();
    let root = String::from_utf8(directory.path()).unwrap();
    for file in FILES {
        let path = Path::new(&root).join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
        embedded::embed(&format!("acme/glob-order/{file}"), b"");
    }

    let expected = names(&root, pattern, recursive).unwrap();

    assert_eq!(expected.len(), count);
    assert_eq!(
        names("vendor://acme/glob-order", pattern, recursive).unwrap(),
        expected
    );
}
