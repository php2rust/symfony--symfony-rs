<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-php-html5

Private workspace crate: the tree PHP 8.4's `Dom\HTMLDocument` parses,
built by html5ever's WHATWG tree construction (lexbor, PHP's parser,
follows the same algorithm). Used by symfony/dom-crawler's HTML5 parse
(`createFromString()`) and symfony/html-sanitizer's `NativeParser`
(`createFromString()` of a document, `innerHTML` of an element).

| Contract | Evidence |
|---|---|
| `parse_document(html)`: the document tree (document type, elements with their qualified names and attributes in order, text merged as the tree builder inserts it, comments, a template's contents), scripting off as in PHP (`<noscript>` content is parsed) | `tests/recorded.rs` (PHP 8.4.27's trees, `scripts/record.sh php-html5`); symfony-dom-crawler's HTML5 tests; symfony-html-sanitizer's tests |
| `parse_fragment(html, context)`: `$element->innerHTML = $html` on an HTML element named `context`: the nodes the fragment algorithm builds, as the children of the returned root | `tests/recorded.rs`; symfony-html-sanitizer's tests (`caption`, `td`, `tr` ... contexts) |

Elements and attributes keep html5ever's `QualName`: an HTML element's
local name is lower case, foreign ones keep their adjusted names
(`foreignObject`, `xlink:href`). Parse errors are not reported (PHP
drops them unless asked).

`Tree::children()` is `$node->childNodes`: the contents of a `<template>`
are not in it. `DomCrawler` parses with `Dom\HTML_NO_DEFAULT_NS`, where they
are, so it reads `NodeKind::Element::template_contents` itself.

Two differences between lexbor and html5ever are emulated:

- In the "in column group" insertion mode lexbor reads a run of text as one
  token, inserts its leading whitespace and ignores the rest, where
  html5ever inserts every whitespace run. The sink drops whitespace that
  follows ignored characters (HtmlSanitizerAllTest's `colgroup` context
  row pins it).
- lexbor loses an `<image>` tag that is directly in a table (`<table><image>`),
  where html5ever inserts an `img` element before the table.

Two differences stay. They were found by comparing 90,000 random documents
through symfony/html-sanitizer, where six outputs differ:

- lexbor does not read a form feed as whitespace in a column group and in
  the head. It ignores it or moves it, where html5ever keeps it there.
- html5ever does not treat the SVG and MathML integration points (`desc`,
  `title`, `foreignObject`, `mi`, `annotation-xml`, ...) as special elements.
  So the end tag of an element around them, as in
  `<x-a><svg><desc></x-a>k`, closes them. PHP ignores that end tag.
