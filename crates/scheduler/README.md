<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Scheduler

Private workspace crate: a port of `symfony/scheduler` v8.2.2
(`fff61ab0`). MIT; Symfony source and tests copyright Fabien Potencier.
No PHP source code is used. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

Messages are PHP objects (`php2rs_compatibility_tools::value::Object`); dates are
`php2rs_compatibility_tools::date::DateTimeImmutable`. A schedule, a recurring message, a trigger
and a checkpoint are shared objects (`Arc`), as PHP shares them.

```rust
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_rustfony_scheduler::{RecurringMessage, Schedule};

let schedule = Schedule::new(None);
let message = RecurringMessage::every("1 hour", Arc::new(StdClass::default()) as php2rs_compatibility_tools::value::Object, None, None)?;
schedule.add([message])?;
assert_eq!(schedule.get_recurring_messages().len(), 1);
# Ok::<(), php2rs_rustfony_scheduler::Error>(())
```

| Contract | Source | Evidence |
|---|---|---|
| `PeriodicalTrigger`: seconds (int, float, numeric strings and `N unit` texts), ISO durations, `DateInterval`, relative texts (`createFromDateString()`, stepped as `DatePeriod` does), `from`/`until`, the "does not move the run date forward" error | `Trigger/PeriodicalTrigger.php` | PeriodicalTriggerTest |
| `CronExpressionTrigger`: five-field expressions and the `@` aliases, hashed expressions (`#`, `#(a-b)`, `#daily`...) from PHP's `Randomizer(new Xoshiro256StarStar(hash('sha256', $context, true)))`, time zones | `Trigger/CronExpressionTrigger.php` | CronExpressionTriggerTest, RecurringMessageTest |
| `CallbackTrigger`, `JitterTrigger`, `ExcludeTimeTrigger`, `ExcludeTimeOfDayTrigger` (a window on every day, over midnight and clock changes), `SerializedTrigger`, `AbstractDecoratedTrigger` (`inner()`, `decorators()`), `StatefulTriggerInterface` | `Trigger/*.php` | the trigger tests |
| `StaticMessageProvider`, `CallbackMessageProvider` (arrays and generators) | `Trigger/*MessageProvider.php` | CallbackMessageProviderTest |
| `RecurringMessage`: `every()`, `cron()`, `trigger()`, `withJitter()`, ids (`crc32c`, and `xxh128` of `serialize()` for static messages), descriptions, Messenger envelopes (feature `messenger`, default) | `RecurringMessage.php` | RecurringMessageTest |
| `Schedule`: messages by id, restart flag, lock, state cache, only-last-missed runs, `duplicate()` (PHP's `clone`), the deprecated `with()` and dispatcher argument, `before()`/`after()`/`onFailure()` listeners | `Schedule.php`, `ScheduleProviderInterface.php` | ScheduleTest, MessageGeneratorTest |
| `Checkpoint`: the state `[time, index, from, time in UTC, from in UTC, progress]` (progress: which messages of the last run time were given) in a cache pool or a `CacheInterface`, the lock (acquire, refresh, release), the save error | `Generator/Checkpoint.php`, `Generator/CheckpointInterface.php` | CheckpointTest |
| `MessageGenerator` (a lazy iterator; an interrupted run goes on at the next message; the generator's `finally` runs when a run's messages are used up or the iterator is dropped), `TriggerHeap`, `MessageContext` | `Generator/*.php` | MessageGeneratorTest |
| `Scheduler::run()` with `PreRunEvent`, `PostRunEvent`, `FailureEvent`; `stop()` | `Scheduler.php`, `Event/*.php` | SchedulerTest |
| Feature `messenger` (default): `SchedulerTransport` (a receiver over a message generator; trusted envelopes, `RedispatchMessage` unwrapped, `$useMessengerRouting`), `SchedulerTransportFactory` (`schedule://<name>` DSNs), `ScheduledStamp` (serialized with the description of its trigger), `DispatchSchedulerEventListener` (worker events to `PreRunEvent`, `PostRunEvent`, `FailureEvent`; a cancelled message is rejected), scheduler errors as messenger `\Throwable`s | `Messenger/SchedulerTransport*.php`, `Messenger/ScheduledStamp.php`, `EventListener/DispatchSchedulerEventListener.php` | SchedulerTransportTest, SchedulerTransportFactoryTest, ScheduledStampTest, DispatchSchedulerEventListenerTest |
| `ServiceCallMessage` (`@service::method`) | `Messenger/ServiceCallMessage.php` | AddScheduleMessengerPassTest |
| Feature `serializer`: `SchedulerTriggerNormalizer` (a trigger as its description in messenger messages; `TriggerObject` holds a trigger as a PHP value) | `Messenger/Serializer/Normalizer/SchedulerTriggerNormalizer.php` | SchedulerTriggerNormalizerTest |
| Feature `dependency-injection`: `AddScheduleMessengerPass` (`scheduler.task` tags to recurring messages: `RunCommandMessage` for commands with `ArrayInput` arguments, `ServiceCallMessage`, `RedispatchMessage` for `transports`, an `Envelope` for `stamps`; tasks of other environments (`env`) left out; one provider per schedule, `.scheduler.schedules` for state and lock; `scheduler_<name>` transports; the services without Messenger removed) | `DependencyInjection/AddScheduleMessengerPass.php` | AddScheduleMessengerPassTest, RegisterProviderTest |
| Feature `console`: `debug:scheduler` (`DebugCommand`: `--date`, `--all`, `--sort`, the checkpoint of a stateful schedule, the time until the next run) | `Command/DebugCommand.php` | DebugCommandTest |
| The attributes `AsSchedule`, `AsCronTask`, `AsPeriodicTask` as PHP objects (their promoted parameters), and `ServiceCallMessageHandler` (positional and named arguments, `__call()` when the method is not declared) | `Attribute/*.php`, `Messenger/ServiceCallMessageHandler.php` | FrameworkBundle SchedulerTest |
| Feature `dependency-injection`, `services`: the container constructors of `Schedule`, `RecurringMessage::every()`/`cron()` (`withJitter()`, `getId()`), `ServiceCallMessage`, `SchedulerTransportFactory`, `ServiceCallMessageHandler`, `AddScheduleMessengerPass` and the attributes | `Resources/config/scheduler.php` of symfony/framework-bundle | FrameworkBundle SchedulerTest |
| `SchedulerBundle` and its `Resources/config/scheduler.php` (feature `dependency-injection`) | `SchedulerBundle.php` | SchedulerBundleTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |
| The exceptions as one error with a class | `Exception/*.php` | the tests above |

Differences:

- Cron expressions are read by the `croner` crate (PLAN.md row
  "Scheduler cron expressions"), not by `dragonmantank/cron-expression`.
  Of 840 next run dates recorded from PHP (`scripts/record.sh
  scheduler-cron`), 813 are the same. The other 27 are pinned in
  `tests/trigger/cron_expression_test.rs` (PLAN.md decision 27): in the
  repeated hour of a fall-back transition PHP can give a time before the
  start (01:10-05:00 gives 01:00-05:00), and PHP reads `LW` (last weekday
  of the month) wrongly (2024-03-29 from 2024-01-01). The port gives the
  next matching time. A time in a spring-forward gap moves forward by the
  gap, as in PHP. An invalid expression gives upstream's message.
- `Scheduler` takes its handlers as Rust closures by message class;
  `stop()` from a handler goes through `Scheduler::stopper()`.
- `SchedulerTransport::get()` gives the messages of one run of the
  generator as a list, where PHP yields them one by one.
- PHP's autoloader finds the stamp when a payload is read. Here
  `messenger::register_classes()` declares it to the messenger
  serializers (the transport, its factory, the listener and the stamp call
  it). Of the triggers in payloads written before 8.2, a
  `PeriodicalTrigger` with an interval in seconds can be read back.
- `debug:scheduler` as a container service reads the schedules when it is
  created.
- `AddScheduleMessengerPass` reads `#[AsCommand]` from the container's
  class metadata, as the other passes of this workspace do.
