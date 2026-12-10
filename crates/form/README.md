# Symfony Form

Private workspace crate: a port of `symfony/form` v8.1.9 (`999df9a8`),
as installed by symfony/demo. It holds the exception classes, the data
transformer interface and the transformers that need no intl, and the
`Util` classes. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use php_value::Value;
use symfony_form::DataTransformerInterface;
use symfony_form::extension::core::data_transformer::BooleanToStringTransformer;

let transformer = BooleanToStringTransformer::new("1").unwrap();
assert_eq!(Value::from("1"), transformer.transform(&Value::Bool(true)).unwrap());
```

| Contract | Source | Evidence |
|---|---|---|
| The exception classes as one `Error` with a `Class` (`instanceof` over each class's parents; a `TransformationFailedException`'s invalid message and parameters) | `Exception/*.php` | the tests below |
| `DataTransformerInterface`, `CallbackTransformer` (closures), `ReversedTransformer` | `DataTransformerInterface.php`, `CallbackTransformer.php`, `ReversedTransformer.php` | CallbackTransformerTest (1) |
| `DataTransformerChain`, `ArrayToPartsTransformer`, `BooleanToStringTransformer`, `StringToFloatTransformer` (`number_format()` with PHP's `round()`), `ValueToDuplicatesTransformer` | `Extension/Core/DataTransformer/*.php` | DataTransformerChainTest (2), ArrayToPartsTransformerTest (8), BooleanToStringTransformerTest (8), StringToFloatTransformerTest (5), ValueToDuplicatesTransformerTest (10) |
| `OrderedHashMap` and its iterator (insertion order, string keys, iterators that survive inserts and deletes; shared state as PHP's references) | `Util/OrderedHashMap.php`, `Util/OrderedHashMapIterator.php` | OrderedHashMapTest (28) |
| `ServerParams` (`post_max_size` as PHP's default `8M` unless the program gives one; the request's or `$_SERVER`'s `CONTENT_LENGTH`), `StringUtil`, `FormUtil` | `Util/ServerParams.php`, `Util/StringUtil.php`, `Util/FormUtil.php` | ServerParamsTest (3), StringUtilTest (4) |
