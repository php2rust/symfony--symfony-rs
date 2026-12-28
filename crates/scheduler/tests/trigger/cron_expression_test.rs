//! The next run dates of cron expressions, against the vectors recorded
//! from dragonmantank/cron-expression (`scripts/record.sh scheduler-cron`,
//! `tests/data/cron.json`), as `CronExpressionTrigger` asks for them.
//!
//! The port uses the croner crate (owner's choice, PLAN.md). Two groups of
//! recorded PHP answers are not reproduced and are pinned here as known
//! differences (PLAN.md "Decisions for the owner"): after a fall-back
//! transition dragonmantank can answer a time before the start (01:10-05:00
//! gives 01:00-05:00), and it reads `LW` (last weekday) wrongly.
//!
//! Upstream: none

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_rustfony_scheduler::exception::Class;
use php2rs_rustfony_scheduler::trigger::CronExpression;
use serde_json::Value as Json;

/// Expressions, runs (timestamps) and zone arguments (`-` for none, `*`
/// for any) where the recorded PHP answer is not reproduced.
const KNOWN_DIFFERENCES: &[(&str, &str, &str)] = &[
    ("0 * * * *", "1793509800.000000", "-"),
    ("0 * * * *", "1793509800.000000", "America/New_York"),
    ("@hourly", "1793509800.000000", "-"),
    ("@hourly", "1793509800.000000", "America/New_York"),
    ("5-10 * * * *", "1793509800.000000", "-"),
    ("5-10 * * * *", "1793509800.000000", "America/New_York"),
    ("30 2 * * *", "1793509800.000000", "-"),
    ("30 2 * * *", "1793509800.000000", "America/New_York"),
    ("30 3 * * *", "1792891200.000000", "-"),
    ("0 0 LW * *", "1704103200.000000", "*"),
    ("0 0 LW * *", "1709164770.500000", "*"),
    ("0 0 LW * *", "1772953199.000000", "*"),
    ("0 0 LW * *", "1774745400.000000", "*"),
    ("0 0 LW * *", "1784086496.789000", "*"),
    ("0 0 LW * *", "1793509800.000000", "*"),
];

fn is_known_difference(expression: &str, run: &str, zone: Option<&str>) -> bool {
    KNOWN_DIFFERENCES
        .iter()
        .any(|&(e, r, z)| e == expression && r == run && (z == "*" || z == zone.unwrap_or("-")))
}

fn cases() -> Vec<Json> {
    let text = include_str!("../data/cron.json");
    serde_json::from_str::<Json>(text)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn next_run_dates_match_php() {
    let cases = cases();
    let mut failures = Vec::new();
    let mut checked = 0;
    let mut known = 0;
    for case in &cases {
        let expression = case[0].as_str().unwrap();
        let Some(run) = case[1].as_array() else {
            continue;
        };
        let zone = case[2].as_str();
        let Some(expected) = case[3].as_str() else {
            panic!("unexpected error case {case}");
        };
        let timestamp = run[0].as_str().unwrap();
        let zone_of_run = DateTimeZone::new(run[1].as_str().unwrap()).unwrap();
        let run = DateTimeImmutable::create_from_format("U.u", timestamp, None)
            .unwrap()
            .set_timezone(&zone_of_run);
        let next = CronExpression::new(expression)
            .and_then(|cron| cron.get_next_run_date(&run, zone))
            .unwrap();
        let text = next.format("Y-m-d H:i:s.u P e");
        checked += 1;
        if is_known_difference(expression, timestamp, zone) {
            known += 1;
            // Pinned: not PHP's answer, but a time after the start.
            if text == expected
                || next.format("U").parse::<f64>().unwrap() <= timestamp.parse::<f64>().unwrap()
            {
                failures.push(format!("{case}: known difference now gives {text}"));
            }
        } else if text != expected {
            failures.push(format!("{case}: {text}"));
        }
    }
    assert_eq!((checked, known), (840, 27));
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn invalid_expressions_match_php() {
    for case in cases().iter().filter(|c| c[1].is_null()) {
        let expression = case[0].as_str().unwrap();
        let error = CronExpression::new(expression).unwrap_err();
        assert_eq!(error.class(), &Class::InvalidArgument, "{case}");
        assert_eq!(error.message(), case[3][2].as_str().unwrap(), "{case}");
    }
}
