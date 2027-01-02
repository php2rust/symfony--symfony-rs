//! DateHeaderTest.php at symfony/mime v8.2.3. A mutable `\DateTime` is a
//! `php2rs_compatibility_tools::date::DateTime` here; the header takes its value (`get()`), as
//! PHP's `DateTimeImmutable::createFromInterface()`.
//!
//! Upstream: symfony/mime Tests/Header/DateHeaderTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_rustfony_mime::header::{DateHeader, HeaderBody};

use super::{text, to_string};

fn date(string: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(string, None).unwrap()
}

#[test]
fn testGetDateTime() {
    let date_time = DateTimeImmutable::now();
    let header = DateHeader::new("Date", date_time.clone()).unwrap();
    assert_eq!(&date_time, header.get_date_time());
}

#[test]
fn testDateTimeCanBeSetBySetter() {
    let mut header = DateHeader::new("Date", DateTimeImmutable::now()).unwrap();
    let date_time = DateTimeImmutable::now();
    header.set_date_time(date_time.clone());
    assert_eq!(&date_time, header.get_date_time());
}

#[test]
fn testDateTimeIsConvertedToImmutable() {
    let date_time = DateTime::new(DateTimeImmutable::now());
    let header = DateHeader::new("Date", date_time.get()).unwrap();
    assert_eq!(
        date_time.get().format("U"),
        header.get_date_time().format("U")
    );
    assert_eq!(
        date_time.get().format("e"),
        header.get_date_time().format("e")
    );
}

#[test]
fn testDateTimeIsImmutable() {
    let date_time = DateTime::new(date("2000-01-01 12:00:00 Europe/Berlin"));
    let header = DateHeader::new("Date", date_time.get()).unwrap();
    date_time.modify("2002-02-02").unwrap();
    assert_eq!(
        "Sat, 01 Jan 2000 12:00:00 +0100",
        header.get_date_time().format("r")
    );
    assert_eq!(
        "Sat, 01 Jan 2000 12:00:00 +0100",
        to_string(header.get_body_as_string())
    );
}

#[test]
fn testDateTimeIsConvertedToRfc2822Date() {
    let date_time = date("2000-01-01 12:00:00 Europe/Berlin");
    let mut header = DateHeader::new("Date", date_time.clone()).unwrap();
    header.set_date_time(date_time);
    assert_eq!(
        "Sat, 01 Jan 2000 12:00:00 +0100",
        to_string(header.get_body_as_string())
    );
}

#[test]
fn testSetBody() {
    let date_time = DateTimeImmutable::now();
    let mut header = DateHeader::new("Date", date_time.clone()).unwrap();
    header
        .set_body(HeaderBody::Date(date_time.clone()))
        .unwrap();
    assert_eq!(
        date_time.format("r"),
        text(header.get_body_as_string().unwrap())
    );
}

#[test]
fn testGetBody() {
    let date_time = DateTimeImmutable::now();
    let mut header = DateHeader::new("Date", date_time.clone()).unwrap();
    header.set_date_time(date_time.clone());
    assert_eq!(HeaderBody::Date(date_time), header.get_body());
}

#[test]
fn testToString() {
    let date_time = date("2000-01-01 12:00:00 Europe/Berlin");
    let mut header = DateHeader::new("Date", date_time.clone()).unwrap();
    header.set_date_time(date_time);
    assert_eq!(
        "Date: Sat, 01 Jan 2000 12:00:00 +0100",
        to_string(header.to_string())
    );
}
