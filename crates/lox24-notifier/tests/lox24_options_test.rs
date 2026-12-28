//! Upstream: symfony/lox24-notifier Tests/Lox24OptionsTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_lox24_notifier::{Lox24Options, Type, VoiceLanguage};
use symfony_notifier::message::MessageOptionsInterface;

/// `$options->toArray()[$key]`.
fn option(options: &Lox24Options, key: &str) -> Value {
    options
        .to_array()
        .get(&Key::from(key))
        .cloned()
        .expect("the option")
}

#[test]
fn testDeliveryAtWithNotNull() {
    let at = DateTimeImmutable::new("now", None)
        .unwrap()
        .set_timestamp(123);
    let options = Lox24Options::default().delivery_at(Some(&at));
    assert!(Value::Int(123).identical(&option(&options, "delivery_at")));
}

#[test]
fn testDeliveryWithNull() {
    let options = Lox24Options::default().delivery_at(None);
    assert!(Value::Int(0).identical(&option(&options, "delivery_at")));
}

#[test]
fn testVoiceLangAuto() {
    let options = Lox24Options::default().voice_language(VoiceLanguage::Auto);
    assert!(!options.to_array().contains_key(&Key::from("voice_lang")));
}

#[test]
fn testVoiceLangValid() {
    let options = Lox24Options::default().voice_language(VoiceLanguage::English);
    assert!(Value::from("EN").identical(&option(&options, "voice_lang")));
}

#[test]
fn testTextDelete() {
    let options = Lox24Options::default().delete_text_after_sending(true);
    assert!(Value::Bool(true).identical(&option(&options, "delete_text")));
    let options = options.delete_text_after_sending(false);
    assert!(Value::Bool(false).identical(&option(&options, "delete_text")));
}

#[test]
fn testRecipientId() {
    let options = Lox24Options::default();
    assert_eq!(None, options.recipient_id());
}

#[test]
fn testCallbackData() {
    let options = Lox24Options::default().callback_data(Some("test"));
    assert!(Value::from("test").identical(&option(&options, "callback_data")));
}

#[test]
fn testTypeSms() {
    let options = Lox24Options::default().r#type(Type::Sms);
    assert!(Value::from("sms").identical(&option(&options, "type")));
}

#[test]
fn testTypeVoice() {
    let options = Lox24Options::default().r#type(Type::Voice);
    assert!(Value::from("voice").identical(&option(&options, "type")));
}
