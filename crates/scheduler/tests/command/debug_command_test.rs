//! Port of Tests/Command/DebugCommandTest.php.
//!
//! Upstream: symfony/scheduler Tests/Command/DebugCommandTest.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_scheduler::command::{DebugCommand, Schedules};
use php2rs_rustfony_scheduler::generator::StateCache;
use php2rs_rustfony_scheduler::trigger::CallbackTrigger;
use php2rs_rustfony_scheduler::{RecurringMessage, Schedule, ScheduleProviderInterface};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_cache_contracts::CacheInterface;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::support::{date, std_class};

/// The `ServiceProviderInterface` mock with one schedule.
fn schedules(schedule: &Arc<Schedule>) -> Schedules {
    vec![(
        "schedule_name".to_owned(),
        Arc::clone(schedule) as Arc<dyn ScheduleProviderInterface>,
    )]
}

fn display(schedules: Schedules, input: PhpArray) -> String {
    display_with_clock(schedules, input, None)
}

fn display_with_clock(
    schedules: Schedules,
    input: PhpArray,
    clock: Option<Arc<dyn PsrClockInterface>>,
) -> String {
    let command = DebugCommand::command(schedules, clock).unwrap();
    let mut tester = CommandTester::new(command);

    tester
        .execute(
            input,
            ExecuteOptions {
                decorated: Some(false),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();

    tester.get_display(true).unwrap()
}

fn assert_matches(pattern: &str, display: &str) {
    let pattern = Pcre::new(pattern.as_bytes()).unwrap();
    assert!(pattern.is_match(display.as_bytes()).unwrap(), "{display}");
}

/// `\w{3}, \d{1,2} \w{3} \d{4} \d{2}:\d{2}:\d{2} (\+|-)\d{4}`.
const DATE: &str = r"\w{3}, \d{1,2} \w{3} \d{4} \d{2}:\d{2}:\d{2} (\+|-)\d{4}";

fn callback(description: &str, next: Option<&'static str>) -> RecurringMessage {
    RecurringMessage::trigger(
        Arc::new(CallbackTrigger::new(
            move |run: &DateTimeImmutable| match next {
                Some(modifier) => Ok(Some(run.modify(modifier).unwrap())),
                None => Ok(None),
            },
            Some(description),
        )),
        std_class(),
    )
}

fn every(frequency: &str) -> RecurringMessage {
    RecurringMessage::every(frequency, std_class(), None, None).unwrap()
}

#[test]
fn testExecuteWithoutSchedules() {
    let display = display(Vec::new(), PhpArray::new());

    let display = Pcre::new(b"/ +$/m")
        .unwrap()
        .replace(display.as_bytes(), b"")
        .unwrap();
    assert_eq!(
        "\nScheduler\n=========\n\n [ERROR] No schedules found.\n\n",
        String::from_utf8_lossy(&display)
    );
}

#[test]
fn testExecuteWithScheduleWithoutTriggerDoesNotDisplayMessage() {
    let schedule = Schedule::new(None);
    schedule.add([callback("test", None)]).unwrap();

    assert_eq!(
        concat!(
            "\n",
            "Scheduler\n",
            "=========\n",
            "\n",
            "schedule_name\n",
            "-------------\n",
            "\n",
            " --------- ---------- ------------- ------------- \n",
            "  Trigger   Provider   Next Run On   Next Run In  \n",
            " --------- ---------- ------------- ------------- \n",
            "\n",
        ),
        display(schedules(&schedule), PhpArray::new())
    );
}

#[test]
fn testExecuteWithScheduleWithoutTriggerShowingNoNextRunWithAllOption() {
    let schedule = Schedule::new(None);
    schedule.add([callback("test", None)]).unwrap();

    assert_eq!(
        concat!(
            "\n",
            "Scheduler\n",
            "=========\n",
            "\n",
            "schedule_name\n",
            "-------------\n",
            "\n",
            " --------- ---------- ------------- ------------- \n",
            "  Trigger   Provider   Next Run On   Next Run In  \n",
            " --------- ---------- ------------- ------------- \n",
            "  test      stdClass   -             -            \n",
            " --------- ---------- ------------- ------------- \n",
            "\n",
        ),
        display(schedules(&schedule), php_array!["--all" => true])
    );
}

#[test]
fn testExecuteWithSchedule() {
    let schedule = Schedule::new(None);
    schedule.add([every("first day of next month")]).unwrap();

    assert_matches(
        &format!(
            concat!(
                "/\n",
                "Scheduler\n",
                "=========\n",
                "\n",
                "schedule_name\n",
                "-------------\n",
                "\n",
                " ------------------------------- ---------- --------------------------------- ------------- \n",
                "  Trigger                         Provider   Next Run On                       Next Run In  \n",
                " ------------------------------- ---------- --------------------------------- ------------- \n",
                "  every first day of next month   stdClass   {}   [^\\n]+  \n",
                " ------------------------------- ---------- --------------------------------- ------------- \n",
                "\n/",
            ),
            DATE
        ),
        &display(schedules(&schedule), PhpArray::new()),
    );
}

fn sorting(rows: [&str; 3]) -> String {
    let mut pattern = String::from(concat!(
        "/\n",
        "Scheduler\n",
        "=========\n",
        "\n",
        "schedule_name\n",
        "-------------\n",
        "\n",
        " ----------------- ---------- --------------------------------- ------------- \n",
        "  Trigger           Provider   Next Run On                       Next Run In  \n",
        " ----------------- ---------- --------------------------------- ------------- \n",
    ));
    for row in rows {
        let minutes = row.trim_start_matches("every ").chars().next().unwrap();
        writeln!(pattern, "  {row}stdClass   {DATE}   {minutes} min        ").unwrap();
    }
    pattern.push_str(
        " ----------------- ---------- --------------------------------- ------------- \n\n/",
    );
    pattern
}

#[rstest]
#[case::Not_sorted_results(false, sorting(["every 3 minutes   ", "every 1 minute    ", "every 2 minutes   "]))]
#[case::Sorted_results(true, sorting(["every 1 minute    ", "every 2 minutes   ", "every 3 minutes   "]))]
fn testExecuteWithScheduleAndSortOption(#[case] sorted: bool, #[case] expected: String) {
    let schedule = Schedule::new(None);
    schedule
        .add([every("3 minutes"), every("1 minute"), every("2 minutes")])
        .unwrap();

    assert_matches(
        &expected,
        &display(schedules(&schedule), php_array!["--sort" => sorted]),
    );
}

#[test]
fn testExecuteWithSortAndAllListsNullNextRunFirst() {
    let schedule = Schedule::new(None);
    schedule
        .add([
            every("2 minutes"),
            callback("terminated", None),
            every("1 minute"),
        ])
        .unwrap();

    assert_matches(
        &format!(
            concat!(
                "/\n",
                "Scheduler\n",
                "=========\n",
                "\n",
                "schedule_name\n",
                "-------------\n",
                "\n",
                " ----------------- ---------- --------------------------------- ------------- \n",
                "  Trigger           Provider   Next Run On                       Next Run In  \n",
                " ----------------- ---------- --------------------------------- ------------- \n",
                "  terminated        stdClass   -                                 -            \n",
                "  every 1 minute    stdClass   {date}   1 min        \n",
                "  every 2 minutes   stdClass   {date}   2 min        \n",
                " ----------------- ---------- --------------------------------- ------------- \n",
                "\n/",
            ),
            date = DATE
        ),
        &display(
            schedules(&schedule),
            php_array!["--sort" => true, "--all" => true],
        ),
    );
}

#[test]
fn testExecuteWithSortPreservesInsertionOrderOnTies() {
    let schedule = Schedule::new(None);
    schedule
        .add([
            callback("first", Some("+1 minute")),
            callback("second", Some("+1 minute")),
            callback("third", Some("+1 minute")),
        ])
        .unwrap();

    let display = display(schedules(&schedule), php_array!["--sort" => true]);
    let first_pos = display.find("first").unwrap();
    let second_pos = display.find("second").unwrap();
    let third_pos = display.find("third").unwrap();

    assert!(first_pos < second_pos);
    assert!(second_pos < third_pos);
}

#[test]
fn testExecuteWithStatefulScheduleUsesStoredCheckpoint() {
    let cache = ArrayAdapter::new();
    let checkpoint_time = DateTimeImmutable::new("2024-01-15 10:00:00 UTC", None).unwrap();
    let state = Value::Array(php_array![
        Value::new_object(checkpoint_time.clone()),
        0,
        Value::new_object(checkpoint_time)
    ]);
    cache
        .get(
            b"scheduler_checkpoint_schedule_name",
            &mut |_, _| Ok(state.clone()),
            None,
            &mut PhpArray::new(),
        )
        .unwrap();

    let schedule = Schedule::new(None);
    schedule.stateful(StateCache::Pool(Arc::new(cache)));
    schedule.add([every("1 hour")]).unwrap();

    let display = display(schedules(&schedule), PhpArray::new());
    assert!(display.contains("stateful"), "{display}");
    // "every 1 hour" seeded with checkpoint 2024-01-15 10:00:00 UTC ⇒ next run 11:00:00 UTC, not "now + 1h"
    assert!(
        display.contains("Mon, 15 Jan 2024 11:00:00 +0000"),
        "{display}"
    );
    // the run is long overdue, so the remaining time is negative and measured from now, not from the checkpoint
    assert_matches(r"/Mon, 15 Jan 2024 11:00:00 \+0000\s+-\d+ y,/", &display);
}

#[test]
fn testExecuteRendersTheTimeUntilTheNextRun() {
    let schedule = Schedule::new(None);
    schedule.add([every("1 hour")]).unwrap();

    let display = display(
        schedules(&schedule),
        php_array!["--date" => "2026-08-15 12:00:00 UTC"],
    );

    assert!(display.contains("Next Run In"), "{display}");
    assert_matches(r"/Sat, 15 Aug 2026 13:00:00 \+0000\s+1 h\s/", &display);
}

#[test]
fn testExecuteRendersSubSecondsAsFractionalSeconds() {
    let schedule = Schedule::new(None);
    schedule
        .add([RecurringMessage::every(
            "1 hour",
            std_class(),
            Some(date("2026-08-15 12:00:00 UTC").into()),
            None,
        )
        .unwrap()])
        .unwrap();

    let display = display(
        schedules(&schedule),
        php_array!["--date" => "2026-08-15 12:00:00.25 UTC"],
    );

    assert_matches(
        r"/Sat, 15 Aug 2026 13:00:00 \+0000\s+59 min, 59.75 s\s/",
        &display,
    );
}

/// The next run at `next_run`, in one hour.
fn assert_runs_in_one_hour(next_run: &str, display: &str) {
    let date = date(next_run).format("r").replace('+', r"\+");
    assert_matches(&format!(r"/{date}\s+1 h\s/"), display);
}

#[rstest]
#[case::now(PhpArray::new(), "2030-01-01 07:00:00")]
#[case::relative_date(php_array!["--date" => "+1 day"], "2030-01-02 07:00:00")]
fn testExecuteResolvesTheDateWithTheClock(#[case] input: PhpArray, #[case] next_run: &str) {
    let _clock =
        php2rs_compatibility_tools::value::clock::mock(date("2030-01-01 06:00:00").get_timestamp());

    let schedule = Schedule::new(None);
    schedule.add([every("1 hour")]).unwrap();

    assert_runs_in_one_hour(next_run, &display(schedules(&schedule), input));
}

#[rstest]
#[case::now(PhpArray::new(), "2030-01-01 07:00:00")]
#[case::relative_date(php_array!["--date" => "+1 day"], "2030-01-02 07:00:00")]
fn testExecuteResolvesTheDateWithTheGivenClock(#[case] input: PhpArray, #[case] next_run: &str) {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("2020-01-01 00:00:00").unwrap();

    let schedule = Schedule::new(None);
    schedule.add([every("1 hour")]).unwrap();

    let clock = MockClock::new("2030-01-01 06:00:00", None).unwrap();
    assert_runs_in_one_hour(
        next_run,
        &display_with_clock(schedules(&schedule), input, Some(Arc::new(clock))),
    );
}

#[test]
fn testExecuteWithStatefulScheduleWithoutCheckpointFallsBackToNow() {
    // Stateful schedule but no checkpoint stored yet ⇒ command must not mention "stateful" and use "now".
    let schedule = Schedule::new(None);
    schedule.stateful(StateCache::Pool(Arc::new(ArrayAdapter::new())));
    schedule.add([every("1 hour")]).unwrap();

    let display = display(schedules(&schedule), PhpArray::new());
    assert!(!display.contains("stateful"), "{display}");
    assert_matches(&format!("/every 1 hour\\s+stdClass\\s+{DATE}/"), &display);
}
