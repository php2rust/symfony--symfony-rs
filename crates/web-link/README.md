# Symfony WebLink

Private workspace crate: a port of `symfony/web-link` v8.1.0 (`87ca0429`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use std::sync::Arc;

use symfony_web_link::{GenericLinkProvider, HttpHeaderSerializer, Link};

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
| `HttpHeaderSerializer`: `Link` header values, templated links left out, `"` escaped when no backslash comes before it, `true` attributes as bare names, array attributes repeated | `HttpHeaderSerializer.php` | HttpHeaderSerializerTest |
| `HttpHeaderParser`: the first `rel` only, `stripcslashes()` on quoted values, valueless parameters as `true`, repeated parameters as lists | `HttpHeaderParser.php` | HttpHeaderParserTest |
| `AddLinkHeaderListener`: the main request's links appended to the response's `Link` header | `EventListener/AddLinkHeaderListener.php` | AddLinkHeaderListenerTest |

The PSR-13 interfaces (`psr/link`) are not separate Rust traits: `Link`
and `GenericLinkProvider` are their only implementations here, and their
PHP objects answer `instanceof` for the interfaces.
