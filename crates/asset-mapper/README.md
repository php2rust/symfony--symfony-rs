<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony AssetMapper

Private workspace crate: a port of the core of `symfony/asset-mapper`
v8.2.1 (`8ecfe7cc`), as installed by symfony/demo: the repository of
mapped directories, the asset factory with digests, the CSS, JavaScript
and source-map compilers, the compiled-config reader and the
`importmap.php` reader and writer. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

```rust
use php2rs_rustfony_asset_mapper::AssetMapperRepository;

let repository = AssetMapperRepository::new(
    vec![(b"assets".to_vec(), Vec::new())],
    "/path/to/project",
);
let _ = repository;
```

| Contract | Source | Evidence |
|---|---|---|
| `AssetMapperRepository`: `find()`, `findLogicalPath()`, `all()` over relative, absolute and namespaced directories; excluded path patterns (`Glob::toRegex()`); dot files excluded or not | `AssetMapperRepository.php` | AssetMapperRepositoryTest (10) |
| `AssetMapper`: `getAsset()`, `allAssets()`, `getAssetFromSourcePath()`, `getPublicPath()` through the compiled `manifest.json` | `AssetMapper.php`, `AssetMapperInterface.php` | AssetMapperTest (5) |
| `MappedAsset` (logical and public paths, public extension, dependencies, file dependencies, JavaScript imports) and `JavaScriptImport` | `MappedAsset.php`, `ImportMap/JavaScriptImport.php` | MappedAssetTest (4), JavaScriptImportTest (1) |
| `MappedAssetFactory`: public paths with digest (md5 of the compiled content), pre-digested names, vendor assets, content kept only when compilers change it, `CircularAssetsException` messages (also on retry), retry after a compiler failure, `reset()` | `Factory/MappedAssetFactory.php`, `Factory/MappedAssetFactoryInterface.php`, `Exception/*.php` | MappedAssetFactoryTest (14) |
| `AssetMapperCompiler` (compilers in order, asset mapper made once) | `AssetMapperCompiler.php`, `Compiler/AssetCompilerInterface.php` | AssetMapperCompilerTest (1) |
| `CssAssetUrlCompiler`: `url()` and `@import` paths (with and without `url()`, media queries, `./` and `../`), comments left alone, absolute paths, URLs and data URIs ignored, missing-import modes | `Compiler/CssAssetUrlCompiler.php` | CssAssetUrlCompilerTest (3, with 31 recorded rows) |
| `SourceMappingUrlsCompiler` | `Compiler/SourceMappingUrlsCompiler.php` | SourceMappingUrlsCompilerTest (1, 7 recorded rows) |
| `JavaScriptImportPathCompiler`: static and dynamic imports found outside comments and strings (`JavaScriptImportScanner`, which skips regular expressions and template literals too), relative paths updated for the public path, bare imports through the importmap, circular assets, missing-import modes and their messages | `Compiler/JavaScriptImportPathCompiler.php`, `Compiler/Parser/JavaScriptImportScanner.php` | JavaScriptImportPathCompilerTest (13 of 14, 80 recorded rows), JavaScriptImportScannerTest (1, 155 recorded rows) |
| `PublicAssetsPathResolver`, `LocalPublicAssetsFilesystem` (`write()`, `copy()`) | `Path/*.php` | PublicAssetsPathResolverTest (1), LocalPublicAssetsFilesystemTest (3) |
| `CompiledAssetMapperConfigReader` (JSON files in the compiled directory; ignored in debug mode; kept in a PSR-6 pool, feature `cache`) | `CompiledAssetMapperConfigReader.php` | CompiledAssetMapperConfigReaderTest (11) |
| `importmap.php`: entries read (local, remote, type, entrypoint, upstream's messages for invalid keys, types and option pairs) and written (the header comment, `VarExporter::export()`); path conversions; `ImportMapEntry`, `ImportMapEntries`, `ImportMapType`; `RemotePackageStorage` (download paths, `save()`, extra files) | `ImportMap/ImportMapConfigReader.php`, `ImportMap/ImportMapEntry.php`, `ImportMap/ImportMapEntries.php`, `ImportMap/ImportMapType.php`, `ImportMap/RemotePackageStorage.php` | ImportMapConfigReaderTest (8 of 9), ImportMapEntryTest (4), ImportMapEntriesTest (4), RemotePackageStorageTest (8) |
| The importmap data: entrypoint names, the raw data (`path` and `type` of each root entry and of the entries its JavaScript adds implicitly, upstream's messages for missing assets), the eager imports of an entrypoint (breadth first, deduplicated), the rendered entrypoints and their eager imports first with `preload`; the compiled `importmap.json` and `entrypoint.<name>.json` when present; the `integrity` hashes | `ImportMap/ImportMapGenerator.php` | ImportMapGeneratorTest (24) |
| The importmap HTML: the `<script type="importmap">` JSON (an empty map is `{}`), asset packages for paths and `/` import names, the polyfill script (hidden from the map; the default jspm.io one with `crossorigin` and `integrity`; no `nonce` in its body), CSS and JSON loaders as `data:` URLs, `modulepreload` and stylesheet links, script attributes, entrypoint imports; upstream's messages for a missing polyfill and `src`/`type` attributes | `ImportMap/ImportMapRenderer.php` | ImportMapRendererTest (18), the whole HTML of 12 configurations recorded from PHP |
| `CachedMappedAssetFactory`: each built asset kept in `<cacheDir>/<xxh128>.php` as PHP's `serialize()` text (declared-property order, back-references for a repeated dependency) with its file, directory, source and import resources; in debug mode the resources are checked, once for each file until `reset()`; `reset()` forwarded | `Factory/CachedMappedAssetFactory.php` | CachedMappedAssetFactoryTest (10), `serialize()` of 4 assets and of a cache file recorded from PHP |
| `MapperAwareAssetPackage`: mapped assets at their public path through the decorated package (its version skipped for them when a package without version is given, also for paths under the public prefix), the front controller of the main request added for the dev server's prefix | `MapperAwareAssetPackage.php` | MapperAwareAssetPackageTest (11), MapperAwareAssetPackageIntegrationTest (1, `assets.packages` of the test kernel) |
| Compressors: gzip (zopfli's command when found, else the `compress.zlib` wrapper through flate2, level 9), Brotli and Zstandard (the extension's wrapper with the `brotli` / `zstd` feature, else the command), zopfli (command only), the chain of the supported ones with a warning for each other; upstream's unsupported reasons; commands run as symfony/process's `mustRun()` (60 s timeout, `ProcessFailedException` and `ProcessTimedOutException` messages) | `Compressor/*.php` | GzipCompressorTest (2), BrotliCompressorTest (1), ZstandardCompressorTest (1), ChainCompressorTest (1); skipped as upstream when a compressor is unsupported |
| `ImportMapManager`: `require()` (local paths converted to `./` paths, remote packages through the resolver), `remove()`, `update()` (all or some remote packages, entrypoint status kept), the removed package's file deleted, `parsePackageName()`; `RemotePackageDownloader` (packages missing, at another version or missing an extra file downloaded; `installed.php` read as data and written with `var_export()`); `PackageRequireOptions`, `PackageUpdateInfo`, `Resolver\PackageResolverInterface`, `ResolvedImportMapPackage` | `ImportMap/ImportMapManager.php`, `ImportMap/RemotePackageDownloader.php`, `ImportMap/PackageRequireOptions.php`, `ImportMap/PackageUpdateInfo.php`, `ImportMap/Resolver/PackageResolverInterface.php`, `ImportMap/Resolver/ResolvedImportMapPackage.php` | ImportMapManagerTest (14), RemotePackageDownloaderTest (4, the whole `installed.php` recorded from PHP), PackageUpdateInfoTest (2), `var_export()` of 16 values recorded from PHP |
| `JsDelivrEsmResolver`: versions from jsDelivr's API (`?specifier=` constraints), `+esm` builds and CSS files, the packages their imports add, CSS entrypoints that jsDelivr did not guess; downloads with bare imports, the last `sourceMappingURL` removed, CSS `url()` files fetched recursively; upstream's error messages with the response body; `BatchHttpClient` (at most 250 pending requests) | `ImportMap/Resolver/JsDelivrEsmResolver.php`, `ImportMap/BatchHttpClient.php` | JsDelivrEsmResolverTest (9, 30 recorded rows) |
| `ImportMapUpdateChecker`: the latest version of each remote package from the npm registry (all, or by package or import name), the update type (`version_compare()`, then the major, minor and patch parts as strings), a minimum release age that withholds newer versions; `ImportMapAuditor`: GitHub's advisories for the remote npm packages, matched by their version ranges; `ImportMapPackageAudit`, `ImportMapPackageAuditVulnerability`; upstream's messages | `ImportMap/ImportMapUpdateChecker.php`, `ImportMap/ImportMapAuditor.php`, `ImportMap/ImportMapPackageAudit.php`, `ImportMap/ImportMapPackageAuditVulnerability.php` | ImportMapUpdateCheckerTest (6), ImportMapAuditorTest (4), `version_compare()` of 1,600 pairs recorded from PHP |
| `ImportMapVersionChecker`: the dependencies of each remote package (`installed.php`) checked against the npm registry's `dependencies` and `peerDependencies` (`array_merge()`), missing ones and unsatisfied versions as `PackageVersionProblem`s, local dependencies skipped; npm constraints converted to Composer's (`convertNpmConstraint()`: tags, URLs and `user/repo` refused, `v` and `.x` rewritten, hyphen ranges, `~X.Y`, pre-releases that Composer does not know as `-dev`) and matched with composer/semver (php2rust/composer--semver-rs); the first failed request's `RuntimeException` with its body | `ImportMap/ImportMapVersionChecker.php`, `ImportMap/PackageVersionProblem.php`, `Command/VersionProblemCommandTrait.php` | ImportMapVersionCheckerTest (3, 10 + 25 cases), `convertNpmConstraint()` of 38 constraints recorded from PHP |
| Commands (feature `console`): `importmap:outdated` (table or JSON), `importmap:audit` (table, summary lines or JSON; upstream's message for an unknown format), `importmap:remove`, `assets:compress`, `asset-map:compile` (assets written, `manifest.json`, `importmap.json` and entrypoint files saved, `PreAssetsCompileEvent` dispatched: its output is a buffer the command writes out after the dispatch), `debug:asset-map` (paths and assets filtered by name, extension and vendor, sorted as PHP's `<=>`, long paths shortened); `importmap:require` (names parsed, `--path` for one package, `--dry-run` through `requirePackages()` on empty entries, the table of new packages when verbose), `importmap:update` (all or the given packages), both with the version problems as warnings on the raw output (outside the style's buffer, as upstream); `importmap:install` (the progress bar of the downloads, written to the output, or its error output, when they end, then the result) | `Command/*.php`, `Event/PreAssetsCompileEvent.php` | ImportMapOutdatedCommandTest (7, 3 cases), ImportMapAuditCommandTest (4), ImportMapRequireCommandTest (4, 5 cases; the filesystem test on the hand-wired `ImportMapTestAppKernel`), the output of 8 require/update runs with a real version checker recorded from PHP, the output of 16 runs, 2 compile runs (with the files written), 9 debug runs and 3 `importmap:install` runs (with the files downloaded) recorded from PHP; AssetMapperCompileCommandTest (3) and DebugAssetsMapperCommandTest (4) on the hand-wired test kernel of `tests/kernel.rs` |
| `AssetMapperDevServerSubscriber` (feature `http-kernel`): main requests under the public prefix answered with the asset (its content, else a `BinaryFileResponse` of its source), public, immutable, one week, the digest as ETag, the media type of the extension (upstream's map, merged with the given one), `X-Assets-Dev`; upstream's 404 message; the public path's logical path kept in a symfony/cache pool; responses marked `X-Assets-Dev` stop propagation. No `Profiler` argument (not ported) | `AssetMapperDevServerSubscriber.php` | 15 requests, the cache, the response event and the subscribed events recorded from PHP; AssetMapperDevServerSubscriberFunctionalTest (5 of 6) through an `HttpKernel` on the test kernel |
| `AssetMapperBundle` with its `Resources/config/*.php` (feature `dependency-injection`, module `bundle`): the `asset_mapper` configuration, the services and commands with their run-time constructors (`dependency_injection::services`); `RemoveMissingDependenciesPass` | `AssetMapperBundle.php`, `DependencyInjection/RemoveMissingDependenciesPass.php` | AssetMapperBundleTest, RemoveMissingDependenciesPassTest |

The tests' data providers are recorded from PHP
(`scripts/record.sh asset-mapper`).

## Rust shape

- Paths and contents are bytes. Mapped directories are `(path,
  namespace)` pairs in configuration order.
- `importmap.php` is read as data: `<?php return [...];` with array,
  string, number, boolean and null literals. Any other PHP code is
  refused with its line and column (an `Unsupported` error), not run.
- Interfaces that the tests mock are traits: `AssetMapperInterface`,
  `MappedAssetFactoryInterface`, `AssetCompilerInterface`,
  `CompiledAssetMapperConfig`, `ImportMapConfig`, `RemotePackageStore`,
  `PublicAssetsPathResolverInterface`, `PublicAssetsFilesystemInterface`.
- The asset mapper that compilers receive is made by a factory closure
  (upstream's `Closure $assetMapperFactory`), once.
- The pcre backtrack limit is php-pcre's fixed 1,000,000 (no `ini_set()`).
- The importmap renderer adds its `preload` links to the request with the
  feature `web-link` (upstream: when symfony/web-link is installed) and a
  request stack (`with_request_stack()`). Its charset is `UTF-8` only;
  another is refused.
- A cache file that does not hold a serialized `MappedAsset` is refused
  (`Unsupported`); one `JavaScriptImport` object added twice is written
  twice, not as a back-reference (imports are values here).
