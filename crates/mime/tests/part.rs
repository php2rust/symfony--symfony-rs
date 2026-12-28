//! The tests of the `Part` namespace (Tests/Part).
//!
//! Upstream: none

mod alternative_part_test;
mod data_part_test;
mod digest_part_test;
mod form_data_part_test;
mod message_part_test;
mod mixed_part_test;
mod pgp_part_test;
mod related_part_test;
mod smime_part_test;
mod text_part_test;

use php2rs_rustfony_mime::header::{Header, Headers, ParameterizedHeader, UnstructuredHeader};

/// `new ParameterizedHeader($name, $value, $params)`.
pub fn parameterized(name: &str, value: &str, params: &[(&str, &str)]) -> Header {
    ParameterizedHeader::new(name, value, params.iter().map(|(k, v)| (*k, Some(*v))))
        .unwrap()
        .into()
}

/// `new UnstructuredHeader($name, $value)`.
pub fn unstructured(name: &str, value: &str) -> Header {
    UnstructuredHeader::new(name, value).unwrap().into()
}

/// `new Headers(...$headers)`.
pub fn headers(headers: Vec<Header>) -> Headers {
    Headers::new(headers).unwrap()
}

/// `implode('', iterator_to_array($chunks))`.
#[expect(clippy::needless_pass_by_value, reason = "takes the method's result")]
pub fn join(chunks: Vec<Vec<u8>>) -> Vec<u8> {
    chunks.concat()
}
