//! IcuResFileLoaderTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's. The `.res` fixtures are binary, which this
//! repository does not hold: the tests read them from the fetched
//! `upstream/` checkout and skip, with a note, when it is not fetched.
//!
//! Upstream: symfony/translation Tests/Loader/IcuResFileLoaderTest.php

use php2rs_rustfony_translation::{Class, IcuResFileLoader, LoaderInterface};
use symfony_config::resource::{DirectoryResource, ResourceInterface, directory_resource};

use crate::common::{DefaultLocale, fixture, load_error, messages};

/// A path of upstream's `Tests/Fixtures`; `None`, with a note, when the
/// checkout is not fetched.
pub fn upstream_path(name: &str) -> Option<Vec<u8>> {
    let fixtures = format!(
        "{}/../../upstream/symfony/translation/Tests/Fixtures",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::path::Path::new(&fixtures).is_dir() {
        Some(format!("{fixtures}/{name}").into_bytes())
    } else {
        eprintln!("skipped: {fixtures} is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

#[test]
fn testLoad() {
    let _l = DefaultLocale::en();
    // resource is build using genrb command
    let Some(resource) = upstream_path("resourcebundle/res") else {
        return;
    };
    let catalogue = IcuResFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");

    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "bar")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    let resources = catalogue.get_resources();
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0].class(), directory_resource::CLASS);
    assert_eq!(
        resources[0].to_string(),
        DirectoryResource::new(&resource, None)
            .expect("DirectoryResource")
            .to_string()
    );
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&IcuResFileLoader, &fixture("non-existing.txt"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[test]
fn testLoadInvalidResource() {
    let _l = DefaultLocale::en();
    let Some(resource) = upstream_path("resourcebundle/corrupted") else {
        return;
    };
    let e = load_error(&IcuResFileLoader, &resource);
    assert_eq!(*e.class(), Class::InvalidResource);
}
