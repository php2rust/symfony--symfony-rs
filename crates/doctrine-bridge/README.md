# Symfony DoctrineBridge

Private workspace crate: a port of `symfony/doctrine-bridge` v8.1.9
(`1ada49a9`), grown one part at a time. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

The bridge runs on php2rust's Doctrine ports
([php2rust/doctrine--orm-rs](https://github.com/php2rust/doctrine--orm-rs)
and its dbal, persistence, collections and event-manager crates), at the
commits doctrine--orm-rs pins. The ORM's API is asynchronous; the bridge
runs it to completion where PHP's calls are synchronous (`run_now()`), as
the ORM's own synchronous persistence interfaces do.

| Contract | Source | Evidence |
|---|---|---|
| `IdReader`: single and composite ids, integer ids, ids through a single-field association, `getIdValue()` (`''` for `null`, upstream's `RuntimeException` for an object the manager does not hold); as a PHP object (`IdReaderObject`) | `Form/ChoiceList/IdReader.php` | DoctrineChoiceLoaderTest |
| `DoctrineChoiceLoader`: choices from the object loader or the repository's `findAll()`, values and choices for ids through the id reader (a value callable bound to the id reader is known as `$idReader->getIdValue(...)`: `Callable::bound()`), upstream's `LogicException` and `InvalidArgumentException` | `Form/ChoiceList/DoctrineChoiceLoader.php`, `Form/ChoiceList/EntityLoaderInterface.php` | DoctrineChoiceLoaderTest 14 of 14 |
| `ORMQueryBuilderLoader`: `getEntities()`, `getEntitiesByIds()` (an `IN` clause with integer or string array parameters; non-integer and empty values filtered out; a limit or an offset filters in PHP). A `QueryBuilder` is not `Send`, so the loader keeps what makes it (`MakeQueryBuilder`) | `Form/ChoiceList/ORMQueryBuilderLoader.php` | ORMQueryBuilderLoaderTest 5 of 7 (the 2 uid tests need symfony/uid) |
| `CollectionToArrayTransformer` (the ORM's collections and other `ReadableCollection` objects) and `MergeDoctrineCollectionListener` (`clear()` when all items were removed; priority 5 on `SUBMIT`) | `Form/DataTransformer/CollectionToArrayTransformer.php`, `Form/EventListener/MergeDoctrineCollectionListener.php` | CollectionToArrayTransformerTest 8 of 8, MergeDoctrineCollectionListenerTest 2 of 2 |
| `DoctrineType` (over `DoctrineTypeLoader`: `getLoader()` and `getQueryBuilderPartsForCachingHash()`) and `EntityType`: the `em`, `class`, `query_builder` (a `QueryBuilderObject` or a callable that gets an `EntityRepositoryObject`), `choice_loader`, `choice_label`, `choice_name`, `choice_value`, `id_reader` and `uid_format` options, cached id readers and entity loaders; `DoctrineOrmExtension`; the option values `ObjectManagerObject` (one object per manager), `QueryBuilderObject`, `EntityRepositoryObject` | `Form/Type/DoctrineType.php`, `Form/Type/EntityType.php`, `Form/DoctrineOrmExtension.php` | EntityTypeTest 12 of 92 (`tests/form/types/entity_type_test.rs`) |
| `DoctrineOrmTypeGuesser`: type, required, max length and pattern guesses from the ORM's class metadata (`GuessedMetadata`) | `Form/DoctrineOrmTypeGuesser.php` | DoctrineOrmTypeGuesserTest 7 of 7 |
| `ContainerAwareEventManager`: listeners as service ids, loaded from a `ListenerLocator` when an event needs them (in order; a listener service may add listeners while it is built), removal by service id or by object, `__invoke` for an event the listener has no method for, upstream's `InvalidArgumentException` for a Doctrine subscriber; the `try_*` methods return what upstream throws, the `doctrine/event-manager` traits give no listeners on an error | `ContainerAwareEventManager.php` | ContainerAwareEventManagerTest 13 of 13 |
| `ManagerRegistry`: services from a `ManagerContainer`; `resetService()` resets a built manager through the container (no PHP lazy objects) | `ManagerRegistry.php` | none (ManagerRegistryTest needs PHP lazy objects) |
| Compiler passes: `RegisterEventListenersAndSubscribersPass` (listeners by priority, a service locator per connection, `addEventListener` calls for other event managers), `RegisterMappingsPass` (without the deprecated alias map), `RegisterUidTypePass`, `RegisterDatePointTypePass` (`class_exists()` = the container's class registry), `DoctrineValidationPass` | `DependencyInjection/CompilerPass/*.php` | RegisterEventListenersAndSubscribersPassTest 5 of 5, RegisterMappingsPassTest 1 of 1, RegisterUidTypePassTest 2 of 2, RegisterDatePointTypePassTest 1 of 1 |
| `DoctrineExtractor` (property-info list, type and access extractor) over the ORM's class metadata | `PropertyInfo/DoctrineExtractor.php` | none yet (DoctrineExtractorTest pending: its fixtures are not recorded); the UX live-component test kernel (symfony--ux-rs) |
| `DoctrineLoader` (validator auto-mapping: `Length` from a column's length, `Valid` for embedded classes) and `DoctrineInitializer` (initializes a proxy before validation) | `Validator/DoctrineLoader.php`, `Validator/DoctrineInitializer.php` | none yet (DoctrineLoaderTest pending: it needs `UniqueEntity` and recorded validator attributes); the UX test kernel |
| `MapEntity` and `EntityValueResolver`: the entity of a controller argument by id, by mapped route attributes or by an expression (an `ExpressionEvaluator` function) | `Attribute/MapEntity.php`, `ArgumentResolver/EntityValueResolver.php`, `ArgumentResolver/EntityValueResolverTrait.php` | none yet (EntityValueResolverTest pending: its mocks of `ObjectManager` and `ObjectRepository`); the UX test kernel |
| `ManagerRegistryObject`: a manager registry as the PHP object other packages' services get (`getManagerForClass()` and the owner's methods) | none | the UX test kernel; Foundry's ORM strategy (zenstruck--foundry-rs) |
| `entity_property_writer`: the property accessor writes an entity's public properties through the ORM's `EntityObject`, with PHP's typed-property coercion and `TypeError` (from the class table's declaration), which the accessor turns into an `InvalidTypeException` | none | `tests/entity_property_writer_test.rs` |
| `AbstractUidType`, `UuidType` and `UlidType`: the `uuid` and `ulid` DBAL types (a native GUID column, or `BINARY(16)`/`BLOB` with `toBinary()`), over symfony-uid's `UidValue`; `types::register_classes` gives the container their constructors (a DBAL `TypeObject`) | `Types/AbstractUidType.php`, `Types/UuidType.php`, `Types/UlidType.php` | UuidTypeTest 14 of 14, UlidTypeTest 13 of 13 |
| `test::recorded_classes`: declares recorded entity classes (the reflection a recorder writes in the format of doctrine--orm-rs's model recorder, with the class's `file` when the attribute driver must find it in a directory) in persistence's class registry and the ORM's attribute registry | none | the tests' fixtures (`tests/data/fixtures.json`, `scripts/record.sh doctrine-bridge-fixtures`) |

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `uid_format` option | symfony/uid's formats | A format other than `null` throws PHP's `Class "Symfony\Component\Uid\Uuid" not found` | Not ported yet |
| `DatePointType`, `DayPointType`, `TimePointType` | DBAL date types that give a `DatePoint` | Not ported | symfony-clock's `DatePoint` has no PHP object form that the DBAL port's date types read |
| `query_builder` callables | Any method chain on the repository's `QueryBuilder` | The callable gets an `EntityRepositoryObject` whose `createQueryBuilder()` answers; Rust code makes other builders with `QueryBuilderObject::value()` | The ORM's `QueryBuilder` is not a PHP object here |
| Resetting a manager | Lazy ghosts and proxies keep the manager's identity | The container builds a new manager for the next `get()` | Rust has no PHP lazy objects |
| `RegisterMappingsPass` alias map | Deprecated `$configurationPattern`, `$registerAliasMethodName`, `$aliasMap` | Not ported | Deprecated since 8.1; no ported caller passes them |
| `DoctrineLoader` and `UniqueEntity` | Adds `UniqueEntity` for an auto-mapped unique field and sets the max length of an existing `Length` | Refused with an error when needed | `UniqueEntity` is not ported; shared constraints are immutable |
| `EntityValueResolver` expressions | ExpressionLanguage | An `ExpressionEvaluator` function | symfony/expression-language is not ported |
| Value callables bound to an id reader | `[$idReader, 'getIdValue']` arrays and `$idReader->getIdValue(...)` | Only closures made with `Callable::bound()` | Callables are Rust closures |
