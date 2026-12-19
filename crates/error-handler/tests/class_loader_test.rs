//! Composer's `ClassLoader` of the engine: the fallback directories, which
//! `add()` and `addPsr4()` fill for an empty prefix.
//!
//! Upstream: none

use std::path::PathBuf;
use std::{env, fs, process};

use symfony_error_handler::engine::autoload::ClassLoader;

/// A directory with the files `<name>/App/Foo.php`, as each case needs.
struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        Self(env::temp_dir().join(format!("class_loader_{}", process::id())))
    }

    fn root(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn add(&self, name: &str) {
        let dir = self.root(name).join("App");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Foo.php"), "<?php\n").unwrap();
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn fallback_directories_come_after_the_prefixes() {
    let directory = Directory::new();
    let names = ["psr0-fallback", "psr0", "psr4-fallback", "psr4"];
    let [psr0_fallback, psr0, psr4_fallback, psr4] = names.map(|name| directory.root(name));
    let mut loader = ClassLoader::default();
    loader.add("", psr0_fallback.clone());
    loader.add("App\\", psr0.clone());
    loader.add_psr4("", psr4_fallback.clone());
    loader.add_psr4("App\\", psr4.join("App"));

    assert_eq!([psr0_fallback], loader.get_fallback_dirs());
    assert_eq!([psr4_fallback], loader.get_fallback_dirs_psr4());
    assert_eq!([("App\\".to_owned(), vec![psr0])], loader.get_prefixes());
    assert_eq!(
        [("App\\".to_owned(), vec![psr4.join("App")])],
        loader.get_prefixes_psr4()
    );

    // Each file that is added is found before the ones added earlier.
    assert_eq!(None, loader.find_file_of("App\\Foo"));
    for name in names {
        directory.add(name);
        let file = loader.find_file_of("App\\Foo").unwrap();
        assert!(
            PathBuf::from(&file).starts_with(directory.root(name)),
            "{name}: {file}"
        );
    }
}
