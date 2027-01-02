<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony WebLink

Private workspace crate: a port of `symfony/web-link` v8.2.2 (`5a8a847d`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use std::sync::Arc;

use php2rs_rustfony_web_link::{GenericLinkProvider, HttpHeaderSerializer, Link};

let provider = GenericLinkProvider::new([
    Arc::new(Link::new(Some(Link::REL_PRELOAD), "/style.css").with_attribute("as", "style")),
]);
let links = provider.get_links();
let header = HttpHeaderSerializer::new()
    .serialize(links.iter().map(AsRef::as_ref))
    .unwrap();
assert_eq!(Some("</style.css>; rel=\"preload\"; as=\"style\"".into()), header);
```

| Contract | Source | Evidence |
|---|---|---|
| `Link`: target, relations (kept as array keys: a relation added again keeps its place), attributes (any PHP value `withAttribute()` takes), `isTemplated()`, the `REL_*` and `AS_*` constants; a PHP object (`Psr\Link\EvolvableLinkInterface`) | `Link.php` | LinkTest |
| `GenericLinkProvider`: links by object identity (`spl_object_id()` = `Arc::ptr_eq`), `getLinksByRel()`; a PHP value for the `_links` request attribute | `GenericLinkProvider.php` | GenericLinkProviderTest |
| `Link` and `GenericLinkProvider` made and called by name from PHP-style code | `Link.php`, `GenericLinkProvider.php` | 44 recorded calls (`scripts/record.sh web-link-objects`) |
| `HttpHeaderSerializer`: `Link` header values, templated links left out, `"` and `\` escaped, `true` attributes as bare names, array attributes repeated | `HttpHeaderSerializer.php` | HttpHeaderSerializerTest |
| `HttpHeaderParser`: the first `rel` only, the quoted pairs of quoted values unescaped, valueless parameters as `true`, repeated parameters as lists | `HttpHeaderParser.php` | HttpHeaderParserTest (6 of 7) |
| `JsonLinksetSerializer`, `JsonLinksetParser`: links as an `application/linkset+json` document (RFC 9264) and back, by context (`anchor`) and relation type | `JsonLinkset*.php` | JsonLinksetSerializerTest, JsonLinksetParserTest |
| `LinkTemplateHeaderSerializer`, `LinkTemplateHeaderParser`: templated links as `Link-Template` header values (RFC 9652) and back; an invalid header gives no links | `LinkTemplateHeader*.php` | LinkTemplateHeaderSerializerTest, LinkTemplateHeaderParserTest |
| `AddLinkHeaderListener`: the main request's links appended to the response's `Link` header, the templated ones to `Link-Template` | `EventListener/AddLinkHeaderListener.php` | AddLinkHeaderListenerTest |
| `WebLinkBundle` and its `Resources/config/web_link.php` (feature `dependency-injection`), with the container constructors of its services | `WebLinkBundle.php` | WebLinkBundleTest, WebLinkBundleExtensionTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |

The PSR-13 interfaces (`psr/link`) are not separate Rust traits: `Link`
and `GenericLinkProvider` are their only implementations here, and their
PHP objects answer `instanceof` for the interfaces.
