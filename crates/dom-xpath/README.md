<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php-dom-xpath

Private workspace crate: `DOMXPath::evaluate()` and `DOMXPath::query()`
as PHP 8.4.27 runs them on libxml 2.9.14. XPath 1.0 over any DOM that
implements `Tree`; `php2rust-dom-html`'s `Document` (what
`DOMDocument::loadHTML()` builds) implements it. Written from the XPath
1.0 recommendation and PHP's recorded answers; no libxml source is used.
MIT. Unofficial, not affiliated with or endorsed by PHP or libxml.

```rust
use php2rs_dom_xpath::{DomXPath, Value};
use php2rs_compatibility_tools::dom_html::load_html;

let doc = load_html(b"<ul><li>1</li><li class=odd>2</li></ul>").unwrap();
let xpath = DomXPath::new(&doc);
let nodes = xpath.query(b"//li[@class = 'odd']", None).unwrap();
assert_eq!(xpath.string_value(nodes[0]), "2");
assert_eq!(xpath.evaluate(b"count(//li)", None), Ok(Value::Number(2.0)));
```

| Contract | Evidence |
|---|---|
| The 13 axes (reverse axes count positions backwards), name tests (`*`, `prefix:*`, QNames with registered prefixes), `node()`, `text()`, `comment()`, `processing-instruction()` | `tests/data/xpath.json` (456 cases, `scripts/record.sh dom-xpath`) |
| Predicates, filter expressions, unions, `//`, `.`, `..`, `@` | same |
| Operators: `or`, `and`, `=`, `!=`, `<`, `<=`, `>`, `>=` (node-set comparisons included), `+`, `-`, `*`, `div`, `mod`, unary `-` | same |
| The core functions: `last`, `position`, `count`, `id`, `local-name`, `namespace-uri`, `name`, `string`, `concat`, `starts-with`, `contains`, `substring-before`, `substring-after`, `substring`, `string-length`, `normalize-space`, `translate`, `boolean`, `not`, `true`, `false`, `lang`, `number`, `sum`, `floor`, `ceiling`, `round` | same |
| libxml's number to string (15 significant digits, exponent form above 1e9 and below 1e-5) and string to number (an exponent; `1e` is 1; no `+`) | same |
| The warnings PHP gives before `false`: `Invalid expression`, `Undefined namespace prefix`, `xmlXPathCompOpEval: function f not found` + `Unregistered function`, `Undefined variable`, `Invalid type`, `Invalid number of arguments`, `Unfinished literal`, `Invalid predicate`, `Start of literal`, `Missing closing curly brace`, `Invalid context position`, `Invalid context size` | same |

## Differences

- No variables (`registerPhpFunctions()` and XPath variables are not
  supported): `$name` is `Undefined variable`, as with a plain
  `DOMXPath`.
- Some unfinished expressions get another libxml warning in PHP
  (`f(` is `Unregistered function`, `concat("a",` is `Invalid number of
  arguments`); here they are `Invalid expression`. All give `false`.
