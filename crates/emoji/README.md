# Symfony Emoji

Private workspace crate: a port of `symfony/emoji` v8.1.0 (`a9dad533`).
MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or
PHP.

```rust
use symfony_emoji::EmojiTransliterator;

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
| `transliterate()` of a whole string: the quick check, then `strtr()` (longest key first) | `EmojiTransliterator.php` | EmojiTransliteratorTest; `tests/oracle.rs`: 180 calls on 12 maps |
| `transliterate($string, $start, $end)` on UTF-16 offsets: the slice ICU's `[:any:]* > <cookie>` rule finds, an empty slice left alone, ext-intl's `ValueError`s and errors (not UTF-8, offsets past the end, a slice that splits a surrogate pair), `getErrorCode()` and `getErrorMessage()` | `EmojiTransliterator.php`, ext-intl `Transliterator` | EmojiTransliteratorTest; `tests/oracle.rs`: 480 slices, 6 `IntlException`s, 7 error states |

Known difference: ICU 72 never returns from `transliterate()` when `$end`
(and for some strings `$start`) falls inside a surrogate pair (18 of the
recorded slices). The port gives the `Error converting value to UTF-8`
error of the other slices that split a pair there.

`Util/GzipStreamWrapper.php` is not ported: it reads `.php.gz` maps, and
the port ships none.
