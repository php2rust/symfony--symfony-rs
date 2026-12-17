# Symfony HtmlSanitizer

Private workspace crate: a port of `symfony/html-sanitizer` v8.1.8
(`c67061a7`): `HtmlSanitizer`, `HtmlSanitizerConfig`, the native parser,
the DOM visitor and the text sanitizers, with the part of
league/uri-interfaces 7.8.0 that `UrlSanitizer` calls. MIT; Symfony
source and tests copyright Fabien Potencier; league/uri copyright
ignace nyamagana butera. No PHP source code is used. Unofficial, not
affiliated with or endorsed by Symfony or PHP.

```rust
use symfony_html_sanitizer::{HtmlSanitizer, HtmlSanitizerConfig};

let sanitizer = HtmlSanitizer::new(HtmlSanitizerConfig::new().allow_safe_elements());
assert_eq!(
    sanitizer.sanitize(r#"<a href="javascript:alert(1)" onclick="x()">Hi</a>"#),
    "<a>Hi</a>"
);
```

| Contract | Source | Evidence |
|---|---|---|
| `HtmlSanitizerConfig`: the default action, allowed, blocked and dropped elements, allowed and dropped attributes (`"*"` for all), forced attributes, link and media schemes, hosts and relative URLs, forced HTTPS, attribute sanitizers (added and removed by instance), the maximum input length and its InvalidArgumentException message | `HtmlSanitizerConfig.php`, `HtmlSanitizerAction.php` | HtmlSanitizerConfigTest (22) |
| `sanitize()` and `sanitizeFor()`: the context of the parent element (`head`, `textarea`/`title` as text, body otherwise), input cut to the maximum length, invalid UTF-8 refused, NUL as U+FFFD, the visitor's rendering (void elements, attribute encoding, the trailing space after a backtick) | `HtmlSanitizer.php`, `Visitor/DomVisitor.php`, `Visitor/Node/*.php` | HtmlSanitizerAllTest (10, 133 provider rows), HtmlSanitizerCustomTest (33) |
| `NativeParser`: the input as the children of the context element, as PHP 8.4's `Dom\HTMLDocument` builds them (a wrapped document, or `innerHTML` for the table and other contexts upstream lists) | `Parser/NativeParser.php` | NativeParserTest (2), the context rows of HtmlSanitizerAllTest |
| `UrlAttributeSanitizer` (link policy for `a`, `area`, `action`, `formaction` and `cite`, media policy otherwise) and `MetaRefreshAttributeSanitizer` | `Visitor/AttributeSanitizer/*.php` | HtmlSanitizerCustomTest |
| `UrlSanitizer::sanitize()` and `parse()`, on league/uri's `UriString::parse()`, `build()` and `HostRecord::from()` (IPv4, IPv6 with a link-local zone, IPvFuture, registered names, IDN hosts through UTS #46) | `TextSanitizer/UrlSanitizer.php` | UrlSanitizerTest (2 tests, 584 provider rows) |
| `StringSanitizer::htmlLower()` and `encodeHtmlEntities()`; the W3C reference lists | `TextSanitizer/StringSanitizer.php`, `Reference/W3CReference.php` | StringSanitizerTest (2), W3CReferenceTest (2, upstream's fixtures copied to `tests/fixtures`) |

## Rust shape

- The configuration methods return a changed copy, as upstream's
  `clone`. `array|string` arguments take a `Names` (`"*"` is all).
- Attribute sanitizers are `Arc<dyn AttributeSanitizer>`; removal
  compares the `Arc` pointers, as PHP compares instances.
- The parser is the `Parser` trait (`ParserInterface`); a parsed node is
  a `ParsedNode` (its tree and the context element's id).
- The visitor and the renderer walk the tree with a stack, so deep input
  (10,000 nested elements) does not overflow the thread's stack.
- league/uri is 7.8.0 because UrlSanitizerTest expects its path check
  (see PLAN.md).
