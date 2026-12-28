//! The Messenger tests of
//! Symfony\Component\VarDumper\Tests\Caster\SymfonyCasterTest.php: they are
//! here because this crate depends on the var-dumper crate.
//!
//! Upstream: symfony/var-dumper Tests/Caster/SymfonyCasterTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::MethodInfo;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::envelope::Envelope;
use php2rs_rustfony_messenger::stamp::{ErrorDetailsStamp, HandledStamp, SentStamp};
use symfony_var_dumper::HtmlDumper;
use symfony_var_dumper::cloner::var_cloner::VarCloner;
use symfony_var_dumper::reflection::{self, FunctionInfo};
use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

/// `MessengerHandlerFixture`: the class at line 14 of its file, its
/// `__invoke()` at line 16.
const FIXTURE: &str = "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\MessengerHandlerFixture";
const FILE: &str = "/app/Tests/Fixtures/MessengerHandlerFixture.php";

fn declare_fixture() {
    reflection::register_class(FIXTURE, FILE.as_bytes(), 14);
    reflection::register_function(
        Some(FIXTURE),
        "__invoke",
        FunctionInfo::new(MethodInfo::new("__invoke")).declared_at(FILE.as_bytes(), 16),
    );
}

#[test]
fn testCastMessengerStamps() {
    declare_fixture();
    let anonymous = format!("{FIXTURE}@anonymous\0{FILE}:75$0");
    reflection::register_class(&anonymous, FILE.as_bytes(), 75);
    let Value::Object(message) = StdClass::object(PhpArray::new()) else {
        unreachable!("an object")
    };
    let envelope = Envelope::new(message, Vec::new())
        .with_stamp(HandledStamp::new(
            Value::Null,
            format!("{anonymous}::__invoke@my_alias"),
        ))
        .with_stamp(HandledStamp::new(Value::Null, "Closure"))
        .with_stamp(HandledStamp::new(Value::Null, "App\\NotExisting::__invoke"))
        .with_stamp(SentStamp::new(FIXTURE, Some("async".to_owned())));

    VarDumperTestTrait::new().assert_dump_equals(
        &Value::from(
            r#"Symfony\Component\Messenger\Envelope {
  -stamps: array:2 [
    "Symfony\Component\Messenger\Stamp\HandledStamp" => array:3 [
      0 => Symfony\Component\Messenger\Stamp\HandledStamp {
        -result: null
        -handlerName: "Symfony\Component\VarDumper\Tests\Fixtures\MessengerHandlerFixture@anonymous::__invoke@my_alias"
      }
      1 => Symfony\Component\Messenger\Stamp\HandledStamp {
        -result: null
        -handlerName: "Closure"
      }
      2 => Symfony\Component\Messenger\Stamp\HandledStamp {
        -result: null
        -handlerName: "App\NotExisting::__invoke"
      }
    ]
    "Symfony\Component\Messenger\Stamp\SentStamp" => array:1 [
      0 => Symfony\Component\Messenger\Stamp\SentStamp {
        -senderClass: "Symfony\Component\VarDumper\Tests\Fixtures\MessengerHandlerFixture"
        -senderAlias: "async"
      }
    ]
  ]
  -message: {}
}"#,
        ),
        &Value::new_object(envelope),
        0,
        "",
    );
}

#[test]
fn testMessengerCastersLinkToSource() {
    declare_fixture();
    let handled = |suffix: &str| {
        Value::new_object(HandledStamp::new(Value::Null, format!("{FIXTURE}{suffix}")))
    };
    let rows = [
        (
            handled("::__invoke"),
            16,
            "MessengerHandlerFixture::__invoke",
        ),
        (
            handled("::__invoke@my_alias"),
            16,
            "MessengerHandlerFixture::__invoke@my_alias",
        ),
        (
            handled("::__invoke@app.handler::foo"),
            16,
            "MessengerHandlerFixture::__invoke@app.handler::foo",
        ),
        (
            Value::new_object(SentStamp::new(FIXTURE, None)),
            14,
            "MessengerHandlerFixture",
        ),
        (
            Value::new_object(ErrorDetailsStamp::new(FIXTURE, Value::Int(0), "boom", None)),
            14,
            "MessengerHandlerFixture",
        ),
    ];
    for (object, line, tail) in rows {
        let mut options = PhpArray::new();
        options.insert("fileLinkFormat", Value::from("%f:%l"));
        let mut dumper = HtmlDumper::new(None, None, 0);
        dumper.set_dump_header(Some(""));
        dumper.set_display_options(&options);
        let data = VarCloner::default().clone_var_filtered(&object, 0);
        let dump = dumper
            .dump_with_options(&data, true, PhpArray::new())
            .unwrap()
            .unwrap();
        let dump = dump.to_string_lossy();

        assert!(
            dump.contains(&format!(r#"<a href="{FILE}:{line}""#)),
            "{dump}"
        );
        assert!(
            dump.contains(&format!(
                r#"<span class="sf-dump-ellipsis-tail">{tail}</span>"#
            )),
            "{dump}"
        );
    }
}
