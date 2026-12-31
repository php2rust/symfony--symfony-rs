//! Replays `cdata.json` of the translation crate, the output of PHP's
//! `saveXML()` for CDATA sections (`scripts/record.sh dom-cdata`,
//! `oracle/recorders/dom_cdata.php`). A `]]>` in the data ends a section,
//! so PHP splits it over two; without that the file is not XML.
//!
//! Upstream: none

use php2rs_rustfony_console::descriptor::xml_writer::{Document, Element};
use rstest::rstest;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[rstest]
#[case::empty("empty")]
#[case::plain("plain")]
#[case::end_mark_alone("end mark alone")]
#[case::end_mark_between_text("end mark between text")]
#[case::two_end_marks("two end marks")]
#[case::more_brackets("more brackets")]
#[case::brackets_at_the_end("brackets at the end")]
#[case::only_the_last_character("only the last character")]
fn cdata_section_is_written_as_php_writes_it(#[case] name: &str) -> Result<(), BoxError> {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../translation/tests/data/cdata.json"))?;
    let data = cases[name]["data"].as_str().ok_or("no such case")?;
    let mut root = Element::new("root");
    root.append_cdata(data);
    let document = Document {
        children: vec![root],
    };
    assert_eq!(
        Some(document.save_xml().as_str()),
        cases[name]["xml"].as_str()
    );
    Ok(())
}
