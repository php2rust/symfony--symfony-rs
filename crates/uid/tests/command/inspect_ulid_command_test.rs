//! Port of Symfony\Component\Uid\Tests\Command\InspectUlidCommandTest.php.
//!
//! Upstream: symfony/uid Tests/Command/InspectUlidCommandTest.php

use php2rs_rustfony_uid::command::inspect_ulid_command::InspectUlidCommand;
use symfony_console::tester::command_tester::CommandTester;

use super::Arg::S;
use super::{display, run};

const TABLE: &str = concat!(
    " ---------------------- -------------------------------------- \n",
    "  Label                  Value                                 \n",
    " ---------------------- -------------------------------------- \n",
    "  toBase32 (canonical)   01E439TP9XJZ9RPFH3T1PYBCR8            \n",
    "  toBase58               1BKocMc5BnrVcuq2ti4Eqm                \n",
    "  toRfc4122              0171069d-593d-97d3-8b3e-23d06de5b308  \n",
    "  toHex                  0x0171069d593d97d38b3e23d06de5b308    \n",
    " ---------------------- -------------------------------------- \n",
    "  Time                   2020-03-23 08:58:27.517 UTC           \n",
    " ---------------------- -------------------------------------- \n",
    "\n",
);

#[test]
fn test() {
    let mut tester =
        CommandTester::new(InspectUlidCommand::command().unwrap_or_else(|e| panic!("{e:?}")));

    assert_eq!(1, run(&mut tester, &[("ulid", S("foobar"))]));
    assert!(display(&mut tester).contains("Invalid ULID."));

    for ulid in [
        "01E439TP9XJZ9RPFH3T1PYBCR8",
        "1BKocMc5BnrVcuq2ti4Eqm",
        "0171069d-593d-97d3-8b3e-23d06de5b308",
    ] {
        assert_eq!(0, run(&mut tester, &[("ulid", S(ulid))]), "{ulid}");
        assert_eq!(TABLE, display(&mut tester), "{ulid}");
    }
}
