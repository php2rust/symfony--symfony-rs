//! IcuDatFileLoaderTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's. The `.dat` fixtures are binary, which this
//! repository does not hold: the tests read them from the fetched
//! `upstream/` checkout and skip, with a note, when it is not fetched.
//!
//! Upstream: symfony/translation Tests/Loader/IcuDatFileLoaderTest.php

use php2rs_rustfony_translation::{Class, IcuDatFileLoader, LoaderInterface};

use crate::common::{DefaultLocale, assert_file_resource, fixture, messages};
use crate::icu_res_file_loader_test::upstream_path;

#[test]
fn testLoadInvalidResource() {
    let _l = DefaultLocale::en();
    let Some(resource) = upstream_path("resourcebundle/corrupted/resources") else {
        return;
    };
    let e = IcuDatFileLoader
        .load(&resource, b"es", b"domain2")
        .expect_err("an exception");
    assert_eq!(*e.class(), Class::InvalidResource);
}

#[test]
fn testDatEnglishLoad() {
    let _l = DefaultLocale::en();
    // bundled resource is build using pkgdata command which at least in ICU 4.2 comes in extremely! buggy form
    // you must specify an temporary build directory which is not the same as current directory and
    // MUST reside on the same partition. pkgdata -p resources -T /srv -d.packagelist.txt
    let Some(resource) = upstream_path("resourcebundle/dat/resources") else {
        return;
    };
    let catalogue = IcuDatFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");

    assert_eq!(
        catalogue.all(Some(b"domain1")),
        messages(&[("symfony", "Symfony 2 is great")])
    );
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    let mut dat = resource;
    dat.extend_from_slice(b".dat");
    assert_file_resource(&catalogue, &dat);
}

#[test]
fn testDatFrenchLoad() {
    let _l = DefaultLocale::en();
    let Some(resource) = upstream_path("resourcebundle/dat/resources") else {
        return;
    };
    let catalogue = IcuDatFileLoader
        .load(&resource, b"fr", b"domain1")
        .expect("load");

    assert_eq!(
        catalogue.all(Some(b"domain1")),
        messages(&[("symfony", "Symfony 2 est génial")])
    );
    assert_eq!(catalogue.get_locale().as_bytes(), b"fr");
    let mut dat = resource;
    dat.extend_from_slice(b".dat");
    assert_file_resource(&catalogue, &dat);
}

#[test]
fn testLoadNonExistingResource() {
    let e = IcuDatFileLoader
        .load(&fixture("non-existing.txt"), b"en", b"domain1")
        .expect_err("an exception");
    assert_eq!(*e.class(), Class::NotFoundResource);
}
