<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Emoji

A port of `symfony/emoji` v8.2.3 (`e8c78b7e`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use php2rs_rustfony_emoji::EmojiTransliterator;

let tr = EmojiTransliterator::create("en", EmojiTransliterator::FORWARD).unwrap();
assert_eq!("a grinning cat", tr.transliterate_str("a 😺"));
let tr = EmojiTransliterator::create("github", EmojiTransliterator::REVERSE).unwrap();
assert_eq!("🎉", tr.transliterate_str(":tada:"));
```

The maps of `Resources/data/*.php` (CLDR emoji names in 166 locales, the
GitHub, GitLab, Slack and text short codes, `emoji-strip`) ship as TSV
under `data/` (30 MB of text), written from what PHP loads by
`scripts/record.sh emoji` (`oracle/recorders/emoji_data.php`). They are
read from this crate's directory when a transliterator is first created,
one map at a time, and kept for the process (upstream's `static $maps`).

| Contract | Source | Evidence |
|---|---|---|
| `create()` (ids in any case, `emoji-` added, the reverse ids, the `IntlException` of an unknown id or of a reverse that does not exist, with ext-intl's message and code), `createInverse()`, `$id`, `listIDs()` | `EmojiTransliterator.php` | EmojiTransliteratorTest; `tests/oracle.rs`: 48 `create()` calls as on ext-intl (ICU 72.1) |
| `transliterate()` of a whole string: the quick check, then the variation selectors (U+FE0F) that the map does not know removed, then `strtr()` (longest key first) | `EmojiTransliterator.php` | EmojiTransliteratorTest; `tests/oracle.rs`: 240 calls on 12 maps |
| `transliterate($string, $start, $end)` on UTF-16 offsets: the slice ICU's `[:any:]* > <cookie>` rule finds, an empty slice left alone, a slice that splits a surrogate pair extended to the whole character, ext-intl's `ValueError`s and errors (not UTF-8, offsets past the end), `getErrorCode()` and `getErrorMessage()` | `EmojiTransliterator.php`, ext-intl `Transliterator` | EmojiTransliteratorTest; `tests/oracle.rs`: 480 slices, 6 `IntlException`s, 7 error states |

`Util/GzipStreamWrapper.php` is not ported: it reads `.php.gz` maps, and
the port ships none.
