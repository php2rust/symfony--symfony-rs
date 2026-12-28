//! The profiler index's `fputcsv()` and `str_getcsv()` (`,`, `"`, `\`),
//! against PHP 8.4.27's answers (`fputcsv($h, ['tok', $field, 'end'],
//! ',', '"', '\\')`, then `str_getcsv()` of the line without its `\n`).
//!
//! Upstream: none

use php2rs_rustfony_http_kernel::profiler::{fputcsv, str_getcsv};
use rstest::rstest;

fn fields(values: &[&str]) -> Vec<Option<Vec<u8>>> {
    values.iter().map(|v| Some(v.as_bytes().to_vec())).collect()
}

#[rstest]
#[case::single_quote("http://foo.bar/'", "tok,http://foo.bar/',end\n")]
#[case::double_quote("http://foo.bar/\"", "tok,\"http://foo.bar/\"\"\",end\n")]
#[case::backslash_inside("http://foo\\bar/", "tok,\"http://foo\\bar/\",end\n")]
#[case::backslash_last("http://foo.bar/\\", "tok,\"http://foo.bar/\\\",end\n")]
#[case::comma("http://foo.bar/,", "tok,\"http://foo.bar/,\",end\n")]
#[case::escaped_quote("a\\\"b", "tok,\"a\\\"b\",end\n")]
#[case::lone_backslash("\\", "tok,\"\\\",end\n")]
#[case::quotes_around("\"x\\\"", "tok,\"\"\"x\\\"\",end\n")]
#[case::space("a b", "tok,\"a b\",end\n")]
#[case::empty("", "tok,,end\n")]
#[case::two_backslashes_quote("x\\\\\"y", "tok,\"x\\\\\"y\",end\n")]
#[case::tab("t\tab", "tok,\"t\tab\",end\n")]
#[case::new_line("n\nl", "tok,\"n\nl\",end\n")]
#[case::backslash_quote("\\\"", "tok,\"\\\"\",end\n")]
#[case::plain("plain", "tok,plain,end\n")]
fn fputcsv_matches_php(#[case] field: &str, #[case] line: &str) {
    let written = fputcsv(&[b"tok".to_vec(), field.as_bytes().to_vec(), b"end".to_vec()]);
    assert_eq!(line.as_bytes(), written.as_slice());
}

#[rstest]
#[case::single_quote("tok,http://foo.bar/',end", &["tok", "http://foo.bar/'", "end"])]
#[case::double_quote("tok,\"http://foo.bar/\"\"\",end", &["tok", "http://foo.bar/\"", "end"])]
#[case::backslash_last("tok,\"http://foo.bar/\\\",end", &["tok", "http://foo.bar/\\\",end"])]
#[case::lone_backslash("tok,\"\\\",end", &["tok", "\\\",end"])]
#[case::two_backslashes_quote("tok,\"x\\\\\"y\",end", &["tok", "x\\\\y\"", "end"])]
#[case::escaped_quote("a,\"b\\\"c\",d", &["a", "b\\\"c", "d"])]
#[case::doubled_quote("\"a\"\"b\",c", &["a\"b", "c"])]
#[case::open_enclosure("x,\"y", &["x", "y"])]
#[case::space_before_enclosure(" \"q\",r", &["q", "r"])]
#[case::after_enclosure("\"a\"b,c", &["ab", "c"])]
#[case::empty_fields("a,,", &["a", "", ""])]
#[case::old_index_line(
    "old,127,GET,u,1,,200,request",
    &["old", "127", "GET", "u", "1", "", "200", "request"]
)]
fn str_getcsv_matches_php(#[case] line: &str, #[case] expected: &[&str]) {
    assert_eq!(fields(expected), str_getcsv(line.as_bytes()));
}

#[rstest]
fn str_getcsv_of_an_empty_string_is_null() {
    assert_eq!(vec![None], str_getcsv(b""));
}
