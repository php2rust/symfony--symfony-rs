<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Messenger

Private workspace crate: a port of `symfony/messenger` v8.2.2
(`992005f5`), in progress. MIT; Symfony source and tests copyright Fabien
Potencier. No PHP source code is used. Unofficial, not affiliated with or
endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::middleware::HandleMessageMiddleware;
use php2rs_rustfony_messenger::stamp::HandledStamp;
use php2rs_rustfony_messenger::{MessageBus, MessageBusInterface};

let locator = HandlersLocator::new(vec![(
    "stdClass".to_owned(),
    vec![HandlerDescriptor::closure(|_| Ok(Value::from("done")), PhpArray::new())],
)]);
let bus = MessageBus::new(vec![Arc::new(HandleMessageMiddleware::new(Arc::new(locator), false, None))]);
let envelope = bus.dispatch(Arc::new(StdClass::default()), vec![]).unwrap();
let handled = envelope.last_of::<HandledStamp>(HandledStamp::CLASS).unwrap();
assert_eq!(&Value::from("done"), handled.get_result());
```

| Contract | Source | Evidence |
|---|---|---|
| `Envelope`: stamps filed by class in insertion order, `with()`, `withoutAll()`, `withoutStampsOfType()` (subclasses and interfaces), `last()`, `all()`, `wrap()`, `__wakeup()` checks on `unserialize()` (`classes::unserialize()` = plain `unserialize()`) | `Envelope.php` | EnvelopeTest (17 of 18) |
| `MessageBus` over a list or a lazy iterator, `StackMiddleware` (shared stack, `clone` = `fork()`, the array form that skips its first middleware as PHP's unstarted generator does) | `MessageBus.php`, `Middleware/StackMiddleware.php` | MessageBusTest, StackMiddlewareTest |
| `HandleMessageMiddleware`: handled stamps, failures keyed by handler name, no-handler error, already handled messages, batch handlers with `AckStamp` / `NoAutoAckStamp` / `FlushBatchHandlersStamp`, `HandlerArgumentsStamp` | `Middleware/HandleMessageMiddleware.php` | HandleMessageMiddlewareTest (35) |
| `DispatchAfterCurrentBusMiddleware`: queued messages, dropped queues on failure, `DelayedMessageHandlingException` | `Middleware/DispatchAfterCurrentBusMiddleware.php` | DispatchAfterCurrentBusMiddlewareTest (11) |
| Handlers: `HandlerDescriptor` (name, `@alias`, options), `HandlersLocator` (class, parents, interfaces, `Ns\*` wildcards, `*`, `from_transport`), `Acknowledger`, `BatchHandlerTrait` | `Handler/*.php` | HandlersLocatorTest, HandlerDescriptorTest, AcknowledgerTest, BatchHandlerTest |
| `HandleTrait` (one handled stamp, its messages for zero or several), `RoutableMessageBus` (by `BusNameStamp`, fallback bus) | `HandleTrait.php`, `RoutableMessageBus.php` | HandleTraitTest, RoutableMessageBusTest |
| `ActivationMiddleware`, `AddBusNameStampMiddleware`, `FailedMessageProcessingMiddleware` | `Middleware/*.php` | ActivationMiddlewareTest, AddBusNameStampMiddlewareTest |
| `SendersLocator` (`TransportNamesStamp`, class, parents, interfaces, wildcards, `*` fallback, `#[AsMessage]` from `AsMessageMap`, unknown sender error), `SendMessageMiddleware` (`SentStamp`, received messages skipped, `SendMessageToTransportsEvent` / `MessageSentToTransportsEvent`, `NoSenderForMessageException`, `allowNoSenders`) | `Transport/Sender/SendersLocator.php`, `Middleware/SendMessageMiddleware.php` | SendersLocatorTest, SendMessageMiddlewareTest |
| Transports: `SyncTransport` (dispatch as received, alias from `SentStamp`), `InMemoryTransport` (ids, fetch size, delays in UTC from the clock, ack/reject, an optional serializer, `reset()`), their factories (`sync://`, `in-memory://?serialize=`), `TransportFactory` (package suggestions), `SingleMessageReceiver` | `Transport/**/*.php` | SyncTransportTest, SyncTransportFactoryTest, InMemoryTransportTest (26), InMemoryTransportFactoryTest, TransportFactoryTest (1 of 2), SingleMessageReceiverTest |
| `PhpSerializer`: `serialize()` bodies (`addslashes()`, base64 for non-UTF-8, non-sendable stamps dropped, handler results cleared), strict base64 decoding, `unserialize()` with every registered class (`transport::serialization::classes`: messenger's stamps, `Envelope` with its `__wakeup()` checks, `MessageDecodingFailedException`, `\DateTimeImmutable`; applications register theirs), `unserialize_callback_func` or incomplete classes, warnings as `ErrorException`, bus names kept on failure, `getMessageType()` (native read with only `Envelope` allowed and autoloading refused, enum cases replaced, the byte scanner with its depth limit) | `Transport/Serialization/PhpSerializer.php`, `MessageTypeAwareSerializerInterface.php`, `Envelope.php` (`__wakeup()`) | PhpSerializerTest (26), PhpSerializerWithClassNotFoundSupportTest (27) |
| `SigningSerializer`: `Body-Sign` (`v2:` HMAC over the body, `type` and `X-Message-Stamp-*` headers in byte order, keyed by `hash_hmac($algo, 'v2:', $key)`) and `Sign-Algo` for signed types (`is_a()` over registered parents and interfaces, autoloading the type), body-only signatures accepted, decoding failures signed only when their envelope was, `InvalidMessageSignatureException` as a decoding failure, inner exceptions thrown as `MessageDecodingFailedException`; `hash_hmac()` with `md5`, `sha1` and the SHA-2 family | `Transport/Serialization/SigningSerializer.php` | SigningSerializerTest (85), plus PHP's signatures and verdicts (tests/data/signing.json) |
| `ErrorDetailsStamp` (class, code, message and a `FlattenException` without traces; `HandlerFailedException` unwrapped; no `FlattenException` for recoverable exceptions; PHP's serialized form), `AddErrorDetailsStampListener` (a new stamp only when it differs from the last one) | `Stamp/ErrorDetailsStamp.php`, `EventListener/AddErrorDetailsStampListener.php` | ErrorDetailsStampTest (11), AddErrorDetailsStampListenerTest, plus PHP's serialized stamps (tests/data/error_details.json) |
| `SendFailedMessageToFailureTransportListener`: failure transport by `ReceivedStamp` transport name, `SentToFailureTransportStamp`, `DelayStamp::delayFor(0)`, `RedeliveryStamp`, retried messages skipped, `MessageSkipEvent` | `EventListener/SendFailedMessageToFailureTransportListener.php` | SendFailedMessageToFailureTransportListenerTest |
| `DecodeFailedMessageMiddleware`: `MessageDecodingFailedStamp` envelopes decoded again with the transport's serializer, stamps merged, unrecoverable failures | `Middleware/DecodeFailedMessageMiddleware.php` | DecodeFailedMessageMiddlewareTest (21) |
| Failure handling end to end: retries, failure transports by transport name, `DispatchAfterCurrentBusStamp` messages dispatched again on retry, handlers that succeeded skipped on retry, undecodable and unsigned messages sent to the failure transport and replayed (`classes::class_alias()` = PHP's `class_alias()`) | `Worker.php`, `EventListener/*.php`, `Middleware/*.php` | FailureIntegrationTest (31) |
| `ValidationMiddleware` (feature `validator`): the message validated with the groups of the last `ValidationStamp` (names or a `GroupSequence`), `ValidationFailedException` with the violations and the envelope; `ValidationStamp` with a `GroupSequence` through `serialize()` | `Middleware/ValidationMiddleware.php`, `Exception/ValidationFailedException.php`, `Stamp/ValidationStamp.php` | ValidationMiddlewareTest, ValidationStampTest, plus PHP's serialized stamps (tests/data/error_details.json) |
| `RouterContextMiddleware` (feature `routing`): the router's context kept in a `RouterContextStamp` at dispatch, and put on the router (`RequestContextAwareInterface`'s shared context) while a worker handles the message, then restored | `Middleware/RouterContextMiddleware.php` | RouterContextMiddlewareTest |
| `data_collector::MessengerDataCollector` (feature `data-collector`): the messages of the registered `TraceableMessageBus`es cloned for the dumper at `lateCollect()` (no truncating caster), ordered by call time, with bus, stamps, `ClassStub` type, caller and exception (an object of its class with its message and code: no `ExceptionCaster`); `getMessages($bus)`, `getExceptionsCount()`, `getBuses()`, `reset()` | `DataCollector/MessengerDataCollector.php` | MessengerDataCollectorTest |
| `StopWorkerOnRestartSignalListener` (stops the worker when the restart timestamp in a PSR-6 pool is later than its start; PHP's `float < mixed` comparison), `messenger:stop-workers` (feature `console`: writes `microtime(true)` to the pool, its error on the error output) | `EventListener/StopWorkerOnRestartSignalListener.php`, `Command/StopWorkersCommand.php` | StopWorkerOnRestartSignalListenerTest, StopWorkersCommandTest |
| `DispatchPcntlSignalListener` (feature `console`: runs `pcntl_signal_dispatch()` of the console crate's signal emulation on `WorkerRunningEvent`, priority 100) | `EventListener/DispatchPcntlSignalListener.php` | dispatch_pcntl_signal_listener_test (2; no upstream test) |
| `messenger:setup-transports` (sets up one transport or every transport that implements `SetupableTransportInterface`), `debug:messenger` (handlers per bus with their options and the first doc-comment line of each class; the caller gives the bus mapping and the doc comments, as `MessengerPass` and reflection do in PHP), `messenger:stats` (message counts per transport in text or JSON; warnings on the error output) | `Command/SetupTransportsCommand.php`, `Command/DebugCommand.php`, `Command/StatsCommand.php` | SetupTransportsCommandTest, DebugCommandTest, StatsCommandTest |
| `messenger:failed:show` (list, per-class stats, one message; `-vv` dumps the message and the `FlattenException` with VarDumper), `messenger:failed:remove` (by id, by class filter or `--all`, with confirmation); the failure transports are a `ServiceProviderInterface` | `Command/AbstractFailedMessagesCommand.php`, `Command/FailedMessagesShowCommand.php`, `Command/FailedMessagesRemoveCommand.php` | FailedMessagesShowCommandTest, FailedMessagesRemoveCommandTest |
| symfony/console's `Messenger\RunCommandMessage`, `RunCommandContext`, `RunCommandMessageHandler` and `Exception\RunCommandFailedException` (feature `console`, as console cannot depend on messenger): the command line runs in the application with the message's `catchExceptions`, which is restored after; a failure or a thrown exception becomes `RunCommandFailedException` with the context; messenger's recoverable and unrecoverable exceptions go on unchanged | symfony/console `Messenger/*.php`, `Exception/RunCommandFailedException.php` | symfony/console RunCommandMessageHandlerTest (8 of 8), RunCommandFailedExceptionTest (2 of 2) |
| `messenger:failed:retry` (by id or interactively, one worker run per message with `SingleMessageReceiver`; retry, delete or skip, a skip dispatches `WorkerMessageSkipEvent`; `handleSignal()` and `getSubscribedSignals()` as public methods) | `Command/FailedMessagesRetryCommand.php` | FailedMessagesRetryCommandTest |
| `messenger:consume` (receivers by name or pattern, `--exclude-receivers`, limits as stop listeners, `--bus`, `--queues`, `--fetch-size`, `--no-reset`, rate limiters, completion; `handleSignal()` and `getSubscribedSignals()` as public methods) | `Command/ConsumeMessagesCommand.php` | ConsumeMessagesCommandTest |
| `MessengerPass`: bus middleware (abstract factories as child definitions), handlers from `messenger.message_handler` tags and `#[AsMessageHandler]` (the type of the first parameter, union types, methods wrapped in `Closure::fromCallable`, priorities, aliases for services of one class), `HandlerDescriptor` definitions in a `HandlersLocator` per bus, receivers, failure transports of the `messenger:failed:*` commands, the commands' receiver and bus names, the signing serializer's decorators, serialized type names; `AsMessageHandler` from a reflected attribute. Classes are reflected through the container's class registry | `DependencyInjection/MessengerPass.php`, `Attribute/AsMessageHandler.php` | MessengerPassTest (125) |
| Run-time services for the container (`dependency_injection::services`): `MessageBus` over the middleware iterator (read at each dispatch), `TraceableMessageBus`, the middleware of FrameworkBundle's `messenger.php` (`RejectRedeliveredMessageMiddleware` passes the message on: no AMQP transport is ported), `SendersLocator`, `HandlersLocator`, `HandlerDescriptor`, `MessengerDataCollector` (feature `data-collector`) | `MessageBus.php`, `Middleware/*.php`, `DataCollector/MessengerDataCollector.php` | FrameworkBundle MailerTest |
| `dispatch()` of a bus, the methods of `Envelope` and the getters of the stamps, called by name on PHP values; a stamp of an application's own class stays the same object (`tests/data/objects_by_name.json`, recorded by `scripts/record.sh objects-by-name`) | `MessageBus.php`, `Envelope.php`, `Stamp/*.php` | 10 recorded cases, `tests/objects_by_name.rs` |
| `Serializer` (feature `serializer`): the message as the body in a format of symfony/serializer (`json` by default), each class of stamps as an `X-Message-Stamp-*` header (non-sendable stamps dropped, handler results cleared, the attribute selection of the context left out), `type` from the type map, `#[AsMessage(serializedTypeName)]` of the class, its parents or interfaces, or the class; decoding keeps the stamps that decode on a failure, drops non-sendable and code-affecting `SerializerStamp` options, rebuilds `GroupSequence` groups and the XML forms of `ValidationStamp`; a decoded body is reused only by a serializer that encodes alike for the same message; a decode failure re-emits its original payload. The classes the serializer reflects on are `ClassModel`s (`transport::serialization::class_model`); messenger's stamps are declared in `stamp_models`, checked against PHP's reflection | `Transport/Serialization/Serializer.php` | SerializerTest (54), plus PHP's stamp declarations (tests/data/serializer_classes.json) |
| `FlattenExceptionNormalizer` (feature `serializer`): a `FlattenException` as an array without the trace arguments, and back from that array (XML forms: empty values, string codes, one frame), in messenger serialization contexts only | `Transport/Serialization/Normalizer/FlattenExceptionNormalizer.php` | FlattenExceptionNormalizerTest |
| `MultiplierRetryStrategy`: retries, multiplied and capped delays, jitter from the OS (`random_int()`), overflow to `PHP_INT_MAX` | `Retry/*.php` | MultiplierRetryStrategyTest |
| Exceptions: classes and `instanceof`, `HandlerFailedException` and `DelayedMessageHandlingException` messages, codes and `getWrappedExceptions()` (with `array_merge()` keys) | `Exception/*.php` | HandlerFailedExceptionTest |
| Stamps: `DelayStamp` (`delayFor()` in UTC, `delayUntil()`, rounding to milliseconds), `RedeliveryStamp`, `HandledStamp`, `TransportNamesStamp`, ... | `Stamp/*.php` | DelayStampTest, RedeliveryStampTest, HandledStampTest, TransportNamesStampTest, SerializerStampTest, ValidationStampTest, SentToFailureTransportStampTest |
| `RedispatchMessage`: the message (or its envelope), the transport names, `__toString()` | `Message/RedispatchMessage.php` | symfony/scheduler's SchedulerTransportTest |
| Feature `dependency-injection`, `services::transport`: the container constructors of `TransportFactory` (factories tried in order, the transport made on first use), `SyncTransportFactory`, `InMemoryTransportFactory`, `RoutableMessageBus`, `PhpSerializer`, `Serializer`; `DeduplicateMiddleware` (feature `lock`) and `RunCommandMessage` (feature `console`) as PHP objects | `Resources/config/messenger.php` of symfony/framework-bundle | FrameworkBundle SchedulerTest |
| `MessengerBundle`, its `Resources/config/*.php` and `RemoveMissingDependenciesPass`: the buses and their middleware, the transports with their serializers, retry and failure settings, the routing, the listeners and the commands | `MessengerBundle.php`, `DependencyInjection/RemoveMissingDependenciesPass.php` | MessengerBundleTest, MessengerBundleExtensionTest, ConfigurationTest, RemoveMissingDependenciesPassTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |
| New in 8.2: `SigningSerializer::signAll()` and `forMessageTypes()`, several keys (the first one signs), `Sign-Headers` with the list of signed headers, `TrustStamp` and the "unverified" mark, `acceptUnverified` for failure transports | `Transport/Serialization/SigningSerializer.php`, `Stamp/TrustStamp.php` | SigningSerializerTest, TrustStampTest, FailureIntegrationTest |
| `InteropSerializer` (bodies of other applications for one message class, identity stamps as their headers), `ClaimCheckSerializer` (large bodies in a PSR-6 pool), `StampHeaderMapperInterface` with `IdentityStampHeaderMapper`, `MessageStampNormalizer` | `Transport/Serialization/*.php`, `Normalizer/MessageStampNormalizer.php` | InteropSerializerTest, InteropSerializerIntegrationTest, ClaimCheckSerializerTest, IdentityStampHeaderMapperTest, MessageStampNormalizerTest |
| Message identity: `MessageIdStamp`, `CorrelationStamp`, `CausationStamp`, `PropagatedStampInterface`, `FlowContextMiddleware` (the context is kept per thread) | `Stamp/*.php`, `Middleware/FlowContextMiddleware.php` | FlowContextMiddlewareTest, MessageIdStampTest, CorrelationStampTest, CausationStampTest |
| `InboxMiddleware`, `OutboxSender` (an outbox transport in front of the real one) | `Middleware/InboxMiddleware.php`, `Transport/OutboxSender.php` | InboxMiddlewareTest, OutboxSenderTest, OutboxIntegrationTest |
| `ChainMiddleware` with `ChainStamp`, `DispatchOnFailureMiddleware` with `DispatchOnFailureStamp`, `DispatchOnFailureListener`, `AddDefaultStampsMiddleware`, `LoggingMiddleware`, `AsMessageMiddleware` | `Middleware/*.php`, `Stamp/*.php`, `EventListener/DispatchOnFailureListener.php` | ChainMiddlewareTest, ChainIntegrationTest, ChainStampTest, DispatchOnFailure*Test, AddDefaultStampsMiddlewareTest, LoggingMiddlewareTest |
| `BatchDispatcher`, `BatchSenderInterface`, `BatchSendFailedException` | `BatchDispatcher.php`, `Transport/Sender/*.php` | BatchDispatcherTest, SendMessageMiddlewareTest |
| `execution::ParallelExecutionStrategy` (`messenger:consume --concurrency`): a pool of worker threads, one application per thread | `Execution/*.php` | ParallelExecutionStrategyTest, DispatchTaskTest, WorkerTest |
| Cooldown of receivers that fail: `CooldownStrategyInterface`, `MultiplierCooldownStrategy`, `CooldownStatus` | `Cooldown/*.php` | MultiplierCooldownStrategyTest, CooldownStatusTest, WorkerTest |
| `failure::{FailedMessageRepository, FailedMessageFilter, FailureMessageDispatcher}`, `messenger:show`, `messenger:failed:*` filters (`--class-filter`, `--failed-before`, `--failed-after`) and `--redispatch`, `RetryDecider`, `WorkerRestarter` | `Failure/*.php`, `Command/*.php`, `Retry/RetryDecider.php`, `WorkerRestarter.php` | FailedMessageRepositoryTest, FailedMessageFilterTest, ShowMessagesCommandTest, FailedMessages*CommandTest, RetryDeciderTest, WorkerRestarterTest |

## Differences

- **Handlers are closures.** A handler is a `HandlerFn` over the call's
  arguments (message, acknowledger, extra arguments). PHP finds a handler's
  name by reflection; here the caller gives it (`"Closure"` for
  `HandlerDescriptor::closure`). `HandlerArgumentsStamp` arguments are
  passed by position: a string key does not bind a named parameter.
- **Containers.** Buses and senders come from a typed PSR-11 container
  (`ContainerInterface<T>`, `ServiceMap<T>`), not one of PHP values.
- **Attributes.** PHP reads `#[AsMessage]` by reflection; `SendersLocator`
  reads the same data from an `AsMessageMap` given to it.
- **Destructors.** `Acknowledger::__destruct()` throws in PHP when no one
  called it. `HandleMessageMiddleware` calls `Acknowledger::destruct()`
  where PHP drops the last reference to it; other owners call it
  themselves.
- **Optional arguments.** `ReceiverInterface::get()` takes the
  `$fetchSize` that PHP reads with `func_get_arg()` as an `Option`.
- **Exceptions as messages.** `MessageDecodingFailedException::wrap()` is
  `MessengerException::wrap_decoding_failure()`; as a message object, the
  exception shows the properties of its `__serialize()`.
- **Class hierarchy.** `is_a($type, $class, true)` on a class name reads
  the parents and interfaces given to
  `classes::register_class_info()`, as PHP reads its loaded classes.
- **Hash algorithms.** `SigningSerializer` takes PHP's algorithm names
  that RustCrypto gives here (`md5`, `sha1`, `sha224`, `sha256`,
  `sha384`, `sha512/224`, `sha512/256`, `sha512`); another name throws
  the `\ValueError` PHP throws for an unknown algorithm.
- **`messenger:failed:retry` asks while the worker runs.** PHP's
  `WorkerMessageReceivedEvent` listener writes to the output and asks
  for an action inside `Worker::run()`. Here the worker runs on a scoped
  thread; its listener sends the envelope to the command's thread, which
  shows it and asks, and waits for the answer. The console has no signal
  registry yet: an application calls `handle_signal()` itself, and
  `--keepalive` keeps the alarm interval in the command, not in the
  application. `messenger:consume` takes the bus as the
  `RoutableMessageBusInterface` trait (the `RoutableMessageBus::getMessageBus()`
  method), and skips sync transports through `ReceiverInterface::is_sync_transport()`.
- **Serializer.** `Serializer::create()` puts symfony-lock's
  `LockKeyNormalizer` first when the `lock` feature is on. A
  `MessageDecodingFailedException` that is
  encoded itself has no file, line or trace in Rust: `""`, `0` and
  `"#0 {main}"`. A class that the serializer creates must be declared as
  a `ClassModel` (PHP reflects on any loaded class).
- **Deduplication.** `DeduplicateStamp`, `DeduplicateMiddleware` and
  `ReleaseDeduplicationLockOnFailureListener` need the `lock` feature
  (symfony-lock).
- **Stamp parameters.** PHP finds the parameters of a handler that take
  the envelope or a stamp by reflection; the caller declares them with
  `HandlerDescriptor::with_stamp_parameters()`. An absent stamp before a
  later one is given as `null`.
- **Parallel execution uses threads.** PHP's strategy runs tasks in
  `ext-parallel` runtimes and serializes messages and errors. Here worker
  threads share them, the application gives a worker factory instead of a
  console entry point, and the memory limit is the one of the process.
- **Receivers give lists.** A worker does not fetch message by message,
  and `FailedMessageRepository::all()` reads all messages at once.
- **Signals.** `messenger:consume` uses the console's signal emulation: a
  pending signal or alarm is handled between two messages, not during a
  handler.
  In PHP a signal interrupts the wait for a rate limiter; here the wait
  looks every 50 ms whether the worker has to stop.
- **Container services.** The transport services are made at their first
  use. An application's own retry strategy, inbox or stamp header mapper is
  made with the value functions of `dependency_injection::services`.
