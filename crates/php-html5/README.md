# symfony-php-html5

Private workspace crate: the tree PHP 8.4's `Dom\HTMLDocument` parses,
built by html5ever's WHATWG tree construction (lexbor, PHP's parser,
follows the same algorithm). Used by symfony/dom-crawler's HTML5 parse
(`createFromString()`) and symfony/html-sanitizer's `NativeParser`
(`createFromString()` of a document, `innerHTML` of an element).

| Contract | Evidence |
|---|---|
| `parse_document(html)`: the document tree (document type, elements with their qualified names and attributes in order, text merged as the tree builder inserts it, comments, a template's contents), scripting off as in PHP (`<noscript>` content is parsed) | symfony-dom-crawler's HTML5 tests; symfony-html-sanitizer's tests |
| `parse_fragment(html, context)`: `$element->innerHTML = $html` on an HTML element named `context`: the nodes the fragment algorithm builds, as the children of the returned root | symfony-html-sanitizer's tests (`caption`, `td`, `tr` ... contexts) |

Elements and attributes keep html5ever's `QualName`: an HTML element's
local name is lower case, foreign ones keep their adjusted names
(`foreignObject`, `xlink:href`). Parse errors are not reported (PHP
drops them unless asked).

One known difference between lexbor and html5ever is emulated: in the
"in column group" insertion mode lexbor reads a run of text as one
token, inserts its leading whitespace and ignores the rest, where
html5ever inserts every whitespace run. The sink drops whitespace that
follows ignored characters (HtmlSanitizerAllTest's `colgroup` context
row pins it).
