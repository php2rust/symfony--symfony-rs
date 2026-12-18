//! Upstream: symfony/microsoft-teams-notifier Tests/Section/Field/ActivityTest.php

use php_value::Value;
use symfony_microsoft_teams_notifier::section::field::Activity;

use crate::{assert_same, entry};

#[test]
fn testImage() {
    let value = "https://symfony.com/logo.png";
    let field = Activity::new().image(value);

    assert_same(
        &Value::from(value),
        &entry(&field.to_array(), "activityImage"),
    );
}

#[test]
fn testTitle() {
    let value = "Symfony is great!";
    let field = Activity::new().title(value);

    assert_same(
        &Value::from(value),
        &entry(&field.to_array(), "activityTitle"),
    );
}

#[test]
fn testSubtitle() {
    let value = "I am a subtitle!";
    let field = Activity::new().subtitle(value);

    assert_same(
        &Value::from(value),
        &entry(&field.to_array(), "activitySubtitle"),
    );
}

#[test]
fn testText() {
    let value = "Text goes here";
    let field = Activity::new().text(value);

    assert_same(
        &Value::from(value),
        &entry(&field.to_array(), "activityText"),
    );
}
