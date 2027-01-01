//! The mapping files of a bundle inside the program (`vendor://`) are
//! recorded with their URL, because they have no real path.
//!
//! Upstream: none

use rstest::rstest;
use symfony_dependency_injection::bundle_support::mapping_files;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_finder::embedded::embed;

#[rstest]
#[case::bundle_directory("acme/mapping", "acme/mapping")]
#[case::not_normalized("acme/mapping/Resources/..", "acme/mapping/Resources/..")]
fn embedded_mapping_files_are_recorded(#[case] dir: &str, #[case] shown: &str) {
    for file in ["Order.xml", "Address.yaml", "Order.orm.php"] {
        embed(&format!("acme/mapping/{file}"), b"");
    }
    let mut recorded = Vec::new();

    mapping_files::from_dir(
        &ContainerBuilder::new(),
        &format!("vendor://{dir}"),
        &mut |_, extension, path| recorded.push((extension.to_owned(), path.to_owned())),
    )
    .unwrap();

    assert_eq!(
        vec![
            ("yaml".to_owned(), format!("vendor://{shown}/Address.yaml")),
            ("xml".to_owned(), format!("vendor://{shown}/Order.xml")),
        ],
        recorded
    );
}
