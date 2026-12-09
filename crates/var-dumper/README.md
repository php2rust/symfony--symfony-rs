# Symfony VarDumper

Private workspace crate: a port of the cloner of `symfony/var-dumper`
(the commit pinned in `parity/symfony/var-dumper.tsv`): `VarCloner`, the
`Data` it makes, the `Stub` model, `Caster` and the stub casters. It is
what `DataCollector::cloneVar()` in symfony-http-kernel uses. MIT;
Symfony source and tests copyright Fabien Potencier. Unofficial, not
affiliated with or endorsed by Symfony or PHP.

```rust
use php_value::{Key, PhpArray, Value};
use symfony_var_dumper::VarCloner;

let mut value = PhpArray::new();
value.insert("count", Value::Int(1));
let data = VarCloner::default().clone_var_filtered(&Value::Array(value), 0);
assert!(data.get(&Key::from("count")).identical(&Value::Int(1)));
assert_eq!(data.to_php_string().as_bytes(), b"array (count=1)");
```

| Contract | Source | Evidence |
|---|---|---|
| `VarCloner::cloneVar()`: the breadth-first queue of items and stubs, `setMaxItems()`, `setMaxString()`, `setMinDepth()`, casters by class, parent, interface and `*` (an exception from a caster becomes a `ThrowingCasterException` entry) | `Cloner/VarCloner.php`, `Cloner/AbstractCloner.php`, `Exception/ThrowingCasterException.php` | VarClonerTest 5 of 8 (3 n/a) |
| `Data`: `getType()`, `getValue()`, `seek()`, `__get()`, `ArrayAccess`, `count()`, iteration, `__toString()`, `with*()`, `dump()` through a `DumperInterface` | `Cloner/Data.php`, `Cloner/Cursor.php`, `Cloner/DumperInterface.php` | DataTest 4 of 5 (1 n/a) |
| `Caster::castObject()` (visibility prefixes, uninitialized and virtual properties, `__debugInfo()`), `filter()`, `castPhpIncompleteClass()` | `Caster/Caster.php` | CasterTest `testFilter` |
| `Stub` and the stubs casters return: `CutStub`, `CutArrayStub`, `ConstStub`, `ClassStub`, `LinkStub`, `EnumStub`, `ScalarStub`, `UninitializedStub`, `VirtualStub`; `StubCaster` | `Cloner/Stub.php`, `Caster/*Stub.php`, `Caster/StubCaster.php` | DataTest `testStub`, VarClonerTest |

## Rust shape

- A stub is a PHP object (`StubObject`): its `Stub` properties behind a
  lock and its class (`Kind`), shared by every copy of the value, as the
  cloner's queue and its object map share it.
- `Data` is a PHP object too (`Data::to_value()`), so collectors keep it
  in their `$data` and templates read it with `ArrayAccess`.
- Object handles are `spl_object_id()` numbers kept per live object
  (`cloner::var_cloner::object_id`).
- A class's file and line (the `file`/`line` attributes) come from
  `reflection::register_class`; Rust classes have no PHP file.

## Differences

- PHP references (`&$value`) do not exist in `php_value::Value`: no hard
  reference stubs.
- Not ported yet: the dumpers (`CliDumper`, `HtmlDumper`), the casters
  for dates, exceptions, reflection, SPL, resources and extensions,
  `ClassDumpStub` and `castClassDump()`, `ArgsStub`, `TraceStub`,
  `FrameStub`, `Stub::__serialize()`, `ClassStub::wrapCallable()` and the
  signature of a callable in a `ClassStub`.
