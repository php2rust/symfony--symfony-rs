//! The `vendor://` files of `embedded`, through the `fs` layer.
//!
//! Upstream: none

use php2rs_rustfony_finder::embedded::embed;
use php2rs_rustfony_finder::fs;

#[test]
fn embeddedFilesAreFilesAndTheirParentsDirectories() {
    let url = embed("acme/embedded-test/Resources/config/services.php", b"text");
    assert_eq!(
        "vendor://acme/embedded-test/Resources/config/services.php",
        url
    );

    assert!(fs::is_file(url.as_bytes()));
    assert!(fs::file_exists(url.as_bytes()));
    assert!(fs::is_dir(b"vendor://acme/embedded-test/Resources"));
    assert!(fs::is_dir(b"vendor://acme/embedded-test/Resources/"));
    assert!(!fs::file_exists(b"vendor://acme/embedded-test/missing.php"));
    assert!(!fs::file_exists(b"vendor://acme/embedded"));
    assert_eq!(Some(b"text".to_vec()), fs::read(url.as_bytes()).ok());
    assert_eq!(0, fs::stat(url.as_bytes()).map_or(-1, |s| s.mtime));
    assert_eq!(None, fs::realpath(url.as_bytes()));

    embed("acme/embedded-test/Resources/config/web.php", b"");
    let mut names = fs::read_dir(b"vendor://acme/embedded-test/Resources/config").unwrap();
    names.sort();
    assert_eq!(vec![b"services.php".to_vec(), b"web.php".to_vec()], names);
    assert!(fs::read_dir(url.as_bytes()).is_err());
}

#[test]
fn embeddedPathsResolveDotSegments() {
    let url = embed("acme/embedded-dots/config/services.php", b"dots");

    assert!(fs::is_file(
        b"vendor://acme/embedded-dots/src/../config/services.php"
    ));
    assert!(fs::is_dir(b"vendor://acme/embedded-dots/src/../config/./"));
    assert_eq!(
        Some(b"dots".to_vec()),
        fs::read(b"vendor://acme/embedded-dots/src/../config/services.php").ok()
    );
    assert_eq!(
        url,
        php2rs_rustfony_finder::embedded::resolve(
            "vendor://acme/embedded-dots/src/../config/services.php"
        )
    );
    assert_eq!(
        "/srv/a/../b.php",
        php2rs_rustfony_finder::embedded::resolve("/srv/a/../b.php")
    );
}
