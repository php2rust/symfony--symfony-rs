//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Resources\IconTest.php:
//! one test case per icon of `resources/views/Icon`.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Resources/IconTest.php

use std::fs;
use std::path::PathBuf;

use php2rs_compatibility_tools::regex::Pcre;
use rstest::rstest;

fn matches(pattern: &[u8], subject: &[u8]) -> bool {
    Pcre::new(pattern).unwrap().is_match(subject).unwrap()
}

#[rstest]
fn testIconFileContents(#[files("resources/views/Icon/*.svg")] icon_file_path: PathBuf) {
    let svg_file_contents = fs::read(&icon_file_path).unwrap();
    let path = icon_file_path.display();

    assert!(
        String::from_utf8_lossy(&svg_file_contents)
            .contains(r#"xmlns="http://www.w3.org/2000/svg""#),
        "The SVG metadata of the \"{path}\" icon must use \"http://www.w3.org/2000/svg\" as its \"xmlns\" value."
    );
    assert!(
        matches(br#"~<svg .* width="\d+".+>.*</svg>~s"#, &svg_file_contents),
        "The SVG file of the \"{path}\" icon must include a \"width\" attribute."
    );
    assert!(
        matches(br#"~<svg .* height="\d+".+>.*</svg>~s"#, &svg_file_contents),
        "The SVG file of the \"{path}\" icon must include a \"height\" attribute."
    );
    assert!(
        matches(
            br#"~<svg .* viewBox="0 0 \d+ \d+".+>.*</svg>~s"#,
            &svg_file_contents
        ),
        "The SVG file of the \"{path}\" icon must include a \"viewBox\" attribute."
    );
}
