<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Intl

Private workspace crate: a port of `symfony/intl` v8.2.2 (`5e80f100`), as
installed by symfony/demo. MIT; Symfony source, tests and data copyright
Fabien Potencier, the data from the Unicode CLDR via ICU 79.1. No PHP
source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

The names come from symfony/intl's own data, as shipped: its PHP bundles
(`Resources/data/<type>/<locale>.php`) converted to JSON by the oracle
(`scripts/record.sh intl-data`), in `Resources/data/<type>/<locale>.json`.
The files are compiled into the program (about 10 MB), so a program needs no
data files next to it; `Intl::get_data_directory()` only names them.
A bundle stores each name at the position of its code in the `Index` of the
`meta` bundle. The names of the locales are made at run time from the names
of their language, script and region.
Names are sorted with the `Collator` of php-intl
([php2rust/compatibility-tools](https://github.com/php2rust/compatibility-tools)),
in the order of ICU 78.3.

```rust
use php2rs_rustfony_intl::{Countries, Currencies, Languages, Timezones};

assert_eq!("Deutschland", Countries::get_name("DE", Some("de")).unwrap());
assert_eq!("€", Currencies::get_symbol("EUR", Some("en")).unwrap());
assert_eq!("English", Languages::get_name("en", Some("en")).unwrap());
assert_eq!("GMT+01:00", Timezones::get_gmt_offset("Europe/Paris", Some(0), Some("en")).unwrap());
assert!(Countries::get_name("ZZ", None).unwrap_err().is_missing_resource());
```

| Contract | Source | Evidence |
|---|---|---|
| `Countries`: alpha-2, alpha-3 and numeric codes, names, the user-assigned codes (`XK`) by `withUserAssigned()` or `SYMFONY_INTL_WITH_USER_ASSIGNED` | `Countries.php` | CountriesTest (23), CountriesWithUserAssignedTest (20), CountriesEnvVarTest (3); oracle calls |
| `Currencies`: names, symbols, fraction digits, rounding, numeric codes, `forCountry()` and `isValidIn*()` with legal tender, active and date filters | `Currencies.php` | CurrenciesTest (37); oracle calls (forCountry: 252) |
| `Languages`, `Scripts`, `Locales`: codes, names, alpha-3 codes, aliases | `Languages.php`, `Scripts.php`, `Locales.php` | LanguagesTest (18), ScriptsTest (8), LocalesTest (14); oracle calls |
| `Timezones`: ids, names, raw and GMT offsets, countries | `Timezones.php` | TimezonesTest (24); oracle calls (offsets: 264) |
| `Locale`: the fallback chain and the default fallback | `Locale.php` | LocaleTest (4); oracle `Locale::getFallback` (68) |
| `Intl`: the ICU versions (78.3) and the data directory | `Intl.php` | IntlTest (5) |
| The readers: `PhpBundleReader` (on the JSON data, messages naming the `.php` file), `JsonBundleReader`, `BufferedBundleReader`, `BundleEntryReader` (aliases, parents, fallbacks, merged multi-valued entries), `RingBuffer`, `RecursiveArrayAccess` | `Data/Bundle/Reader/`, `Data/Util/` | BundleEntryReaderTest (19), PhpBundleReaderTest (5), JsonBundleReaderTest (6), RingBufferTest (8) |
| Exception classes and messages, e.g. `Couldn't read the indices [Names][ZZ] for the locale "en" in "…/regions". The indices also couldn't be found for the fallback locale(s) "root".` with the previous exception | `Exception/`, all | Oracle calls compare class, message and previous exception |
| The key order of every `getNames()` | All | Oracle `names`: 40 display locales × 8 methods, all 320 lists in exactly PHP's order |

Vectors: `scripts/record.sh intl` runs `oracle/recorders/intl.php` on
PHP 8.4.27 with ICU 78.3 (the `php-icu78` oracle service) and writes
`tests/data/intl.json`: the upstream test classes' constants (the data
providers' locales and code lists the ported tests read), the key order of
320 `getNames()` lists and 1375 calls with their result or exception.
`tests/recorded.rs` replays them; all 1375 calls answer as PHP did.

## Differences

- `getNames()` of `en_US_POSIX`, whose collation php-intl does not
  provide, is refused (`Error::Unsupported`); its names are read.
- The data update tooling is not ported: the bundle writers and compiler,
  the data generators, `IntlBundleReader`, `LocaleScanner`, `GitRepository`,
  `IcuVersion`, `Version` and `GzipStreamWrapper` (the data has no
  `.php.gz` bundles, and `Resources/bin/prune` makes PHP files). Their tests are `n/a` in `parity/symfony/intl.tsv`.
- `BundleEntryReaderTest::testMergeTraversables` is not ported: the readers
  return arrays, never `Traversable`s.
- PHP's `\Locale::setDefault()`, `Locale::setDefaultFallback()` and
  `Countries::withUserAssigned()` are per thread, as php-intl keeps the
  default locale.
