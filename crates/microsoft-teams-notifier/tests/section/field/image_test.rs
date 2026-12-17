//! Upstream: symfony/microsoft-teams-notifier Tests/Section/Field/ImageTest.php

use php_value::Value;
use symfony_microsoft_teams_notifier::section::field::Image;

use crate::{assert_same, entry};

#[test]
fn testImage() {
    let value = "https://symfony.com/logo.png";
    let field = Image::new().image(value);

    assert_same(&Value::from(value), &entry(&field.to_array(), "image"));
}

#[test]
fn testTitle() {
    let value = "Symfony is great!";
    let field = Image::new().title(value);

    assert_same(&Value::from(value), &entry(&field.to_array(), "title"));
}
