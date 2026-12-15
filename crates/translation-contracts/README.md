# Symfony Translation Contracts

Private workspace crate: a port of `symfony/translation-contracts` v3.7.1
(`ccb206b9`). MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony.

| Contract | Source | Evidence |
|---|---|---|
| `TranslatorInterface` (`trans(?id, parameters, ?domain, ?locale)`, `getLocale()`), `LocaleAwareInterface`, `TranslatableInterface` (`trans(translator, ?locale)`); a translatable carried as a PHP object (`TranslatableObject`, `instanceof TranslatableInterface`) | `TranslatorInterface.php`, `LocaleAwareInterface.php`, `TranslatableInterface.php` | symfony-translation's Translator, TranslatableMessage and IdentityTranslator tests |
| `TranslatorTrait`: empty ids, translatable parameters translated first, `strtr()` without a numeric `%count%`, `\|\|` escapes, explicit `{a,b}` sets and `[a,b[` intervals (`-Inf`, `+Inf`), named and indexed standard rules, the one-rule fallback, the `InvalidArgumentException` message, `getLocale()` falling back to `Locale::getDefault()`, the plural rule table | `TranslatorTrait.php` | `Test/TranslatorTest.php` (12 of 12) against the trait alone; IdentityTranslatorTest in symfony-translation |
| The test case upstream ships for translators, as functions a translator's tests call | `Test/TranslatorTest.php` | used by both test suites |

The plural message regexps are upstream's, run by php-pcre. What a
translator throws is a `php_value::Thrown`; the trait throws
`Symfony\Component\Translation\Exception\InvalidArgumentException`, the
class upstream picks when symfony/translation is installed.
