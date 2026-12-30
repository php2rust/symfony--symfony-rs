<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# PHP classes

Private workspace crate (`php2rs-class-runtime`): a small PHP class runtime
for the ports that work on objects of user classes. It ports no PHP file.
symfony/object-mapper (`symfony_object_mapper::php`, which re-exports it)
and symfony/json-streamer use it. MIT. Unofficial, not affiliated with or
endorsed by Symfony or PHP.

PHP creates an object of any declared class; Rust needs the code of the
class. A program declares the classes it works with: their description as
PHP reflects it (`php2rs_compatibility_tools::value::reflection::ClassInfo`), their attributes and
the bodies of their methods (plain statements or Rust functions).

```rust
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_class_runtime::{UserClass, declare, new_instance_without_constructor};

let mut info = ClassInfo::new("App\\Dummy");
info.properties.push(PropertyInfo::new("id"));
declare(UserClass::new(info));
let object = new_instance_without_constructor("App\\Dummy").unwrap();
assert_eq!("App\\Dummy", object.class());
```

| Contract | Source | Evidence |
|---|---|---|
| Declared classes: `class_exists()`, `is_a()`, `newInstanceWithoutConstructor()`, `new $class(...)` with promoted constructor parameters, plain method bodies and Rust bodies, property hooks | PHP's object model (no PHP file) | symfony/object-mapper's ObjectMapperTest, symfony/json-streamer's tests |
| Lazy ghosts and proxies (`newLazyGhost()`, `newLazyProxy()`, `initializeLazyObject()`, `isUninitializedLazyObject()`; the initializer runs at the first property access, which throws what it threw) | PHP 8.4's `ReflectionClass` | ObjectMapperTest, json-streamer's LazyInstantiatorTest |
| Callables: closures, invokable objects, function names, `Class::method`, `[$objectOrClass, 'method']`; registered functions | PHP's callables | ObjectMapperTest, json-streamer's tests |
