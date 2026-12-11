# Symfony Form

Private workspace crate: a port of `symfony/form` v8.1.9 (`999df9a8`),
as installed by symfony/demo. It holds the exception classes, the data
transformer interface and the transformers that need no intl, the
`Util` classes, the choice lists with their loaders, views,
factories and cacheable options, and the core: `Form`, `FormBuilder`,
`FormConfigBuilder`, `FormFactory`, `FormRegistry`, `ResolvedFormType`,
`FormView`, `FormError`, the form events and the data mapper; the
extensions with type guessing, `FormFactoryBuilder`, `Forms`, and the
core types `FormType`, `TextType`, `TextareaType`, `PasswordType`, `RangeType`, `ButtonType`, `SubmitType`, `ResetType` and `CollectionType`. MIT; Symfony source and tests copyright Fabien Potencier.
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
| `CachingFactoryDecorator` (lists and views cached by `generateHash()`: SHA-256 of `serialize()` with objects as their ids; a view is a shared `ChoiceListViewRef`, so two results can be the same object), the `Cache/*` options (`AbstractStaticOption`'s static store, keyed by the form type's address; `reset()`), the `ChoiceList` facade | `ChoiceList/Factory/CachingFactoryDecorator.php`, `ChoiceList/Factory/Cache/*.php`, `ChoiceList/ChoiceList.php` | CachingFactoryDecoratorTest (41), Cache/ChoiceLoaderTest (1) |
| `Form` (data in model, norm and view formats through the transformers; submission with `clear_missing`, empty data, transformation failures, extra data; children added, removed and submitted as an `OrderedHashMap` iterates them; inherited data; errors as a `FormErrorIterator`; `createView()`; `ArrayAccess`, `clone`), `FormConfigBuilder` (locked copies), `FormBuilder` (lazy children), `FormError`, `FormErrorIterator`, `FormView`, `FormEvent`/`FormEvents` on symfony-event-dispatcher | `Form.php`, `FormBuilder.php`, `FormConfigBuilder.php`, `FormError.php`, `FormErrorIterator.php`, `FormView.php`, `FormEvent.php`, `FormEvents.php`, `Event/*.php` | SimpleFormTest (81), CompoundFormTest (43; tests with `FileType`, `DateType`, buttons or `HttpFoundationRequestHandler` wait for them), FormConfigTest (8), FormBuilderTest (12; the button tests and the two fluent-interface tests wait) |
| `DataMapper` with `ChainAccessor`, `CallbackAccessor` (`getter`/`setter` options) and `PropertyPathAccessor` (symfony-property-access; equal `DateTimeInterface` values kept) | `Extension/Core/DataMapper/DataMapper.php`, `Extension/Core/DataAccessor/*.php` | DataMapperTest (19) |
| `FormRegistry` (types registered by class name with a constructor, as PHP's `new $name()`), `FormFactory`, `ResolvedFormType` (options resolved by the parent's resolver, the type's and the extensions'), `ResolvedFormTypeFactory`; `NativeRequestHandler` only for `isFileUpload()` | `FormRegistry.php`, `FormFactory.php`, `ResolvedFormType.php`, `ResolvedFormTypeFactory.php`, `NativeRequestHandler.php` | ResolvedFormTypeTest (11), FormRegistryTest (15), FormFactoryTest (15; three tests wait for `ChoiceType` and `NumberType`) |
| `AbstractExtension` (the `load*()` methods as `ExtensionLoader`), `PreloadedExtension`, `FormTypeGuesserChain`, `Guess`/`TypeGuess`/`ValueGuess`, `FormFactoryBuilder`, `Forms`; `CoreExtension` (the ported types and `TransformationFailureExtension`); `FormType` (`BaseType`), `TextType`, `PasswordType`, `RangeType`; `TrimListener`, `TransformationFailureListener` | `AbstractExtension.php`, `PreloadedExtension.php`, `FormTypeGuesserChain.php`, `Guess/*.php`, `FormFactoryBuilder.php`, `Forms.php`, `Extension/Core/CoreExtension.php`, `Extension/Core/Type/{BaseType,FormType,TextType,PasswordType,RangeType,TransformationFailureExtension}.php`, `Extension/Core/EventListener/{TrimListener,TransformationFailureListener}.php` | GuessTest (2), AbstractExtensionTest (2), FormFactoryBuilderTest (2), FormTypeTest (79; two tests wait for `FileType` and for `CurrencyType` with the validator extension), TextTypeTest (22), PasswordTypeTest (24) |
| `Button`, `SubmitButton` (clicked when submitted with a value other than `null`; not submitted when disabled), `ButtonBuilder`, `SubmitButtonBuilder` (the methods buttons do not support throw `BadMethodCallException`); `ButtonType`, `SubmitType`, `ResetType`; `ResolvedFormType::newBuilder()` gives a button builder to a button type. The config getters a button throws in (`getEventDispatcher()`, `getAction()`, `getMethod()`, `getRequestHandler()`, `getIsEmptyCallback()`) and `addError()` return `Result` | `Button.php`, `SubmitButton.php`, `ButtonBuilder.php`, `SubmitButtonBuilder.php`, `Extension/Core/Type/{ButtonType,SubmitType,ResetType}.php` | ButtonTest (2), ButtonBuilderTest (3), ButtonTypeTest (25), SubmitTypeTest (32), CompoundFormTest button tests (5), FormBuilderTest button tests (2) |
| `CollectionType` (entries of one type; the prototype form is a config attribute and its view a strong `prototype` variable, so `FormView::set_view_var()`), `ResizeFormListener` (`delete_empty` as `DeleteEmpty`: a bool or a `Callable`; array data or `Traversable`+`ArrayAccess` objects), `TextareaType` | `Extension/Core/Type/{CollectionType,TextareaType}.php`, `Extension/Core/EventListener/ResizeFormListener.php` | ResizeFormListenerTest (18; the Doctrine `ArrayCollection` test waits for doctrine/collections), CollectionTypeTest (44; 8 tests wait for `FileType`, 1 for `ChoiceType`), TextareaTypeTest (29) |

A PHP `callable` is a `Callable`: a closure object (a PHP value) that
returns a value or throws. The factories take their `callable` and `mixed`
arguments as PHP values, as the choice type passes its options; only
closures and `__invoke()` objects are callable (not function names or
`[$object, 'method']` arrays). The `createView()` sort of the preferred views is a stable
insertion sort: the same as PHP's when the preferred keys are ordered.
