//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Resources\MinifyTest.php.
//!
//! Upstream reads `base_js.html.twig` for each `*js.html.twig` file (its
//! loop variable is only in the message); so does this port.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Resources/MinifyTest.php

use std::fs;
use std::path::Path;

#[test]
fn testNoSingleLineComments() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/views/Profiler");

    let mut js_files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with("js.html.twig"))
        })
        .collect();
    js_files.sort();
    assert_ne!(0, js_files.len());

    for js_file in js_files {
        let file_contents = fs::read_to_string(dir.join("base_js.html.twig")).unwrap();
        let file_contents = file_contents.replace("'//'", "");

        assert_eq!(
            0,
            file_contents.matches("//").count(),
            "There cannot be any single line comment in \"{}\". Consider using multiple line comment. ",
            js_file.display()
        );
    }
}
