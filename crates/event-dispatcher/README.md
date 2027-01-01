<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony EventDispatcher

Private workspace crate: a port of `symfony/event-dispatcher` v8.2.1
(`9ccf0f47`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

```rust
use std::sync::Arc;
use php2rs_rustfony_event_dispatcher::*;

let dispatcher = EventDispatcher::new();
dispatcher.add_listener("kernel.request", Listener::closure(|event, name, _| {
    if let Some(event) = event.downcast_mut::<Event>() {
        event.stop_propagation();
    }
    assert_eq!(name, "kernel.request");
    Ok(())
}), 10).unwrap();
let mut event = Event::new();
dispatcher.dispatch(&mut event, Some("kernel.request")).unwrap();
assert!(event.is_propagation_stopped());
```

| Contract | Source | Evidence |
|---|---|---|
| Priority order (higher first), ties in registration order; `dispatch()` stops before the next listener once propagation is stopped | `EventDispatcher.php` | EventDispatcherTest (42), run on the base class and on a subclass (ChildEventDispatcherTest, 42) |
| Listener forms: closures, `[$object, 'method']`, invokable objects, lazy `[$factory, 'method']` / `[$factory]` resolved once and in place | `EventDispatcher.php` | Lazy-listener upstream tests |
| `===` and closure `==` when finding a listener: `$o->m(...)`, `$o(...)` and `$o->__invoke(...)` are equal, method names case-insensitive; anonymous closures equal only themselves | `EventDispatcher.php`, PHP 8.4 | `testNamedClosures`; oracle vectors |
| `removeListener()` removes every match at every priority; `getListenerPriority()` returns the first match in bucket order, which is insertion order until a sort | `EventDispatcher.php` | Oracle vectors |
| `getListeners()` lists events in the order they were first sorted; empty events are left out | `EventDispatcher.php` | Upstream tests; oracle vectors |
| A dispatch calls the listeners of its start: one added meanwhile runs next time, one removed meanwhile still runs | `EventDispatcher.php` | Oracle vectors |
| The base class resolves lazy listeners on first call; a subclass resolves them when sorting | `EventDispatcher.php` (`$optimized`) | `testDispatchLazyListener` on both |
| Default event name is the event's PHP class; non-stoppable events reach every listener; a listener's exception ends the dispatch and is returned | `EventDispatcher.php`, PSR-14 | Oracle vectors |
| Subscribers: `'m'`, `['m', $priority]`, `[['m1', $p], ['m2']]` | `EventDispatcher.php`, `EventSubscriberInterface.php` | Subscriber upstream tests |
| `CompiledEventDispatcher`: listeners a container describes at compile time (`ListenerMap::from_services()`), or compiled into a `ListenerMap` by a program without a container, dispatch as `EventDispatcher` with the same `addListener()` calls does; anything but `dispatch()` and `hasListeners()` thaws it into a plain dispatcher (shared slots, buckets of dispatched events sorted), and the four methods that change its listeners trigger the 8.2 deprecation; `ListenerPipeline` lets generated code run the listeners itself | `CompiledEventDispatcher.php` | CompiledEventDispatcherTest (11); `tests/compiled_event_dispatcher.rs`: 20,000 generated scripts against the plain dispatcher; http-kernel's 1,500 recorded lifecycles in both modes |
| `ScopedEventDispatcher`: listeners with the lifetime of a scope next to those of a parent it does not change, merged by priority | `ScopedEventDispatcher.php` | ScopedEventDispatcherTest (53) |
| `ListenerIntrospectionInterface` reads the listeners of a dispatcher | event-dispatcher-contracts `ListenerIntrospectionInterface.php` | the dispatcher tests |
| Feature `dependency-injection`: `CompileListenersPass` moves the `addListener()` calls of a tagged dispatcher to a `CompiledEventDispatcher`; `before`/`after` of a listener order it | `DependencyInjection/CompileListenersPass.php` | CompileListenersPassTest (8), RegisterListenersPassTest (59) |
| `GenericEvent` subject, ordered arguments, `ArrayAccess`, iteration, `Argument "%s" not found.` | `GenericEvent.php` | GenericEventTest (13) |
| `ImmutableEventDispatcher` delegates reads and refuses changes with `Unmodifiable event dispatchers must not be modified.` | `ImmutableEventDispatcher.php` | ImmutableEventDispatcherTest (7) |
| Feature `debug`: `TraceableEventDispatcher` wraps each listener during a dispatch and unwraps it after; called / not-called listeners (counted, per request), orphaned events, reset (also mid-dispatch), nested and re-entrant dispatches, priorities while dispatching, `section` / `event_listener` Stopwatch events, PSR-3 debug messages | `Debug/TraceableEventDispatcher.php` | TraceableEventDispatcherTest (34) |
| Feature `debug`: `WrappedListener` names listeners (`Class::method`, `closure`, `Class::__invoke`, a DI-named lazy factory), records calls and stopped propagation, stops its Stopwatch event when the listener fails | `Debug/WrappedListener.php` | WrappedListenerTest (4) |
| Feature `dependency-injection`: `RegisterListenersPass` adds an `addListener()` call to the dispatcher's definition for each `kernel.event_listener` tag and each subscribed event of a `kernel.event_subscriber` service; event from the tag or from the method's first parameter type (named or union, `Event` and built-in types left out), method from the tag, from the event name (`on` + camel case) or `__invoke`, event aliases, the `dispatcher` attribute, hot-path and no-preload tags; upstream's messages for abstract services, missing classes, non-subscribers and missing methods | `DependencyInjection/RegisterListenersPass.php` | RegisterListenersPassTest (59 of 59; the two decorator tests through DependencyInjection's `ServicesBundle`, with `register_classes()`); 19 oracle cases |
| Feature `dependency-injection`: subscriber arrays as `EventDispatcher::addSubscriber()` reads them (`'m'`, `['m', $priority]`, `[['m1', $p], ['m2']]`, string listeners), the `int` priority coerced as PHP's coercive mode does or a `TypeError` | `DependencyInjection/RegisterListenersPass.php` (`ExtractingEventDispatcher`) | Oracle cases |
| Feature `dependency-injection`: `AddEventAliasesPass` merges the aliases (`array_merge`) and the hot-path / no-preload lists (`array_values(array_unique(array_merge()))`) into the container parameters | `DependencyInjection/AddEventAliasesPass.php` | RegisterListenersPassTest; oracle cases |
| Feature `dependency-injection`: `register_classes()` declares the dispatcher interfaces, `EventDispatcher`, `EventSubscriberInterface`, the two passes (constructors giving the pass, for `new $class()`) and `#[AsEventListener]` (constructor giving the attribute object) to a container's class registry, as the autoloader finds them | (autoloader) | The decorator tests |
| Feature `dependency-injection`: a container-built `EventDispatcher` (`EventDispatcherObject`): `addListener()` and `addSubscriber()` calls from the container (upstream's `TypeError`s), `[Closure, 'method']` listeners resolved lazily, `[service, 'method']` listeners on `CallableObject` services (whose other methods a crate may add with `with_methods()`), other listener services through a resolver a crate registers (`register_listener_resolver()`; http-kernel's makes the kernel service a listener), upstream's `Call to undefined method` for a service without that method; `full_dispatcher_of()` gives the dispatcher with its whole interface (listeners, `dispatch()`) to a ported service that takes one | `EventDispatcher.php`, `RegisterListenersPass.php` | FrameworkBundle `console_application_runs_list_on_a_booted_kernel` |
| Feature `dependency-injection`: code that works on PHP values calls `dispatch()` and `hasListeners()` of the dispatcher by name, with an event that is a PHP object (`ValueEvent`; it stops only if its class is a `StoppableEventInterface`); a listener service that is a PHP object with methods gets the event as a value and its name. For an event that is a Rust object, its crate gives the value with `register_event_converter()` | `EventDispatcher.php` | 7 recorded cases, `tests/objects_by_name.rs` |
| Feature `dependency-injection`: `#[AsEventListener]` built from its attribute arguments (positional or named, coerced), `get_object_vars()` as `to_vars()` | `Attribute/AsEventListener.php` | Tagged-listener tests |

Oracle vectors: `scripts/record.sh event-dispatcher` runs
`oracle/recorders/event_dispatcher_edges.php` on PHP 8.4.27 and writes
`tests/data/edges.txt`; the tests after the upstream ones in
`tests/event_dispatcher.rs` pin each line. `scripts/record.sh
event-dispatcher-di` runs `oracle/recorders/event_dispatcher_di.php` and
writes `tests/data/di_passes.json`, which
`tests/register_listeners_pass_vectors.rs` replays.

`scripts/record.sh objects-by-name` runs
`oracle/recorders/objects_by_name.php` and writes
`tests/data/objects_by_name.json`, which `tests/objects_by_name.rs`
replays.

## Rust shape

- Events implement `EventObject` (`class()`, and `is_propagation_stopped()`
  for PSR-14's `StoppableEventInterface`) and are passed as
  `&mut dyn EventObject`; listeners downcast them. PHP returns the event
  from `dispatch()`; here the caller keeps it.
- PHP objects in listeners implement `Callable`, which calls a method by
  name and returns `UndefinedMethod` (`Call to undefined method C::m()`)
  for one it lacks. Identity is the `Arc` allocation.
- A listener that is a PHP object does not get the dispatcher, PHP's third
  argument.
- PHP's `getListeners(?string)` is `get_listeners(name)` and
  `get_all_listeners()`. Mutators return `Result` because the immutable
  dispatcher throws from them. Priorities are `i64`, as PHP's `int`.
- A PHP subclass that overrides `callListeners()` is
  `EventDispatcher::with_call_listeners(impl CallListeners)`.
- `CompiledEventDispatcher<P: ListenerPipeline = ListenerMap>` is for a
  listener set known before the first request: build a `ListenerMap` with
  `add_listener`/`add_subscriber`, then share the dispatcher.
- The dispatcher is `Send + Sync`. No lock is held while a listener or a
  lazy factory runs, so either may call back into it, as in PHP. Two
  threads dispatching a lazy listener for the first time may both call its
  factory; factories must be idempotent (service getters are).

## Debug namespace (feature `debug`)

Symfony's Debug classes are dev-only, so they sit behind the `debug`
feature; without it the crate depends only on the contracts crate. With
it, `php2rs-rustfony-stopwatch` and `psr-log` come in.

- `TraceableEventDispatcher::new` returns an `Arc`: the wrappers refer
  back to it and pass it to the listeners they call.
- `RequestStack` is a one-method stand-in for HttpFoundation's (M2): it
  gives the current request's identity, which PHP takes from
  `spl_object_id()`.
- `DispatchHooks` is what a PHP subclass overrides (`beforeDispatch`,
  `afterDispatch`); `Options::disabled` is the `$disabled` closure.
- `getNotCalledListeners()` reads the inner dispatcher's listener table by
  reflection in PHP; here through
  `EventDispatcher::get_listeners_with_priority()`, so lazy listeners are
  described without being created.
- A lazy factory can carry DI's `#[\Closure(name: Foo::class)]` as
  `Factory::named`.
- `getInfo()`'s `stub` is the string `pretty()`: VarDumper's `ClassStub` is
  not ported. `__call()` proxying is not ported.

## DependencyInjection namespace (feature `dependency-injection`)

The passes work on symfony-dependency-injection's `ContainerBuilder`,
which runs no PHP: a class is its class metadata.

- A subscriber's static `getSubscribedEvents()` is the method's Rust
  implementation in the class metadata, else its recorded return value;
  a subscriber class with neither is refused with a `LogicException`.
- A `TypeError` for a priority that is not an `int` has PHP's message
  without the "called in" suffix.
- `setHotPathEvents()` and `setNoPreloadEvents()` take a `PhpArray` and
  trigger their 8.1 deprecations.

## Not ported yet
- `['Class', 'staticMethod']` callables (a function name is
  `Listener::function`).
