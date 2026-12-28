//! `AttributeFileLoader::findClass()` of every PHP file under
//! `upstream/` gives PHP's answer (`tests/data/find_class.tsv`,
//! `scripts/record.sh routing-find-class`): the token reading
//! (`token_get_all()`) on Symfony's whole source and test fixtures.
//!
//! Upstream: none

use php2rs_rustfony_routing::loader::attribute_file_loader::find_class_in;

#[test]
fn find_class_matches_php_on_the_upstream_files() {
    let root = format!("{}/../../upstream", env!("CARGO_MANIFEST_DIR"));
    if !std::path::Path::new(&root).join("symfony/routing").is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return;
    }
    let mut differences = Vec::new();
    let mut count = 0;
    for line in include_bytes!("data/find_class.tsv").split(|&c| c == b'\n') {
        if line.is_empty() {
            continue;
        }
        let tab = line.iter().position(|&c| c == b'\t').unwrap();
        let path = String::from_utf8_lossy(&line[..tab]);
        let expected = &line[tab + 1..];
        let file = format!("{root}/{path}");
        if !std::path::Path::new(&file).is_file() {
            continue;
        }
        count += 1;
        let actual = match find_class_in(file.as_bytes()) {
            Ok(Some(class)) => class,
            Ok(None) => b"false".to_vec(),
            Err(e) => format!("throws {}", e.class().name()).into_bytes(),
        };
        if actual != expected {
            differences.push(format!(
                "{path}: PHP {}, port {}",
                String::from_utf8_lossy(expected),
                String::from_utf8_lossy(&actual)
            ));
        }
    }
    assert!(count > 9000, "{count} files read");
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
