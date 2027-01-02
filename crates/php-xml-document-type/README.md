<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Document types in XML documents

Private workspace crate (`php2rs-xml-document-type`). symfony/config's
`XmlUtils` and symfony/serializer's `XmlEncoder` contain the same private
method `hasDocumentType()`; their ports share this one. MIT. Unofficial,
not affiliated with or endorsed by Symfony or PHP.

libxml processes the internal subset of a document type before its caller
can refuse the document. So both packages look for a document type before
they parse.

| Contract | Source | Evidence |
|---|---|---|
| `has_document_type()`: byte order marks, UTF-16 and UCS-4 (NUL bytes removed), EBCDIC, malformed XML declarations, encodings that iconv decodes, document types in comments, processing instructions and CDATA sections, the limits of libxml (50,000 bytes, three for each byte of a document that is not in UTF-8) | `XmlUtils::hasDocumentType()`, `XmlEncoder::hasDocumentType()` of 8.2.3 | symfony/config's `tests/recorded_xml_utils.rs` and symfony/serializer's `tests/encoder/` (results recorded from PHP 8.4.27) |
| `with_known_encoding()`: the document in UTF-8 when it declares an encoding that libxml decodes through iconv | libxml 2.9.14, glibc's iconv | symfony/serializer's `tests/encoder/`; the unit tests of `src/iconv.rs` for UTF-7 |

Encoding names are read as WHATWG labels (encoding_rs), UTF-7 added. An
encoding that iconv knows and encoding_rs does not know is refused, as an
unknown one.
