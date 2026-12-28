//! Upstream: symfony/microsoft-teams-notifier Tests/Section/SectionTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_microsoft_teams_notifier::action::{
    ActionCard, ActionInterface, HttpPostAction, InvokeAddInCommandAction, OpenUriAction,
};
use php2rs_rustfony_microsoft_teams_notifier::section::field::{Activity, Fact, Image};
use php2rs_rustfony_microsoft_teams_notifier::section::{Section, SectionInterface};
use rstest::rstest;

use crate::{assert_count, assert_same, entry, json};

#[test]
fn testTitle() {
    let value = "Symfony is great!";
    let section = Section::new().title(value);

    assert_same(&Value::from(value), &entry(&section.to_array(), "title"));
}

#[test]
fn testText() {
    let value = "Community power is awesome!";
    let section = Section::new().text(value);

    assert_same(&Value::from(value), &entry(&section.to_array(), "text"));
}

#[rstest]
#[case::d0(r#"[{"@type":"ActionCard"}]"#, Box::new(ActionCard::new()))]
#[case::d1(r#"[{"@type":"HttpPOST"}]"#, Box::new(HttpPostAction::new()))]
#[case::d2(
    r#"[{"@type":"InvokeAddInCommand"}]"#,
    Box::new(InvokeAddInCommandAction::new())
)]
#[case::d3(r#"[{"@type":"OpenUri"}]"#, Box::new(OpenUriAction::new()))]
fn testAction(#[case] expected: &str, #[case] action: Box<dyn ActionInterface>) {
    let section = Section::new().action(action.as_ref());

    assert_count(1, &entry(&section.to_array(), "potentialAction"));
    assert_same(
        &json(expected),
        &entry(&section.to_array(), "potentialAction"),
    );
}

#[test]
fn testActivity() {
    let activity = Activity::new()
        .image("https://symfony.com/logo.png")
        .title("Activities")
        .subtitle("for Admins only")
        .text("Hey Symfony!");

    let section = Section::new().activity(&activity);

    assert_same(
        &json(
            r#"{"activityImage":"https://symfony.com/logo.png","activityTitle":"Activities","activitySubtitle":"for Admins only","activityText":"Hey Symfony!"}"#,
        ),
        &Value::Array(section.to_array()),
    );
}

#[test]
fn testImage() {
    let image = Image::new()
        .image("https://symfony.com/logo.png")
        .title("Symfony logo");

    let section = Section::new().image(&image);

    assert_count(1, &entry(&section.to_array(), "images"));
    assert_same(
        &json(r#"[{"image":"https://symfony.com/logo.png","title":"Symfony logo"}]"#),
        &entry(&section.to_array(), "images"),
    );
}

#[test]
fn testFact() {
    let fact = Fact::new().name("Current version").value("5.3");

    let section = Section::new().fact(&fact);

    assert_count(1, &entry(&section.to_array(), "facts"));
    assert_same(
        &json(r#"[{"name":"Current version","value":"5.3"}]"#),
        &entry(&section.to_array(), "facts"),
    );
}

#[test]
fn testMarkdownWithTrue() {
    let action = Section::new().markdown(true);

    assert_same(&Value::Bool(true), &entry(&action.to_array(), "markdown"));
}

#[test]
fn testMarkdownWithFalse() {
    let action = Section::new().markdown(false);

    assert_same(&Value::Bool(false), &entry(&action.to_array(), "markdown"));
}
