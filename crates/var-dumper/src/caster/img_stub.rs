//! Port of Symfony\Component\VarDumper\Caster\ImgStub.php: an image,
//! dumped by `HtmlDumper` as an `<img>` tag.
//!
//! Upstream: symfony/var-dumper Caster/ImgStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::cloner::stub::{Kind, Stub, StubObject};

/// `new ImgStub($data, $contentType, $size)`.
pub fn new(data: &[u8], content_type: &str, size: &str) -> Arc<StubObject> {
    let mut attr = PhpArray::new();
    attr.insert("img-data", Value::string(data.to_vec()));
    attr.insert("img-size", Value::from(size));
    attr.insert("content-type", Value::from(content_type));
    StubObject::new(
        Kind::ImgStub,
        Stub {
            value: Value::from(""),
            attr,
            ..Stub::default()
        },
    )
}
