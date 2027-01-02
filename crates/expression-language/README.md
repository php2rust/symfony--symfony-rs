<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony ExpressionLanguage

Private workspace crate: a port of `symfony/expression-language` v8.2.3
(`284396b6`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. No PHP source code is used: the PHP operators
and built-ins in `src/php.rs` are written from PHP's documented and
recorded behaviour, on `php-value` and `php-pcre`. Unofficial, not
affiliated with or endorsed by Symfony or PHP.

```rust
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_expression_language::ExpressionLanguage;

let language = ExpressionLanguage::new();
let mut values = PhpArray::new();
values.insert("price", Value::Int(40));
let label = language.evaluate("price * 2 > 50 ? 'high' : 'low'", &values).unwrap();
assert_eq!(label, Value::from("high"));

let names = PhpArray::list([Value::from("price")]);
assert_eq!(language.compile("price * 2", &names).unwrap(), "($price * 2)");
```

| Contract | Source | Evidence |
|---|---|---|
| Tokens (names, numbers with `_` and exponents, quoted strings with `stripcslashes()`, operators, punctuation, comments), bracket checks, upstream's operator regex | `Lexer.php`, `Token.php`, `TokenStream.php`, `Resources/bin/generate_operator_regex.php` | LexerTest (10); 87 recorded tokenizations |
| Precedence and associativity, unary and binary operators, ternaries, `?:`, `??`, `?.`, arrays and hashes, attribute and method access, names and functions with the `IGNORE_UNKNOWN_*` flags, "Did you mean" proposals, nesting depth limit, `lint()` | `Parser.php`, `SyntaxError.php` | ParserTest (13); 359 recorded expressions (parse tree) |
| Node trees: `__toString()`, `dump()`, `compile()` to PHP source byte for byte (upstream's `matches` closure included), `evaluate()` | `Node/*.php`, `Compiler.php` | The 11 node test classes; 359 expressions (dump, compiled source, result); 91 compiled sources that upstream's tests `eval()` |
| PHP 8.4 semantics of every operator: arithmetic and its `TypeError`s, `**`, `%`, bitwise operators on ints and strings, comparisons (`zend_compare`: numeric strings, objects, enum cases, NAN), `==` / `===`, `in`, `contains`, `starts with`, `ends with`, `~`, `..` (`range()`), `matches` (`preg_match()`) | `Node/BinaryNode.php`, `Node/UnaryNode.php` | BinaryNodeTest; 69,024 binary and 240 unary operations on 48 operands, 576 ranges, 450 `matches` calls recorded from PHP 8.4.27 |
| Functions: `register()`, `addFunction()`, providers, `ExpressionFunction::fromPhp()` with its messages, built-in `constant()`, `min()`, `max()`, `count()` and `enum()` (the built-in `constant()` and `enum()` are deprecated); no registration after the parser exists | `ExpressionFunction.php`, `ExpressionFunctionProviderInterface.php`, `ExpressionLanguage.php` | ExpressionFunctionTest (2), ExpressionLanguageTest (54) |
| `ConstantFunctionProvider`: `constant()` and `enum()` for a list of allowed constants, evaluated and compiled | `ConstantFunctionProvider.php` | ConstantFunctionProviderTest (8); 27 calls and 8 expressions recorded from PHP 8.4.27 (tests/data/constants.json) |
| `SerializedParsedExpression`: `getNodes()` rebuilds the nodes from PHP's `serialize()` form; PHP's return type `TypeError` for other forms | `SerializedParsedExpression.php` | 28 node trees and 5 other forms recorded from PHP 8.4 (tests/data/serialized.json) |
| The parse cache: the PSR-6 key (`asort()` of the names, `rawurlencode()`, flags), one parse per key, the last 1024 parsed expressions kept in memory, parsed expressions passed through | `ExpressionLanguage.php`, `Expression.php`, `ParsedExpression.php` | testCachedParse, testKeepsTheLastUsedParsedExpressionsInMemory, testCachingWithDifferentNamesOrder |

Vectors: `scripts/record.sh expression-language` runs
`oracle/recorders/expression_language.php` on PHP 8.4.27 and writes
`tests/data/php.json`; `tests/php.rs` replays it. The tests that `eval()`
compiled PHP compare our source with the source PHP ran, and PHP's
result with the upstream assertion.

Parity: 119 of 124 upstream tests ported. The 5 `testSerialization`
tests are `n/a`: they test PHP's `serialize()` of objects.

## Differences

- `CompiledExpressionLanguage` is not ported yet (its tests are `pending`). It writes the compiled
  expressions to a PHP file and runs that file; Rust cannot run it. The
  parser gives the variables of an expression
  (`Parser::parse_with_variables()`), and `compile()` gives its PHP source.
- `ConstantFunctionProvider::new()` takes the constants registry too. It
  knows as class names the enums of the registry, the interfaces of PHP's
  core, and the classes with a defined `X::class` constant.

- PHP's warnings ("A non-numeric value", "Undefined array key",
  "Attempt to read property") are not reported. The result is the value
  PHP goes on with.
- `range()` builds at most `php::MAX_RANGE` (2^20) elements. Above that
  it fails with `Class::Unsupported`. PHP builds up to its memory limit.
- `matches` compiles patterns with php-pcre (fancy-regex). A pattern
  that PHP rejects is rejected with the same `SyntaxError`, but the
  reason after "is not valid: " is php-pcre's text (39 of the 450
  recorded calls). A PCRE feature that php-pcre does not translate
  fails with `Class::Unsupported`. Under a `pcre.backtrack_limit` below
  the default, a search fails with the same `RuntimeException`, but its
  reason after "failed: " is php-pcre's text.
- `TypeError` and `ArgumentCountError` messages stop where PHP adds
  ", called in FILE on line N" or "in FILE on line N".
- Objects: methods can be called on `MethodObject`s, closures'
  `__invoke` and the methods a php-value object lists in
  `PhpObject::methods()`. Array access works on `ArrayObject` and on
  objects with `PhpObject::offset_get()` (`\ArrayAccess`).
  Other objects have properties only. A property that code outside the
  class cannot read comes from the object's `__get()`; without it the
  value is null, where PHP throws an `Error`.
- `constant()` and `enum()` read a `php2rs_compatibility_tools::value::constants::Registry`.
  `ExpressionLanguage::new()` has PHP's core constants. `PHP_VERSION` is
  not one of them; `with_constants()` takes a registry with the
  application's constants and enums. A class constant of a class that is
  not a registered enum fails with `Class "X" not found`.
- `SerializedParsedExpression::nodes()` rebuilds the node enum from
  PHP's `serialize()` form (tests/data/serialized.json). Upstream
  unserializes any class; here only the node classes and `stdClass` are
  built, and a node whose properties do not fit its class gives a
  `LogicException` (PHP builds it and fails later).

## Rust shape

- The node classes are one closed `Node` enum. `GetAttrNode` keeps its
  mutable flag in an atomic, so `evaluate()` takes `&self`.
- Exceptions are one `Error` with a `Class` (`SyntaxError`, an
  `Exception` of the component, `TypeError`, ...) and the message bytes;
  `Class::is_a()` follows PHP's class hierarchy.
- The PSR-6 pool is the `CacheItemPool` trait. The default `ArrayCache`
  returns copies, as `ArrayAdapter` stores serialized values.
- PHP functions that `fromPhp()` can find are a `PhpFunctions` table;
  `PhpFunctions::define()` adds a user function.
- `compile()` returns `PhpString` (bytes), as PHP strings are.
- The parser and the node walks recurse, as upstream's do, up to the
  256 nesting levels that the parser accepts. A debug build can need
  more than 1 MiB of stack for an expression near that limit (Windows
  gives 1 MiB to the main thread). Parse such expressions on a thread
  with a larger stack (`std::thread::Builder::stack_size`).
  `testDeeplyNestedExpressionIsRejected` runs on a 16 MiB thread.
