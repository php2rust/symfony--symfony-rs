# Symfony Form

Private workspace crate: a port of `symfony/form` v8.1.9 (`999df9a8`),
as installed by symfony/demo. It holds the exception classes, the data
transformer interface and the transformers that need no intl, the
`Util` classes, and the choice lists with their loaders, views,
factories and cacheable options. MIT; Symfony source and tests copyright Fabien Potencier.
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
| `ArrayChoiceList` (values from a callable, from the choices' string forms when they are distinct scalars, or incrementing integers; groups as nested arrays), `LazyChoiceList`, `ChoiceListInterface` | `ChoiceList/ArrayChoiceList.php`, `ChoiceList/LazyChoiceList.php`, `ChoiceList/ChoiceListInterface.php` | ArrayChoiceListTest (26), LazyChoiceListTest (7) |
| Choice loaders: `AbstractChoiceLoader` (as a trait), `CallbackChoiceLoader`, `FilterChoiceLoaderDecorator`, `IntlCallbackChoiceLoader`, `LazyChoiceLoader` | `ChoiceList/Loader/*.php` | CallbackChoiceLoaderTest (5), FilterChoiceLoaderDecoratorTest (5), IntlCallbackChoiceLoaderTest (5), LazyChoiceLoaderTest (4) |
| `PropertyAccessDecorator`: options given as property paths (strings or `PropertyPath` objects) read with symfony-property-access; unreadable preferred-choice and group paths are not preferred and not grouped | `ChoiceList/Factory/PropertyAccessDecorator.php` | PropertyAccessDecoratorTest (21) |
| `DefaultChoiceListFactory` (lists from choices or a loader, with a filter; views with preferred choices in their order, labels (strings, `false` or translatables), indices, groups from the structure or a callable, attributes and label translation parameters); `ChoiceView`, `ChoiceGroupView`, `ChoiceListView` as PHP objects | `ChoiceList/Factory/DefaultChoiceListFactory.php`, `ChoiceList/Factory/ChoiceListFactoryInterface.php`, `ChoiceList/View/*.php` | DefaultChoiceListFactoryTest (54) |
| `CachingFactoryDecorator` (lists and views cached by `generateHash()`: SHA-256 of `serialize()` with objects as their ids; a view is a shared `ChoiceListViewRef`, so two results can be the same object), the `Cache/*` options (`AbstractStaticOption`'s static store, keyed by the form type's address; `reset()`), the `ChoiceList` facade | `ChoiceList/Factory/CachingFactoryDecorator.php`, `ChoiceList/Factory/Cache/*.php`, `ChoiceList/ChoiceList.php` | CachingFactoryDecoratorTest (27; the 14 tests that create `new FormType()` wait for FormType, as does Cache/ChoiceLoaderTest) |

A PHP `callable` is a `Callable`: a closure object (a PHP value) that
returns a value or throws. The factories take their `callable` and `mixed`
arguments as PHP values, as the choice type passes its options; only
closures and `__invoke()` objects are callable (not function names or
`[$object, 'method']` arrays). The `createView()` sort of the preferred views is a stable
insertion sort: the same as PHP's when the preferred keys are ordered.
