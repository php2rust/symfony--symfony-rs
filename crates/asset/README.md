<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Asset

Private workspace crate: a port of `symfony/asset` v8.2.2 (`14a8a3f6`), as
installed by symfony/demo: asset packages (plain, path and URL), the
named-package registry, the version strategies (none, static, JSON
manifest) and the request contexts. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

```rust
use std::sync::Arc;

use php2rs_rustfony_asset::version_strategy::StaticVersionStrategy;
use php2rs_rustfony_asset::{PackageInterface, PathPackage};

let package = PathPackage::new(b"/static", Arc::new(StaticVersionStrategy::new("v1", None)), None);
assert_eq!(package.get_url(b"app.css").ok(), Some(b"/static/app.css?v1".to_vec()));
```

| Contract | Source | Evidence |
|---|---|---|
| `Package`: absolute URLs (`://`, `//`) unchanged, other paths through the version strategy; `getVersion()` | `Package.php`, `PackageInterface.php` | PackageTest (2, 11 rows) |
| `PathPackage`: the base path with one leading and one trailing slash, after the context's base path; root-relative and absolute results unchanged | `PathPackage.php` | PathPackageTest (3, 23 rows) |
| `UrlPackage`: one or several base URLs (one chosen by `crc32()` of the path), the HTTPS ones for a secure context, upstream's messages for no base URL and a URL without a scheme | `UrlPackage.php` | UrlPackageTest (5, 35 rows) |
| `Packages`: the default and the named packages, upstream's messages for a missing one | `Packages.php` | PackagesTest (5) |
| `EmptyVersionStrategy`, `StaticVersionStrategy` (a `sprintf()` format, `%s?%s` by default; a leading slash kept) | `VersionStrategy/EmptyVersionStrategy.php`, `VersionStrategy/StaticVersionStrategy.php`, `VersionStrategy/VersionStrategyInterface.php` | EmptyVersionStrategyTest (2), StaticVersionStrategyTest (2) |
| `JsonManifestVersionStrategy`: a local or remote (HTTP client) manifest read once; strict mode's messages for a missing file, a missing key (with the alternatives, closest first) and a failed request; upstream's messages for bad JSON and a remote manifest without a client | `VersionStrategy/JsonManifestVersionStrategy.php`, `Exception/*.php` | JsonManifestVersionStrategyTest (8, local and `MockHttpClient` manifests) |
| `NullContext`, `RequestStackContext` (the main request's base path and scheme, or the defaults without a request) | `Context/*.php` | NullContextTest (2), RequestStackContextTest (5) |
| `AssetBundle` and its `Resources/config/assets.php` (feature `dependency-injection`), with the container constructors of the packages, the version strategies and the contexts | `AssetBundle.php` | AssetBundleTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |
| Feature `dependency-injection`: an application's own package, version strategy or context object in the services (`CalledObject`; its exception stays the same object) | `PackageInterface.php`, `VersionStrategy/VersionStrategyInterface.php`, `Context/ContextInterface.php` | 6 recorded calls (`scripts/record.sh asset-objects`) |

Known differences:

- Interfaces are traits whose methods return a `Result`: a request's
  answers and a manifest's reading may throw.
- `RequestStackContextTest` stubs `Request`; the port's test uses real
  requests whose server parameters give the base path `/test-path` and
  HTTPS.
- Exceptions of symfony/http-client and symfony/http-foundation that pass
  through keep their message, with the class `Passed`.
- A manifest value that is not a string, an integer or a boolean (PHP
  would convert a float to a string) is refused with a `TypeError`
  message.
