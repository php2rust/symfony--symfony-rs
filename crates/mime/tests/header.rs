//! The tests of the `Header` namespace (Tests/Header).
//!
//! Upstream: none

mod date_header_test;
mod headers_test;
mod identification_header_test;
mod mailbox_header_test;
mod mailbox_list_header_test;
mod parameterized_header_test;
mod path_header_test;
mod unstructured_header_test;

/// A header string as text (the tests compare with PHP string literals).
pub fn text(bytes: impl AsRef<[u8]>) -> String {
    String::from_utf8_lossy(bytes.as_ref()).into_owned()
}

/// `$header->toString()` as text.
pub fn to_string(result: php2rs_rustfony_mime::Result<Vec<u8>>) -> String {
    text(result.unwrap())
}
