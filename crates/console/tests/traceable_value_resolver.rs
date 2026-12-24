//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\TraceableValueResolverTest.php:
//! the stopwatch event of a generator resolver stays started while the
//! caller reads its values.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/TraceableValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::argument_resolver::value_resolver::traceable_value_resolver::TraceableValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    FunctionSource, Parameter, ReflectionMember,
};
use php2rs_rustfony_console::exception::Result;
use php2rs_rustfony_console::input::input::Input;
use symfony_stopwatch::Stopwatch;

use super::resolver_support::bare_input;

type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;

const NAMESPACE: &str = "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\";

/// `ResolverStub`: `yield 'first'; yield 'second';`.
struct ResolverStub;

impl ValueResolverInterface for ResolverStub {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\ResolverStub"
    }

    fn resolve(
        &self,
        argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        self.resolve_lazily(argument_name, input, member).collect()
    }

    fn resolve_lazily<'a>(
        &'a self,
        _argument_name: &'a str,
        _input: &'a Input,
        _member: &'a ReflectionMember<'a>,
    ) -> Box<dyn Iterator<Item = Result<Value>> + 'a> {
        Box::new(["first", "second"].into_iter().map(|v| Ok(Value::from(v))))
    }
}

#[test]
fn testTimingsInResolve() -> TestResult {
    let stopwatch = Arc::new(Stopwatch::new(false));
    let resolver = TraceableValueResolver::new(Arc::new(ResolverStub), Arc::clone(&stopwatch));
    let input = bare_input(PhpArray::new());
    // new \ReflectionParameter([TestInvokable::class, '__invoke'], 'value')
    let function = FunctionSource {
        name: "__invoke".to_owned(),
        class: Some(format!("{NAMESPACE}TestInvokable")),
        ..FunctionSource::default()
    };
    let parameter = Parameter::new("value").typed("string");
    let member = ReflectionMember::new(&parameter, &function);
    let event_name = format!("{NAMESPACE}ResolverStub::resolve");

    let iterable = resolver.resolve_lazily("value", &input, &member);

    for (index, item) in iterable.enumerate() {
        let value = item?;
        let event = stopwatch.get_event(&event_name)?;
        assert!(event.is_started());
        assert_eq!(0, event.get_periods().len());
        let expected = match index {
            0 => "first",
            1 => "second",
            _ => return Err("UnhandledMatchError".into()),
        };
        assert_eq!(Value::from(expected), value);
    }

    let event = stopwatch.get_event(&event_name)?;
    assert_eq!(1, event.get_periods().len());
    Ok(())
}
