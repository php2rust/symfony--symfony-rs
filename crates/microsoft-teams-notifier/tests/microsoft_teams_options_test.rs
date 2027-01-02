//! Upstream: symfony/microsoft-teams-notifier Tests/MicrosoftTeamsOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_microsoft_teams_notifier::MicrosoftTeamsOptions;
use php2rs_rustfony_microsoft_teams_notifier::action::{ActionInterface, OpenUriAction};
use php2rs_rustfony_microsoft_teams_notifier::section::{Section, SectionInterface};
use rstest::rstest;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::Notification;

use crate::{assert_same, entry, json};

/// `new MicrosoftTeamsOptions([$key => $value])`.
fn options_with(key: &str, value: Value) -> symfony_notifier::Result<MicrosoftTeamsOptions> {
    MicrosoftTeamsOptions::new(PhpArray::from_iter([(key, value)]))
}

/// An `InvalidArgumentException` with this message.
#[track_caller]
fn assert_invalid_argument<T: std::fmt::Debug>(result: symfony_notifier::Result<T>, message: &str) {
    let error = result.unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(message, error.message());
}

#[test]
fn testFromNotification() {
    let notification = Notification::new("Subject", &[]);
    notification.content("Content");

    assert_same(
        &json(
            r#"{"title":"Subject","text":"Content","@type":"MessageCard","@context":"https://schema.org/extensions"}"#,
        ),
        &Value::Array(MicrosoftTeamsOptions::from_notification(&notification).to_array()),
    );
}

#[test]
fn testGetRecipientIdReturnsRecipientWhenSetViaConstructor() {
    let recipient = "/webhookb2/foo";
    let options = options_with("recipient_id", Value::from(recipient)).unwrap();

    assert_eq!(Some(recipient.to_owned()), options.recipient_id());
}

#[test]
fn testGetRecipientIdReturnsRecipientWhenSetSetter() {
    let recipient = "/webhookb2/foo";
    let options = MicrosoftTeamsOptions::default()
        .recipient(recipient)
        .unwrap();

    assert_eq!(Some(recipient.to_owned()), options.recipient_id());
}

#[test]
fn testGetRecipientIdReturnsNullIfNotSetViaConstructorAndSetter() {
    let options = MicrosoftTeamsOptions::default();

    assert_eq!(None, options.recipient_id());
}

#[test]
fn testRecipientMethodThrowsIfValueDoesNotMatchRegex() {
    let options = MicrosoftTeamsOptions::default();

    let recipient = "foo";

    assert_invalid_argument(
        options.recipient(recipient),
        &format!(
            "\"{}\" require recipient id format to be \"/webhookb2/{{uuid}}@{{uuid}}/IncomingWebhook/{{id}}/{{uuid}}\", \"{recipient}\" given.",
            MicrosoftTeamsOptions::CLASS
        ),
    );
}

/// The `...ViaConstructor` and `...ViaSetter` tests of one key.
fn assert_option(options: &MicrosoftTeamsOptions, key: &str, expected: &Value) {
    assert_same(expected, &entry(&options.to_array(), key));
}

#[test]
fn testSummaryViaConstructor() {
    let options = options_with("summary", Value::from("My summary")).unwrap();

    assert_option(&options, "summary", &Value::from("My summary"));
}

#[test]
fn testSummaryViaSetter() {
    let options = MicrosoftTeamsOptions::default().summary("My summary");

    assert_option(&options, "summary", &Value::from("My summary"));
}

#[test]
fn testTitleViaConstructor() {
    let options = options_with("title", Value::from("My title")).unwrap();

    assert_option(&options, "title", &Value::from("My title"));
}

#[test]
fn testTitleViaSetter() {
    let options = MicrosoftTeamsOptions::default().title("My title");

    assert_option(&options, "title", &Value::from("My title"));
}

#[test]
fn testTextViaConstructor() {
    let options = options_with("text", Value::from("My text")).unwrap();

    assert_option(&options, "text", &Value::from("My text"));
}

#[test]
fn testTextViaSetter() {
    let options = MicrosoftTeamsOptions::default().text("My text");

    assert_option(&options, "text", &Value::from("My text"));
}

#[rstest]
#[case::d0("#333")]
#[case::d1("#333333")]
#[case::d2("#fff")]
#[case::d3("#ff0000")]
#[case::d4("#FFF")]
#[case::d5("#FF0000")]
fn testThemeColorViaConstructor(#[case] theme_color: &str) {
    let options = options_with("themeColor", Value::from(theme_color)).unwrap();

    assert_option(&options, "themeColor", &Value::from(theme_color));
}

#[rstest]
#[case::d0("#333")]
#[case::d1("#333333")]
#[case::d2("#fff")]
#[case::d3("#ff0000")]
#[case::d4("#FFF")]
#[case::d5("#FF0000")]
fn testThemeColorViaSetter(#[case] theme_color: &str) {
    let options = MicrosoftTeamsOptions::default()
        .theme_color(theme_color)
        .unwrap();

    assert_option(&options, "themeColor", &Value::from(theme_color));
}

#[rstest]
#[case::d0("")]
#[case::d1(" ")]
#[case::d2("red")]
#[case::d3("#1")]
#[case::d4("#22")]
#[case::d5("#4444")]
#[case::d6("#55555")]
fn testThemeColorViaConstructorThrowsInvalidArgumentException(#[case] theme_color: &str) {
    assert_invalid_argument(
        options_with("themeColor", Value::from(theme_color)),
        "MessageCard themeColor must have a valid hex color format.",
    );
}

#[rstest]
#[case::d0("")]
#[case::d1(" ")]
#[case::d2("red")]
#[case::d3("#1")]
#[case::d4("#22")]
#[case::d5("#4444")]
#[case::d6("#55555")]
fn testThemeColorViaSetterThrowsInvalidArgumentException(#[case] theme_color: &str) {
    assert_invalid_argument(
        MicrosoftTeamsOptions::default().theme_color(theme_color),
        "MessageCard themeColor must have a valid hex color format.",
    );
}

#[test]
fn testSectionViaConstructor() {
    let sections = Value::Array(PhpArray::list([Value::Array(Section::new().to_array())]));
    let options = options_with("sections", sections.clone()).unwrap();

    assert_option(&options, "sections", &sections);
}

#[test]
fn testSectionViaSetter() {
    let section = Section::new();
    let options = MicrosoftTeamsOptions::default().section(&section);

    assert_option(
        &options,
        "sections",
        &Value::Array(PhpArray::list([Value::Array(section.to_array())])),
    );
}

#[test]
fn testActionViaConstructor() {
    let actions = Value::Array(PhpArray::list([Value::Array(
        OpenUriAction::new().to_array(),
    )]));
    let options = options_with("potentialAction", actions.clone()).unwrap();

    assert_option(&options, "potentialAction", &actions);
}

#[test]
fn testActionViaSetter() {
    let action = OpenUriAction::new();
    let options = MicrosoftTeamsOptions::default().action(&action).unwrap();

    assert_option(
        &options,
        "potentialAction",
        &Value::Array(PhpArray::list([Value::Array(action.to_array())])),
    );
}

#[test]
fn testActionViaConstructorThrowsIfMaxNumberOfActionsIsReached() {
    let action = Value::Array(OpenUriAction::new().to_array());

    assert_invalid_argument(
        options_with(
            "potentialAction",
            Value::Array(PhpArray::list(std::iter::repeat_n(action, 5))),
        ),
        "MessageCard maximum number of \"potentialAction\" has been reached (4).",
    );
}

#[test]
fn testActionViaSetterThrowsIfMaxNumberOfActionsIsReached() {
    let options = MicrosoftTeamsOptions::default()
        .action(&OpenUriAction::new())
        .unwrap()
        .action(&OpenUriAction::new())
        .unwrap()
        .action(&OpenUriAction::new())
        .unwrap()
        .action(&OpenUriAction::new())
        .unwrap();

    assert_invalid_argument(
        options.action(&OpenUriAction::new()),
        "MessageCard maximum number of \"potentialAction\" has been reached (4).",
    );
}

#[test]
fn testExpectedActorViaConstructor() {
    let expected_actors = json(r#"["Oskar"]"#);
    let options = options_with("expectedActors", expected_actors.clone()).unwrap();

    assert_option(&options, "expectedActors", &expected_actors);
}

#[test]
fn testExpectedActorViaSetter() {
    let options = MicrosoftTeamsOptions::default().expected_actor("Oskar");

    assert_option(&options, "expectedActors", &json(r#"["Oskar"]"#));
}

#[test]
fn testExpectedActorsViaConstructor() {
    let expected_actors = json(r#"["Oskar","Fabien"]"#);
    let options = options_with("expectedActors", expected_actors.clone()).unwrap();

    assert_option(&options, "expectedActors", &expected_actors);
}

#[test]
fn testExpectedActorsViaSetter() {
    let options = MicrosoftTeamsOptions::default()
        .expected_actor("Oskar")
        .expected_actor("Fabien");

    assert_option(&options, "expectedActors", &json(r#"["Oskar","Fabien"]"#));
}

#[test]
fn testMaxNumberOfActionsViaConstructor() {
    let action = Value::Array(OpenUriAction::new().to_array());
    let actions = Value::Array(PhpArray::list(std::iter::repeat_n(action, 4)));
    let options = options_with("potentialAction", actions.clone()).unwrap();

    assert_option(&options, "potentialAction", &actions);

    assert_invalid_argument(
        options.action(&OpenUriAction::new()),
        "MessageCard maximum number of \"potentialAction\" has been reached (4).",
    );
}
