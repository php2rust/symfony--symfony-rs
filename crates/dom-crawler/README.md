<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony DomCrawler

Private workspace crate: a port of `symfony/dom-crawler` v8.2.2
(`e4fab5f8`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. No PHP or libxml source code is used.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use php2rs_rustfony_dom_crawler::{Crawler, CrawlerInput};

let html = "<html><body><p class=\"a\">Hello</p><a href=\"/x\">X</a></body></html>";
let crawler = Crawler::new(Some(CrawlerInput::from(html)), Some("http://localhost/"), None).unwrap();
assert_eq!(crawler.filter("p.a").unwrap().text(None, true).unwrap(), "Hello");
assert_eq!(
    crawler.filter("a").unwrap().attr("href", None).unwrap().as_deref(),
    Some("/x")
);
```

PHP's DOM is not available, so the crate brings its own: `dom::DomDocument`
and `dom::DomNode` are handles over a `php2rust-dom-html` tree (what
`DOMDocument::loadHTML()` builds, from compatibility-tools), XML is parsed
by `php2rust-dom` and copied into the same tree with its namespace
declarations, HTML5 is parsed by html5ever (PLAN.md, "HTML5 parsing for
DomCrawler"), and XPath runs on `php2rs-dom-xpath` (crates/dom-xpath).

| Contract | Source | Evidence |
|---|---|---|
| `Crawler`: `add*()` for nodes, node lists, HTML (charset from `<meta>`, in the encoding that the parser guesses for an unknown charset) and XML content (namespaces, `libxml_get_errors()`), HTML5 when the content starts with `<!doctype html>`; traversal (`eq`, `slice`, `siblings`, `closest`, `ancestors`, `children`, ...); `text()`, `innerText()`, `html()`, `outerHtml()`, `attr()`, `extract()`, `evaluate()`; `filter()`/`filterXPath()` with default and registered namespaces (`relativize()`); `selectLink/Image/Button()`, `link(s)`, `image(s)`, `form()`; `xpathLiteral()` | `Crawler.php` | CrawlerTest (139 of 142) |
| HTML5 trees as `parseHtml5()` and `copyFromHtml5ToDom()` build them, and their `saveHTML()` | `Crawler.php` | 47 recorded trees (`scripts/record.sh dom-crawler-html5` -> `tests/data/html5.json`) |
| The encodings of `parseHtml5()`: `<meta>` and byte order marks for an unknown charset, invalid bytes of UTF-16, ISO-2022-JP and Shift_JIS as PHP 8.4 reads them | `Crawler.php` | recorded (`scripts/record.sh dom-crawler-encodings` -> `tests/data/encodings.json`) |
| Which `<meta charset>` values `addContent()` keeps | `Crawler.php` | recorded (`scripts/record.sh dom-crawler-charsets` -> `tests/data/charsets.json`) |
| `Form`: fields of a form and of `form="id"` elements outside it, buttons, `getValues()`, `getFiles()`, `getPhpValues()`, `getPhpFiles()` (sizes cast to int), `getUri()`, `getMethod()` (`_method`, `formmethod`), `getName()`, `set/has/remove/get`, array access, `disableValidation()`; `FormFieldRegistry` with PHP's array key rules | `Form.php`, `FormFieldRegistry.php` | FormTest (81) |
| Fields: input, textarea, file (`upload()`, `setFilePath()`), choice (select, radio, checkbox; validation, `addChoice()`, multiple) | `Field/*` | the field tests (49 of 50) |
| `Link`, `Image`, `AbstractUriElement`, `UriResolver::resolve()` | `Link.php`, `Image.php`, `AbstractUriElement.php`, `UriResolver.php` | LinkTest (8), ImageTest (4), UriResolverTest (1, 52 rows) |
| PHPUnit constraints: selector exists, count, text same/contains, any text same/contains, attribute value same; their failure messages | `Test/Constraint/*` | the six constraint tests (10) |

292 of 296 upstream tests are ported; the other 4 are `n/a`
(`parity/symfony/dom-crawler.tsv`): two need libxml 2.12, one walks into
the entity nodes that the tree does not have, one calls a protected method
from a PHP subclass.
Exceptions are one `Error` enum: `InvalidArgument`, `Logic`,
`CssSelector`, `Dom` (`DOMException` with its code), `Type` and
`ExpectationFailed` (PHPUnit's `ExpectationFailedException`).

PHP removes the temporary copies that `FileFormField::upload()` makes in a
shutdown function. A Rust program has none: call
`field::remove_temporary_files()` before it ends.
