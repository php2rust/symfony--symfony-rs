//! Port of Symfony\Component\DependencyInjection\Tests\Argument\RewindableGeneratorTest
//! from Tests/Argument/RewindableGeneratorTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's; `assertCount()` is `count()`.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/RewindableGeneratorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::iteration::{Keys, foreach};
use php2rs_compatibility_tools::value::{PhpObject, Value};
use php2rs_rustfony_dependency_injection::argument::RewindableGenerator;
use php2rs_rustfony_dependency_injection::argument::rewindable_generator::Generator;

fn yield_one() -> Generator {
    Box::new(std::iter::once(Ok((Value::Int(0), Value::Int(1)))))
}

#[test]
fn testImplementsCountable() {
    let generator = RewindableGenerator::new(yield_one, 1);
    assert!(RewindableGenerator::instance_of("Countable"));
    assert_eq!(1, generator.count().unwrap());
}

#[test]
fn testCountUsesProvidedValue() {
    let generator = RewindableGenerator::new(yield_one, 3);

    assert_eq!(3, generator.count().unwrap());
}

#[test]
fn testCountUsesProvidedValueAsCallback() {
    let called = Arc::new(AtomicI64::new(0));
    let generator = RewindableGenerator::with_count_callback(yield_one, {
        let called = called.clone();
        move || {
            called.fetch_add(1, Ordering::SeqCst);
            Ok(3)
        }
    });

    assert_eq!(
        0,
        called.load(Ordering::SeqCst),
        "Count callback is called lazily"
    );
    assert_eq!(3, generator.count().unwrap());

    generator.count().unwrap();

    assert_eq!(
        1,
        called.load(Ordering::SeqCst),
        "Count callback is called only once"
    );
}

/// Code of an application gets the generator as an object: `foreach`
/// makes only the values that the loop reaches, and each loop starts again.
#[test]
fn a_loop_of_php_code_makes_only_the_values_that_it_reaches() {
    let made = Arc::new(AtomicI64::new(0));
    let generator = {
        let made = Arc::clone(&made);
        RewindableGenerator::new(
            move || {
                let made = Arc::clone(&made);
                Box::new(["a", "b"].into_iter().map(move |id| {
                    made.fetch_add(1, Ordering::SeqCst);
                    Ok((id.into(), Value::Int(1)))
                }))
            },
            2,
        )
    };

    let first = foreach(&generator, Keys::With).unwrap().unwrap().next();

    assert_eq!(first, Some(Ok(("a".into(), Value::Int(1)))));
    assert_eq!(1, made.load(Ordering::SeqCst));
}

#[test]
fn php_code_can_count_and_iterate_the_object() {
    let generator = RewindableGenerator::new(yield_one, 1);
    let object: &dyn PhpObject = &generator;
    let iterator = object.call_method("getIterator", &[]).unwrap().unwrap();
    let pairs = iterator.as_object().unwrap().traverse().unwrap();

    assert!(object.instance_of("Traversable"));
    assert_eq!(object.php_count(), Some(Ok(1)));
    assert_eq!(pairs, Ok(vec![(Value::Int(0), Value::Int(1))]));
}
