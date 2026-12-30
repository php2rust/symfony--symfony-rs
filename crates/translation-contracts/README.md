<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Translation Contracts

A port of `symfony/translation-contracts` v3.8.1
(`0a3ae917`): the translator interfaces and `TranslatorTrait`, the
translator that replaces parameters and chooses a plural form. It is
symfony/validator's default translator. MIT; Symfony source and tests
copyright Fabien Potencier; the plural rules come from the Zend Framework
(new BSD), as upstream says. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

| Contract | Source | Evidence |
|---|---|---|
| `TranslatorInterface`, `LocaleAwareInterface`, `TranslatableInterface` (traits) | `TranslatorInterface.php`, `LocaleAwareInterface.php`, `TranslatableInterface.php` | used by symfony-validator |
| `TranslatorTrait`: `strtr()` of the parameters; with a numeric `%count%`, explicit sets (`{0,1}`), intervals (`]1,Inf]`), `||` escapes, named rules (`one: ...`) and the plural rules of the locale (`\Locale::getDefault()` when none is set); upstream's message for a missing plural form | `TranslatorTrait.php` | `Test/TranslatorTest.php`: all 12 tests (data rows included) |

Known differences:

- `trans()` returns a `Result`: a parameter that cannot be converted to a
  string throws, as in PHP.
- A missing plural form throws symfony/translation's
  `InvalidArgumentException` (the class an application with
  symfony/translation installed gets).
- Parameters that are `TranslatableInterface` objects are not translated
  first (PHP values carry no Rust trait); upstream's test of that case needs
  symfony/translation's `TranslatableMessage` and is skipped there without
  it.
