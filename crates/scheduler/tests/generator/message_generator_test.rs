//! Port of Tests/Generator/MessageGeneratorTest.php.
//!
//! Upstream: symfony/scheduler Tests/Generator/MessageGeneratorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::Object;
use php2rs_rustfony_scheduler::exception::{Class, Error};
use php2rs_rustfony_scheduler::generator::{
    Checkpoint, CheckpointInterface, MessageGenerator, StateCache,
};
use php2rs_rustfony_scheduler::trigger::{
    DateInput, MessageProvider, StaticMessageProvider, TimeZone, same_trigger,
};
use php2rs_rustfony_scheduler::{RecurringMessage, Schedule, ScheduleProviderInterface};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_clock::{MockClock, SharedClock};
use symfony_lock::store::InMemoryStore;
use symfony_lock::{Key, Lock, LockInterface, PersistingStoreInterface};

use crate::support::{FlakyAdapter, StubTrigger, date_in, object, same_objects, std_class};

/// `makeDateTime($time)`: that time on 2020-02-20, in UTC.
fn make_date_time(time: &str) -> DateTimeImmutable {
    date_in(&format!("2020-02-20T{time}"), "UTC")
}

fn mock_clock(now: &DateTimeImmutable) -> Arc<MockClock> {
    Arc::new(MockClock::new(now, None).unwrap())
}

fn mock_clock_in(now: &str, zone: &str) -> Arc<MockClock> {
    Arc::new(MockClock::new(now, Some(zone.into())).unwrap())
}

fn shared(clock: &Arc<MockClock>) -> SharedClock {
    Arc::clone(clock) as SharedClock
}

fn array_cache() -> StateCache {
    StateCache::Pool(Arc::new(ArrayAdapter::new()))
}

fn cache_of(cache: &ArrayAdapter) -> StateCache {
    StateCache::Pool(Arc::new(cache.clone()))
}

fn generator(schedule: &Arc<Schedule>, clock: &Arc<MockClock>) -> MessageGenerator {
    MessageGenerator::new(
        Arc::clone(schedule) as Arc<dyn ScheduleProviderInterface>,
        "dummy",
        Some(shared(clock)),
        None,
    )
}

/// `iterator_to_array($generator->getMessages(), false)`.
fn messages(generator: &mut MessageGenerator) -> Vec<Object> {
    generator
        .get_messages()
        .map(|item| item.unwrap().1)
        .collect()
}

/// The messages given before the iteration failed, and the error.
fn messages_until_failure(generator: &mut MessageGenerator) -> (Vec<Object>, Option<Error>) {
    let mut dispatched = Vec::new();
    for item in generator.get_messages() {
        match item {
            Ok((_, message)) => dispatched.push(message),
            Err(error) => return (dispatched, Some(error)),
        }
    }
    (dispatched, None)
}

/// `createMessage($message, ...$runs)`: a stub trigger that gives the
/// first run after the tick, and fails when it is asked for a tick before
/// the last one, or the same tick more than twice.
fn create_message(message: &Object, runs: &[&str]) -> RecurringMessage {
    let mut runs: Vec<DateTimeImmutable> = runs.iter().map(|time| make_date_time(time)).collect();
    runs.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let ticks = Mutex::new((make_date_time("00:00:00"), 0));
    let trigger = StubTrigger::new(move |last_tick: &DateTimeImmutable| {
        let mut ticks = ticks.lock().unwrap();
        let (tick, count) = ticks.clone();
        if *last_tick > tick {
            *ticks = (last_tick.clone(), 1);
        } else if *last_tick == tick && count < 2 {
            *ticks = (last_tick.clone(), count + 1);
        } else {
            panic!("Invalid tick {}", last_tick.format("Y-m-d\\TH:i:s.vP"));
        }

        for run in &runs {
            if last_tick < run {
                return Ok(Some(run.clone()));
            }
        }

        panic!(
            "There is no next run for tick {}",
            last_tick.format("Y-m-d\\TH:i:s.vP")
        );
    });

    RecurringMessage::trigger(trigger.shared(), Arc::clone(message))
}

/// `messagesProvider()`: the start time, the runs (clock time, expected
/// messages) and the schedule.
type Case = (
    &'static str,
    Vec<(&'static str, Vec<Object>)>,
    Vec<RecurringMessage>,
);

fn messages_provider(case: &str) -> Case {
    let first = object("first");
    let second = object("second");
    let third = object("third");
    let o = |list: &[&Object]| list.iter().map(|o| Arc::clone(o)).collect::<Vec<_>>();

    match case {
        "first" => (
            "22:12:00",
            vec![
                ("22:12:00", vec![]),
                ("22:12:01", vec![]),
                ("22:13:00", o(&[&first])),
                ("22:13:01", vec![]),
            ],
            vec![create_message(&first, &["22:13:00", "22:14:00"])],
        ),
        "microseconds" => (
            "22:12:00",
            vec![
                ("22:12:59.999999", vec![]),
                ("22:13:00", o(&[&first])),
                ("22:13:01", vec![]),
            ],
            vec![create_message(
                &first,
                &["22:13:00", "22:14:00", "22:15:00"],
            )],
        ),
        "skipped" => (
            "22:12:00",
            vec![("22:14:01", o(&[&first, &first]))],
            vec![create_message(
                &first,
                &["22:13:00", "22:14:00", "22:15:00"],
            )],
        ),
        "sequence" => (
            "22:12:00",
            vec![
                ("22:12:59", vec![]),
                ("22:13:00", o(&[&first])),
                ("22:13:01", vec![]),
                ("22:13:59", vec![]),
                ("22:14:00", o(&[&first])),
                ("22:14:01", vec![]),
            ],
            vec![create_message(
                &first,
                &["22:13:00", "22:14:00", "22:15:00"],
            )],
        ),
        "concurrency" => (
            "22:12:00",
            vec![
                ("22:12:00.555", vec![]),
                (
                    "22:13:01.555",
                    o(&[&third, &first, &first, &second, &first]),
                ),
                ("22:13:02.000", o(&[&first])),
                ("22:13:02.555", vec![]),
            ],
            vec![
                create_message(
                    &first,
                    &["22:12:59", "22:13:00", "22:13:01", "22:13:02", "22:13:03"],
                ),
                create_message(&second, &["22:13:00", "22:14:00"]),
                create_message(&third, &["22:12:30", "22:13:30"]),
            ],
        ),
        "parallel" => (
            "22:12:00",
            vec![
                ("22:12:59", vec![]),
                ("22:13:59", o(&[&first, &second])),
                ("22:14:00", o(&[&first, &second])),
                ("22:14:01", vec![]),
            ],
            vec![
                create_message(&first, &["22:13:00", "22:14:00", "22:15:00"]),
                create_message(&second, &["22:13:00", "22:14:00", "22:15:00"]),
            ],
        ),
        _ => (
            "22:12:00",
            vec![("22:12:01", vec![])],
            vec![RecurringMessage::trigger(
                StubTrigger::null().with_description("foo").shared(),
                std_class(),
            )],
        ),
    }
}

#[rstest]
fn testGetMessagesFromSchedule(
    #[values(
        "first",
        "microseconds",
        "skipped",
        "sequence",
        "concurrency",
        "parallel",
        "past"
    )]
    case: &str,
) {
    let (start_time, runs, messages_list) = messages_provider(case);
    let clock = mock_clock(&make_date_time(start_time));

    let schedule = Schedule::new(None);
    schedule.add(messages_list).unwrap();
    schedule.stateful(array_cache());

    let mut scheduler = generator(&schedule, &clock);

    // Warmup. The first run always returns nothing.
    assert!(messages(&mut scheduler).is_empty());

    for (time, expected) in runs {
        clock.modify(time).unwrap();
        assert!(
            same_objects(&expected, &messages(&mut scheduler)),
            "at {time}"
        );
    }
}

/// `new class($schedule) implements ScheduleProviderInterface`: a new
/// schedule on each call.
struct FreshScheduleProvider(Vec<RecurringMessage>);

impl ScheduleProviderInterface for FreshScheduleProvider {
    fn get_schedule(&self) -> Arc<Schedule> {
        let schedule = Schedule::new(None);
        schedule.add(self.0.clone()).unwrap();
        schedule.stateful(array_cache());
        schedule
    }
}

#[rstest]
fn testGetMessagesFromScheduleProvider(
    #[values(
        "first",
        "microseconds",
        "skipped",
        "sequence",
        "concurrency",
        "parallel",
        "past"
    )]
    case: &str,
) {
    let (start_time, runs, messages_list) = messages_provider(case);
    let clock = mock_clock(&make_date_time(start_time));

    let provider = Arc::new(FreshScheduleProvider(messages_list));
    let mut scheduler = MessageGenerator::new(provider, "dummy", Some(shared(&clock)), None);

    // Warmup. The first run always returns nothing.
    assert!(messages(&mut scheduler).is_empty());

    for (time, expected) in runs {
        clock.modify(time).unwrap();
        assert!(
            same_objects(&expected, &messages(&mut scheduler)),
            "at {time}"
        );
    }
}

/// The provider of testGetMessagesFromScheduleProviderWithRestart: one
/// schedule, made by `with()`, that `add()` changes.
struct RestartingScheduleProvider(Arc<Schedule>);

impl ScheduleProviderInterface for RestartingScheduleProvider {
    fn get_schedule(&self) -> Arc<Schedule> {
        Arc::clone(&self.0)
    }
}

#[test]
fn testGetMessagesFromScheduleProviderWithRestart() {
    let first = object("first");
    let runs = [
        ("22:12:00", vec![]),
        ("22:12:01", vec![]),
        ("22:13:00", vec![Arc::clone(&first)]),
        ("22:13:01", vec![]),
    ];
    let clock = mock_clock(&make_date_time("22:12:00"));

    let schedule = Schedule::new(None);
    schedule
        .add([create_message(&first, &["22:13:00", "22:14:00"])])
        .unwrap();
    schedule.stateful(array_cache());
    let provider = Arc::new(RestartingScheduleProvider(Arc::clone(&schedule)));

    let mut scheduler =
        MessageGenerator::new(provider.clone(), "dummy", Some(shared(&clock)), None);

    // Warmup. The first run always returns nothing.
    assert!(messages(&mut scheduler).is_empty());

    let to_add = object("added-after-start");

    for (time, expected) in runs {
        clock.modify(time).unwrap();
        assert!(
            same_objects(&expected, &messages(&mut scheduler)),
            "at {time}"
        );
    }

    provider
        .0
        .add([create_message(&to_add, &["22:13:10", "22:13:11"])])
        .unwrap();

    assert!(messages(&mut scheduler).is_empty());

    clock.sleep(9).unwrap();
    assert!(same_objects(&[to_add], &messages(&mut scheduler)));
}

#[test]
fn testYieldedContext() {
    let clock = mock_clock(&make_date_time("22:12:00"));

    let message = create_message(&object("message"), &["22:13:00", "22:14:00", "22:16:00"]);
    let schedule = Schedule::new(None);
    schedule.add([message.clone()]).unwrap();
    schedule.stateful(array_cache());

    let mut scheduler = generator(&schedule, &clock);

    // Warmup. The first run is always returns nothing.
    assert!(messages(&mut scheduler).is_empty());

    clock.sleep(2 * 60 + 10).unwrap();
    let mut iterator = scheduler.get_messages();

    let (context, _) = iterator.next().unwrap().unwrap();
    assert!(same_trigger(message.get_trigger(), &context.trigger));
    assert_eq!(make_date_time("22:13:00"), context.triggered_at);
    assert_eq!(Some(make_date_time("22:14:00")), context.next_trigger_at);

    let (context, _) = iterator.next().unwrap().unwrap();
    assert!(same_trigger(message.get_trigger(), &context.trigger));
    assert_eq!(make_date_time("22:14:00"), context.triggered_at);
    assert_eq!(Some(make_date_time("22:16:00")), context.next_trigger_at);
}

/// The generator of the two lock tests: `every('1 minute')` for both
/// messages, locked with `key` in `store`, stateful in `cache`.
fn locked_generator(
    key: &Key,
    store: &Arc<InMemoryStore>,
    cache: &ArrayAdapter,
    clock: &Arc<MockClock>,
    first: &Object,
    second: &Object,
) -> MessageGenerator {
    let schedule = Schedule::new(None);
    schedule
        .add([
            RecurringMessage::every("1 minute", Arc::clone(first), None, None).unwrap(),
            RecurringMessage::every("1 minute", Arc::clone(second), None, None).unwrap(),
        ])
        .unwrap();
    let store = Arc::clone(store) as Arc<dyn PersistingStoreInterface>;
    schedule
        .lock(Arc::new(Lock::new(key.clone(), store, Some(300.0), true)) as Arc<dyn LockInterface>);
    schedule.stateful(cache_of(cache));
    generator(&schedule, clock)
}

#[rstest]
fn testRunsDueAtTheSameTimeAreLeftToTheWorkerThatTookTheExpiredLock(
    #[values(false, true)] release_before_resuming: bool,
) {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let first = object("first");
    let second = object("second");
    let cache = ArrayAdapter::new();
    let store = Arc::new(InMemoryStore::new());

    let key1 = Key::new("scheduler");
    let mut generator1 = locked_generator(&key1, &store, &cache, &clock, &first, &second);
    let mut generator2 = locked_generator(
        &Key::new("scheduler"),
        &store,
        &cache,
        &clock,
        &first,
        &second,
    );
    assert!(messages(&mut generator1).is_empty());

    clock.sleep(60).unwrap();
    let mut iterator = generator1.get_messages();
    let (_, current) = iterator.next().unwrap().unwrap();
    assert!(same_objects(&[Arc::clone(&first)], &[current]));

    // the lock of the first worker expires while it handles the first
    // message
    store.delete(&key1).unwrap();
    key1.reduce_lifetime(0.0);

    assert!(same_objects(
        &[Arc::clone(&first), Arc::clone(&second)],
        &messages(&mut generator2)
    ));

    // `$generator2 = null`
    let generator2 = (!release_before_resuming).then_some(generator2);
    assert!(iterator.next().is_none());
    drop(iterator);

    drop(generator1);
    // the second worker restarts before the next run
    drop(generator2);
    clock.sleep(30).unwrap();
    let mut restarted = locked_generator(
        &Key::new("scheduler"),
        &store,
        &cache,
        &clock,
        &first,
        &second,
    );
    assert!(messages(&mut restarted).is_empty());
}

#[test]
fn testRunIsSavedWhenNoOtherWorkerTookTheExpiredLock() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let first = object("first");
    let second = object("second");
    let cache = ArrayAdapter::new();
    let store = Arc::new(InMemoryStore::new());

    let key = Key::new("scheduler");
    let mut generator = locked_generator(&key, &store, &cache, &clock, &first, &second);
    assert!(messages(&mut generator).is_empty());

    clock.sleep(60).unwrap();
    let mut iterator = generator.get_messages();
    let (_, current) = iterator.next().unwrap().unwrap();
    assert!(same_objects(&[Arc::clone(&first)], &[current]));

    // the lock expires while the worker handles the first message, then
    // the worker stops and restarts
    key.reduce_lifetime(0.0);
    drop(iterator);
    drop(generator);

    let mut restarted = locked_generator(
        &Key::new("scheduler"),
        &store,
        &cache,
        &clock,
        &first,
        &second,
    );
    assert!(same_objects(&[second], &messages(&mut restarted)));
}

#[test]
fn testCheckpointSavedInBrokenLoop() {
    let clock = mock_clock(&make_date_time("22:12:00"));

    let message = create_message(&object("message"), &["22:13:00", "22:14:00", "22:16:00"]);
    let schedule = Schedule::new(None);
    schedule.add([message]).unwrap();

    let cache = ArrayAdapter::new();
    schedule.stateful(cache_of(&cache));
    let checkpoint = Arc::new(Checkpoint::new("dummy", None, Some(cache_of(&cache))));

    let mut scheduler = MessageGenerator::new(
        Arc::clone(&schedule) as Arc<dyn ScheduleProviderInterface>,
        "dummy",
        Some(shared(&clock)),
        Some(Arc::clone(&checkpoint) as Arc<dyn CheckpointInterface>),
    );

    // Warmup. The first run is always returns nothing.
    assert!(messages(&mut scheduler).is_empty());

    clock.sleep(60 + 10).unwrap(); // 22:13:10

    {
        // Message is handled but loop is broken just after
        let mut iterator = scheduler.get_messages();
        iterator.next().unwrap().unwrap();
    }

    assert_eq!(make_date_time("22:13:00"), checkpoint.time());
}

fn checkpointed(
    schedule: &Arc<Schedule>,
    clock: &Arc<MockClock>,
    checkpoint: &Arc<Checkpoint>,
) -> MessageGenerator {
    MessageGenerator::new(
        Arc::clone(schedule) as Arc<dyn ScheduleProviderInterface>,
        "dummy",
        Some(shared(clock)),
        Some(Arc::clone(checkpoint) as Arc<dyn CheckpointInterface>),
    )
}

#[test]
fn testCheckpointSavedInBigBrokenLoop() {
    let clock = mock_clock(&make_date_time("22:15:00"));

    let message = RecurringMessage::every("1 minute", object("message"), None, None).unwrap();
    let schedule = Schedule::new(None);
    schedule.add([message]).unwrap();

    let cache = ArrayAdapter::new();
    schedule.stateful(cache_of(&cache));
    let checkpoint = Arc::new(Checkpoint::new("dummy", None, Some(cache_of(&cache))));

    let mut scheduler = checkpointed(&schedule, &clock, &checkpoint);

    // Warmup. The first run always returns nothing.
    assert!(messages(&mut scheduler).is_empty());
    assert_eq!(make_date_time("22:15:00"), checkpoint.time());

    clock.sleep(60 + 10).unwrap(); // 22:16:10

    assert_eq!(1, messages(&mut scheduler).len());

    clock.sleep(2 * 60).unwrap(); // 22:18:10

    assert_eq!(2, messages(&mut scheduler).len());

    clock.sleep(5 * 60).unwrap(); // 22:23:10

    assert_eq!(5, messages(&mut scheduler).len());

    assert_eq!(make_date_time("22:23:00"), checkpoint.time());
}

#[test]
fn testCheckpointSavedInBigBrokenLoopWithOnlyLastMissed() {
    let clock = mock_clock(&make_date_time("22:15:00"));

    let until = DateInput::from(make_date_time("22:23:00"));
    let message =
        RecurringMessage::every("1 minute", object("message"), None, Some(until)).unwrap();
    let schedule = Schedule::new(None);
    schedule.add([message]).unwrap();

    let cache = ArrayAdapter::new();
    schedule
        .stateful(cache_of(&cache))
        .process_only_last_missed_run(true);
    let checkpoint = Arc::new(Checkpoint::new("dummy", None, Some(cache_of(&cache))));

    let mut scheduler = checkpointed(&schedule, &clock, &checkpoint);

    // Warmup. The first run always returns nothing.
    assert!(messages(&mut scheduler).is_empty());
    assert_eq!(make_date_time("22:15:00"), *clock.now());

    clock.sleep(60 + 10).unwrap(); // 22:16:10
    assert_eq!(1, messages(&mut scheduler).len());

    clock.sleep(2 * 60).unwrap(); // 22:18:10
    assert_eq!(1, messages(&mut scheduler).len());

    clock.sleep(5 * 60).unwrap(); // 22:23:10
    assert_eq!(1, messages(&mut scheduler).len());

    assert_eq!(make_date_time("22:23:10"), *clock.now());
}

#[test]
fn testOnlyLastMissedRunIsProcessedByANewGeneratorAfterARecordedRun() {
    let clock = mock_clock(&make_date_time("22:12:30"));
    let cache = ArrayAdapter::new();
    let message = object("message");
    let create_generator = || {
        let from = DateInput::from(make_date_time("22:12:00"));
        let schedule = Schedule::new(None);
        schedule
            .add([
                RecurringMessage::every("1 minute", Arc::clone(&message), Some(from), None)
                    .unwrap(),
            ])
            .unwrap();
        schedule
            .stateful(cache_of(&cache))
            .process_only_last_missed_run(true);
        generator(&schedule, &clock)
    };
    let get_run_times = |generator: &mut MessageGenerator| -> Vec<String> {
        generator
            .get_messages()
            .map(|item| item.unwrap().0.triggered_at.format("H:i"))
            .collect()
    };

    let mut generator = create_generator();
    assert_eq!(get_run_times(&mut generator), Vec::<String>::new());
    clock.sleep(31).unwrap();
    assert_eq!(vec!["22:13"], get_run_times(&mut generator));

    clock.sleep(60).unwrap();
    assert_eq!(vec!["22:14"], get_run_times(&mut create_generator()));

    clock.sleep(3 * 60).unwrap();
    let mut generator = create_generator();
    assert_eq!(vec!["22:17"], get_run_times(&mut generator));

    clock.sleep(3 * 60).unwrap();
    assert_eq!(vec!["22:20"], get_run_times(&mut generator));

    clock.sleep(10).unwrap();
    assert_eq!(get_run_times(&mut create_generator()), Vec::<String>::new());
}

#[test]
fn testCheckpointWithMultipleRecurringMessagesAtSameTriggerTime() {
    let clock = mock_clock(&make_date_time("22:12:00"));

    let first = object("first");
    let second = object("second");
    let cache = ArrayAdapter::new();
    let make_schedule = || {
        let schedule = Schedule::new(None);
        schedule
            .add([
                RecurringMessage::every("30 seconds", Arc::clone(&first), None, None).unwrap(),
                RecurringMessage::every("30 seconds", Arc::clone(&second), None, None).unwrap(),
            ])
            .unwrap();
        schedule.stateful(cache_of(&cache));
        schedule
    };

    // First MessageGenerator instance: simulates the first
    // messenger:consume process.
    let first_schedule = make_schedule();
    let mut first_generator = checkpointed(
        &first_schedule,
        &clock,
        &Arc::new(Checkpoint::new("dummy", None, Some(cache_of(&cache)))),
    );

    // Warmup.
    assert!(messages(&mut first_generator).is_empty());

    // Both messages are due at 22:12:30; the consumer stops after yielding
    // only the first (mimics "messenger:consume --limit 1" or any early
    // loop break).
    clock.sleep(30).unwrap();
    let mut yielded = Vec::new();
    if let Some(item) = first_generator.get_messages().next() {
        yielded.push(item.unwrap().1);
    }
    assert!(same_objects(&[Arc::clone(&first)], &yielded));

    // Next messenger:consume process: same checkpoint cache, fresh
    // in-memory state.
    let second_schedule = make_schedule();
    let mut second_generator = checkpointed(
        &second_schedule,
        &clock,
        &Arc::new(Checkpoint::new("dummy", None, Some(cache_of(&cache)))),
    );

    // The "second" message at 22:12:30 was never yielded. It must be
    // picked up now instead of being silently dropped to the next interval
    // at 22:13:00.
    assert!(same_objects(&[second], &messages(&mut second_generator)));
}

#[rstest]
fn testNothingIsDispatchedWhileStateCannotBeSaved(
    #[values("readonly", "dead")] failure: &'static str,
) {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let cache = Arc::new(FlakyAdapter::default());
    let message = object("message");
    let create_generator = || {
        let schedule = Schedule::new(None);
        schedule
            .add([RecurringMessage::every("1 minute", Arc::clone(&message), None, None).unwrap()])
            .unwrap();
        schedule.stateful(StateCache::Pool(Arc::clone(&cache) as _));
        generator(&schedule, &clock)
    };

    let mut generator = create_generator();
    assert!(messages(&mut generator).is_empty());
    clock.sleep(60.5).unwrap();
    assert!(same_objects(
        &[Arc::clone(&message)],
        &messages(&mut generator)
    ));

    // readonly: the cache still serves the last saved state, dead: it
    // cannot be read either
    cache.set_failure(Some(failure));

    // The worker dies and gets restarted over and over while the cache
    // cannot save the state
    for _ in 0..3 {
        clock.sleep(60).unwrap();
        let (dispatched, error) = messages_until_failure(&mut generator);
        let error = error.expect("The generator must fail while the state cannot be saved.");
        assert_eq!(error.class(), &Class::Runtime);
        assert!(dispatched.is_empty());
        generator = create_generator();
    }

    // Once the state can be saved again, the missed runs are dispatched
    // once
    cache.set_failure(None);
    let m = || Arc::clone(&message);
    assert!(same_objects(&[m(), m(), m()], &messages(&mut generator)));
    clock.sleep(60).unwrap();
    assert!(same_objects(&[m()], &messages(&mut generator)));
}

#[test]
fn testRunIsDispatchedAgainWhenStateCannotBeSavedAfterDispatching() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let cache = Arc::new(FlakyAdapter::default());
    let message = object("message");
    let create_generator = || {
        let schedule = Schedule::new(None);
        schedule
            .add([RecurringMessage::every("1 minute", Arc::clone(&message), None, None).unwrap()])
            .unwrap();
        schedule.stateful(StateCache::Pool(Arc::clone(&cache) as _));
        generator(&schedule, &clock)
    };
    let mut dispatched: Vec<Object> = Vec::new();
    let consume_until_failure = |generator: &mut MessageGenerator, dispatched: &mut Vec<Object>| {
        let (messages, error) = messages_until_failure(generator);
        dispatched.extend(messages);
        let error = error.expect("The generator must fail when the state cannot be saved.");
        assert_eq!(error.class(), &Class::Runtime);
    };

    let mut generator = create_generator();
    assert!(messages(&mut generator).is_empty());
    clock.sleep(60.5).unwrap();

    // The save in acquire() succeeds, the one after the dispatched message
    // fails: the run was dispatched but not recorded
    cache.set_save_results(&[true, false]);
    consume_until_failure(&mut generator, &mut dispatched);
    let m = || Arc::clone(&message);
    assert!(same_objects(&[m()], &dispatched));

    // A flapping cache lets the restarted worker load the outdated state
    // and dispatch the run again before failing again
    cache.set_save_results(&[true, false]);
    consume_until_failure(&mut create_generator(), &mut dispatched);
    assert!(same_objects(&[m(), m()], &dispatched));

    // A cache that keeps failing stops the restarted workers before they
    // dispatch anything
    for _ in 0..3 {
        cache.set_save_results(&[false]);
        consume_until_failure(&mut create_generator(), &mut dispatched);
        assert!(same_objects(&[m(), m()], &dispatched));
        clock.sleep(60).unwrap();
    }
}

#[test]
fn testRunIsDispatchedWhenStateIsLostWhileWorkerIsRunning() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let cache = ArrayAdapter::new();
    let message = object("message");
    let schedule = Schedule::new(None);
    schedule
        .add([RecurringMessage::every("1 minute", Arc::clone(&message), None, None).unwrap()])
        .unwrap();
    schedule.stateful(cache_of(&cache));
    let mut generator = generator(&schedule, &clock);

    assert!(messages(&mut generator).is_empty());
    clock.sleep(60.5).unwrap();
    assert!(same_objects(
        &[Arc::clone(&message)],
        &messages(&mut generator)
    ));

    psr_cache::CacheItemPoolInterface::clear(&cache);
    clock.sleep(60).unwrap();
    assert!(same_objects(
        &[Arc::clone(&message)],
        &messages(&mut generator)
    ));
    clock.sleep(60).unwrap();
    assert!(same_objects(&[message], &messages(&mut generator)));
}

#[test]
fn testCronWithoutTimezoneKeepsTheClockTimezoneAfterARestart() {
    let clock = mock_clock_in("2026-11-09 00:00:00", "UTC");
    let cache = ArrayAdapter::new();
    let nightly = object("nightly");
    let new_york = object("new_york");
    let schedule = Schedule::new(None);
    schedule
        .add([
            RecurringMessage::cron("0 2 * * *", Arc::clone(&nightly), None).unwrap(),
            RecurringMessage::cron(
                "0 9 * * *",
                Arc::clone(&new_york),
                Some(TimeZone::Name("America/New_York".to_owned())),
            )
            .unwrap(),
        ])
        .unwrap();
    schedule.stateful(cache_of(&cache));

    let mut generator1 = generator(&schedule, &clock);
    assert!(messages(&mut generator1).is_empty());
    clock.modify("2026-11-09 02:00:30").unwrap();
    assert!(same_objects(
        &[Arc::clone(&nightly)],
        &messages(&mut generator1)
    ));
    clock.modify("2026-11-09 14:00:30").unwrap();
    assert!(same_objects(&[new_york], &messages(&mut generator1)));

    let mut generator2 = generator(&schedule, &clock);
    clock.modify("2026-11-10 02:00:30").unwrap();
    assert!(same_objects(&[nightly], &messages(&mut generator2)));
}

#[test]
fn testMessageAddedAtRuntimeStartsFromNow() {
    let clock = mock_clock_in("2026-11-09 08:00:00", "UTC");
    let daily = object("daily");
    let every_five_minutes = object("every_five_minutes");
    let schedule = Schedule::new(None);
    schedule
        .add([RecurringMessage::cron("0 0 * * *", daily, None).unwrap()])
        .unwrap();

    let mut generator = generator(&schedule, &clock);
    assert!(messages(&mut generator).is_empty());

    clock.modify("2026-11-09 12:00:30").unwrap();
    schedule
        .add([
            RecurringMessage::cron("*/5 * * * *", Arc::clone(&every_five_minutes), None).unwrap(),
        ])
        .unwrap();
    assert!(messages(&mut generator).is_empty());

    clock.modify("2026-11-09 12:05:30").unwrap();
    assert!(same_objects(
        &[every_five_minutes],
        &messages(&mut generator)
    ));
}

#[test]
fn testMessageAddedAtRuntimeStillStartsFromWhenItWasAddedAfterTheScheduleChangesAgain() {
    let clock = mock_clock_in("2026-11-09 08:00:00", "UTC");
    let daily = object("daily");
    let every_five_minutes = object("every_five_minutes");
    let hourly = object("hourly");
    let schedule = Schedule::new(None);
    schedule
        .add([RecurringMessage::cron("0 0 * * *", daily, None).unwrap()])
        .unwrap();

    let mut generator = generator(&schedule, &clock);
    assert!(messages(&mut generator).is_empty());

    clock.modify("2026-11-09 12:00:30").unwrap();
    schedule
        .add([
            RecurringMessage::cron("*/5 * * * *", Arc::clone(&every_five_minutes), None).unwrap(),
        ])
        .unwrap();
    assert!(messages(&mut generator).is_empty());

    clock.modify("2026-11-09 12:02:30").unwrap();
    schedule
        .add([RecurringMessage::cron("0 * * * *", hourly, None).unwrap()])
        .unwrap();
    assert!(messages(&mut generator).is_empty());

    clock.modify("2026-11-09 12:05:30").unwrap();
    assert!(same_objects(
        &[every_five_minutes],
        &messages(&mut generator)
    ));
}

#[test]
fn testMessageAddedAtRuntimeDoesNotRunAgainWhenTheScheduleIsRebuiltInAnotherOrder() {
    let clock = mock_clock_in("2026-11-09 08:00:00", "UTC");
    let daily = RecurringMessage::cron("0 0 * * *", object("daily"), None).unwrap();
    let hourly = RecurringMessage::cron("0 * * * *", object("hourly"), None).unwrap();
    let message = object("every_five_minutes");
    let every_five_minutes =
        RecurringMessage::cron("*/5 * * * *", Arc::clone(&message), None).unwrap();
    let schedule = Schedule::new(None);
    schedule.add([daily.clone()]).unwrap();

    let mut generator = generator(&schedule, &clock);
    assert!(messages(&mut generator).is_empty());

    clock.modify("2026-11-09 12:00:30").unwrap();
    schedule.add([every_five_minutes.clone()]).unwrap();
    assert!(messages(&mut generator).is_empty());

    clock.modify("2026-11-09 12:05:30").unwrap();
    assert!(same_objects(
        &[Arc::clone(&message)],
        &messages(&mut generator)
    ));

    clock.modify("2026-11-09 12:06:30").unwrap();
    schedule
        .clear()
        .add([hourly, daily, every_five_minutes])
        .unwrap();
    assert!(messages(&mut generator).is_empty());

    clock.modify("2026-11-09 12:10:30").unwrap();
    assert!(same_objects(&[message], &messages(&mut generator)));
}

#[test]
fn testThrowsWhenTriggerDoesNotMoveTheRunDateForward() {
    let clock = mock_clock(&make_date_time("22:12:00"));

    let frozen = make_date_time("22:13:00");
    let trigger = StubTrigger::new(move |_| Ok(Some(frozen.clone()))).with_description("frozen");

    let schedule = Schedule::new(None);
    schedule
        .add([RecurringMessage::trigger(trigger.shared(), std_class())])
        .unwrap();
    schedule.stateful(array_cache());

    let mut scheduler = generator(&schedule, &clock);

    // Warmup. The first run always returns nothing.
    assert!(messages(&mut scheduler).is_empty());

    clock.sleep(2 * 60).unwrap();

    let (_, error) = messages_until_failure(&mut scheduler);
    let error = error.expect("a LogicException");
    assert_eq!(error.class(), &Class::Logic);
    assert!(
        error
            .message()
            .contains("The \"frozen\" trigger does not move the run date forward.")
    );
}

#[test]
fn testRestartAfterARunWhenTheClocksGoForward() {
    let clock = mock_clock_in("2027-03-28 01:50:00", "Europe/Paris");
    let nightly = object("nightly");
    let later = object("later");
    let schedule = Schedule::new(None);
    schedule
        .add([
            RecurringMessage::cron("0 3 * * *", Arc::clone(&nightly), None).unwrap(),
            RecurringMessage::cron("30 3 * * *", Arc::clone(&later), None).unwrap(),
        ])
        .unwrap();
    schedule.stateful(array_cache());

    let mut generator1 = generator(&schedule, &clock);
    assert!(messages(&mut generator1).is_empty());
    clock.sleep(630).unwrap(); // 03:00:30 CEST, 02:00 does not exist on that day
    assert!(same_objects(&[nightly], &messages(&mut generator1)));

    let mut generator2 = generator(&schedule, &clock);
    clock.sleep(1800).unwrap();
    assert!(same_objects(&[later], &messages(&mut generator2)));
}

#[rstest]
fn testLosingTheLockStopsTheCurrentMessageProvider(
    #[values(false, true)] release_before_resuming: bool,
) {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let first = object("first");
    let second = object("second");
    let provider: MessageProvider = Arc::new(StaticMessageProvider::new(
        vec![Arc::clone(&first), Arc::clone(&second)],
        "batch",
        "",
    ));
    let cache = ArrayAdapter::new();
    let store = Arc::new(InMemoryStore::new());
    let create_generator = |key: &Key| {
        let schedule = Schedule::new(None);
        schedule
            .add([RecurringMessage::every("1 minute", Arc::clone(&provider), None, None).unwrap()])
            .unwrap();
        let store = Arc::clone(&store) as Arc<dyn PersistingStoreInterface>;
        schedule
            .lock(Arc::new(Lock::new(key.clone(), store, Some(300.0), true))
                as Arc<dyn LockInterface>);
        schedule.stateful(cache_of(&cache));
        generator(&schedule, &clock)
    };

    let key = Key::new("scheduler");
    let mut worker = create_generator(&key);
    let mut other = create_generator(&Key::new("scheduler"));
    assert!(messages(&mut worker).is_empty());

    clock.sleep(60).unwrap();
    let mut iterator = worker.get_messages();
    let (_, current) = iterator.next().unwrap().unwrap();
    assert!(same_objects(&[Arc::clone(&first)], &[current]));

    store.delete(&key).unwrap();
    key.reduce_lifetime(0.0);
    assert!(same_objects(&[first, second], &messages(&mut other)));

    // `$other = null`
    let other = (!release_before_resuming).then_some(other);
    assert!(iterator.next().is_none());
    drop(other);
}

/// A schedule of messages that run every `seconds`.
fn schedule_every(seconds: i64, list: &[&Object]) -> Arc<Schedule> {
    let schedule = Schedule::new(None);
    schedule
        .add(list.iter().map(|message| {
            RecurringMessage::every(seconds, Arc::clone(message), None, None).unwrap()
        }))
        .unwrap();
    schedule
}

/// `createGenerator($clock, $cache, ...$messages)`.
fn create_generator(
    clock: &Arc<MockClock>,
    cache: &ArrayAdapter,
    list: &[&Object],
) -> MessageGenerator {
    let schedule = schedule_every(60, list);
    schedule.stateful(cache_of(cache));
    generator(&schedule, clock)
}

/// `$generator->getMessages()->current()`: the first message, and the
/// PHP generator is destroyed.
fn first_message(generator: &mut MessageGenerator) -> Object {
    generator.get_messages().next().unwrap().unwrap().1
}

fn assert_messages(expected: &[&Object], actual: &[Object]) {
    let expected: Vec<Object> = expected.iter().map(|o| Arc::clone(o)).collect();
    assert!(same_objects(&expected, actual), "{actual:?}");
}

#[test]
fn testScheduleChangeKeepsPendingMessagesAtTheSameTime() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let (first, second) = (object("1"), object("2"));
    let schedule = schedule_every(30, &[&first, &second]);
    let mut generator = generator(&schedule, &clock);
    assert!(messages(&mut generator).is_empty());

    clock.sleep(30).unwrap();
    assert_messages(&[&first], &[first_message(&mut generator)]);

    schedule
        .add([RecurringMessage::every(30, object("3"), None, None).unwrap()])
        .unwrap();
    assert_messages(&[&second], &messages(&mut generator));
}

#[test]
fn testRemovingAMessageKeepsPendingMessagesAtTheSameTime() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let (first, second, third) = (object("1"), object("2"), object("3"));
    let schedule = schedule_every(30, &[&first, &second, &third]);
    let recurring_message = schedule.get_recurring_messages()[0].clone();
    let mut generator = generator(&schedule, &clock);
    assert!(messages(&mut generator).is_empty());

    clock.sleep(30).unwrap();
    assert_messages(&[&first], &[first_message(&mut generator)]);

    schedule.remove(&recurring_message);
    assert_messages(&[&second, &third], &messages(&mut generator));
}

#[rstest]
fn testInterruptedStaticBatchResumesAtTheNextMessage(#[values(false, true)] restart: bool) {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let batch = vec![std_class(), std_class(), std_class()];
    let provider: MessageProvider =
        Arc::new(StaticMessageProvider::new(batch.clone(), "batch", ""));
    let schedule = Schedule::new(None);
    schedule.stateful(array_cache());
    schedule
        .add([RecurringMessage::every(60, provider, None, None).unwrap()])
        .unwrap();
    let mut worker = generator(&schedule, &clock);
    assert!(messages(&mut worker).is_empty());
    clock.sleep(60).unwrap();

    for message in &batch {
        assert_messages(&[message], &[first_message(&mut worker)]);
        if restart {
            worker = generator(&schedule, &clock);
        }
    }

    assert!(messages(&mut worker).is_empty());
    clock.sleep(60).unwrap();
    assert!(same_objects(&batch, &messages(&mut worker)));
}

#[test]
fn testRestartWithReorderedMessagesSkipsAllCompletedRuns() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let cache = ArrayAdapter::new();
    let (a, b, c) = (object("1"), object("2"), object("3"));

    let mut generator = create_generator(&clock, &cache, &[&a, &b, &c]);
    assert!(messages(&mut generator).is_empty());
    clock.sleep(60).unwrap();
    assert_messages(&[&a], &[first_message(&mut generator)]);
    let mut generator = create_generator(&clock, &cache, &[&b, &a, &c]);
    assert_messages(&[&b], &[first_message(&mut generator)]);
    let mut generator = create_generator(&clock, &cache, &[&c, &b, &a]);
    assert_messages(&[&c], &messages(&mut generator));
}

#[test]
fn testRestartWithNewMessagesDoesNotRepeatTheLastRuns() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let cache = ArrayAdapter::new();
    let (a, b, first, last) = (object("1"), object("2"), object("3"), object("4"));

    let mut generator = create_generator(&clock, &cache, &[&a, &b]);
    assert!(messages(&mut generator).is_empty());
    clock.sleep(60).unwrap();
    assert_messages(&[&a, &b], &messages(&mut generator));

    clock.sleep(10).unwrap();
    let mut generator = create_generator(&clock, &cache, &[&first, &a, &b, &last]);
    assert!(messages(&mut generator).is_empty());
    clock.sleep(50).unwrap();
    assert_messages(&[&first, &a, &b, &last], &messages(&mut generator));
}

#[test]
fn testInterruptedRunResumesFromAnIndexOnlyCheckpoint() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let cache = ArrayAdapter::new();
    let (a, b, c) = (object("1"), object("2"), object("3"));
    let checkpoint = Checkpoint::new("scheduler_checkpoint_dummy", None, Some(cache_of(&cache)));
    checkpoint.acquire(&shared(&clock).now()).unwrap();
    clock.sleep(60).unwrap();
    checkpoint.save(&shared(&clock).now(), 0).unwrap();

    let mut generator = create_generator(&clock, &cache, &[&a, &b, &c]);
    assert_messages(&[&b], &[first_message(&mut generator)]);
    let mut generator = create_generator(&clock, &cache, &[&a, &b, &c]);
    assert_messages(&[&c], &messages(&mut generator));
}

#[test]
fn testWorkerTakingOverDoesTheRunsLeftAtTheCheckpoint() {
    let clock = mock_clock(&make_date_time("22:12:00"));
    let cache = ArrayAdapter::new();
    let (a, b) = (object("1"), object("2"));

    let mut worker = create_generator(&clock, &cache, &[&a, &b]);
    let mut other_worker = create_generator(&clock, &cache, &[&a, &b]);
    assert!(messages(&mut worker).is_empty());
    assert!(messages(&mut other_worker).is_empty());

    clock.sleep(60).unwrap();
    assert_messages(&[&a, &b], &messages(&mut worker));
    clock.sleep(60).unwrap();
    assert_messages(&[&a], &[first_message(&mut worker)]);
    assert_messages(&[&b], &messages(&mut other_worker));
}
