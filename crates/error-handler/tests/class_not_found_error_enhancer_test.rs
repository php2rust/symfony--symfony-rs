//! Port of Symfony\Component\ErrorHandler\Tests\ErrorEnhancer\ClassNotFoundErrorEnhancerTest.php.
//!
//! Upstream's Composer loaders point at the component's `Error/` and
//! `Tests/Fixtures/` directories; here they point at a temporary
//! directory with the same `.php` file names (the enhancer reads only the
//! names), and the classes those files declare are in [`engine`]'s class
//! table. The suite's own Composer loader (`setUpBeforeClass()`) is not
//! there: the cases without an autoloader find no candidate either way.
//!
//! Not applicable: `testCannotRedeclareClass` (it `require_once`s a PHP
//! file, and upstream runs it on case-insensitive file systems only).
//!
//! Upstream: symfony/error-handler Tests/ErrorEnhancer/ClassNotFoundErrorEnhancerTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_error_handler::debug_class_loader::DebugClassLoader;
use php2rs_rustfony_error_handler::engine::{self, Autoloader, ClassEntry, ClassLoader, E_ERROR};
use php2rs_rustfony_error_handler::error::{self, CLASS_NOT_FOUND_ERROR, FATAL_ERROR};
use php2rs_rustfony_error_handler::error_enhancer::ErrorEnhancerInterface;
use php2rs_rustfony_error_handler::error_enhancer::class_not_found_error_enhancer::ClassNotFoundErrorEnhancer;
use rstest::{fixture, rstest};

const PEAR_CLASS: &str = "Symfony_Component_ErrorHandler_Tests_Fixtures_PEARClass";

/// What the provider's autoloader is: none, the Composer loader, the
/// debug class loader that wraps it, or a closure that does nothing.
#[derive(Debug, Clone, Copy)]
enum Loader {
    None,
    Composer,
    Debug,
    Closure,
}

/// A directory with the file names of upstream's `Error/` and
/// `Tests/Fixtures/PEARClass.php`.
#[fixture]
fn source_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "class_not_found_{}_{}",
        std::process::id(),
        format!("{:?}", std::thread::current().id()).replace(['(', ')'], "")
    ));
    let error_dir = dir.join("Error");
    let fixtures_dir = dir.join("Tests").join("Fixtures");
    std::fs::create_dir_all(&error_dir).unwrap();
    std::fs::create_dir_all(&fixtures_dir).unwrap();
    for name in [
        "ClassNotFoundError",
        "FatalError",
        "OutOfMemoryError",
        "UndefinedFunctionError",
        "UndefinedMethodError",
    ] {
        std::fs::write(error_dir.join(format!("{name}.php")), b"<?php\n").unwrap();
    }
    std::fs::write(fixtures_dir.join("PEARClass.php"), b"<?php\n").unwrap();
    error::register_classes();
    engine::declare_class(ClassEntry::class(PEAR_CLASS));
    dir
}

#[rstest]
#[case::global_double_quotes(
    "Class \"WhizBangFactory\" not found",
    "Attempted to load class \"WhizBangFactory\" from the global namespace.\nDid you forget a \"use\" statement?",
    Loader::None
)]
#[case::global_single_quotes(
    "Class 'WhizBangFactory' not found",
    "Attempted to load class \"WhizBangFactory\" from the global namespace.\nDid you forget a \"use\" statement?",
    Loader::None
)]
#[case::namespaced_double_quotes(
    "Class \"Foo\\Bar\\WhizBangFactory\" not found",
    "Attempted to load class \"WhizBangFactory\" from namespace \"Foo\\Bar\".\nDid you forget a \"use\" statement for another namespace?",
    Loader::None
)]
#[case::namespaced_single_quotes(
    "Class 'Foo\\Bar\\WhizBangFactory' not found",
    "Attempted to load class \"WhizBangFactory\" from namespace \"Foo\\Bar\".\nDid you forget a \"use\" statement for another namespace?",
    Loader::None
)]
#[case::interface(
    "Interface \"Foo\\Bar\\WhizBangInterface\" not found",
    "Attempted to load interface \"WhizBangInterface\" from namespace \"Foo\\Bar\".\nDid you forget a \"use\" statement for another namespace?",
    Loader::None
)]
#[case::trait_name(
    "Trait \"Foo\\Bar\\WhizBangTrait\" not found",
    "Attempted to load trait \"WhizBangTrait\" from namespace \"Foo\\Bar\".\nDid you forget a \"use\" statement for another namespace?",
    Loader::None
)]
#[case::global_debug_loader(
    "Class 'UndefinedFunctionError' not found",
    "Attempted to load class \"UndefinedFunctionError\" from the global namespace.\nDid you forget a \"use\" statement for \"Symfony\\Component\\ErrorHandler\\Error\\UndefinedFunctionError\"?",
    Loader::Debug
)]
#[case::pear_class(
    "Class 'PEARClass' not found",
    "Attempted to load class \"PEARClass\" from the global namespace.\nDid you forget a \"use\" statement for \"Symfony_Component_ErrorHandler_Tests_Fixtures_PEARClass\"?",
    Loader::Debug
)]
#[case::namespaced_debug_loader(
    "Class 'Foo\\Bar\\UndefinedFunctionError' not found",
    "Attempted to load class \"UndefinedFunctionError\" from namespace \"Foo\\Bar\".\nDid you forget a \"use\" statement for \"Symfony\\Component\\ErrorHandler\\Error\\UndefinedFunctionError\"?",
    Loader::Debug
)]
#[case::namespaced_composer_loader(
    "Class 'Foo\\Bar\\UndefinedFunctionError' not found",
    "Attempted to load class \"UndefinedFunctionError\" from namespace \"Foo\\Bar\".\nDid you forget a \"use\" statement for \"Symfony\\Component\\ErrorHandler\\Error\\UndefinedFunctionError\"?",
    Loader::Composer
)]
#[case::namespaced_debug_loader_again(
    "Class 'Foo\\Bar\\UndefinedFunctionError' not found",
    "Attempted to load class \"UndefinedFunctionError\" from namespace \"Foo\\Bar\".\nDid you forget a \"use\" statement for \"Symfony\\Component\\ErrorHandler\\Error\\UndefinedFunctionError\"?",
    Loader::Debug
)]
#[case::closure_loader(
    "Class 'Foo\\Bar\\UndefinedFunctionError' not found",
    "Attempted to load class \"UndefinedFunctionError\" from namespace \"Foo\\Bar\".\nDid you forget a \"use\" statement for another namespace?",
    Loader::Closure
)]
fn testEnhance(
    source_dir: PathBuf,
    #[case] original_message: &str,
    #[case] enhanced_message: &str,
    #[case] loader: Loader,
) {
    let mut composer = ClassLoader::default();
    composer.add(
        "Symfony\\Component\\ErrorHandler\\Error\\",
        source_dir.join("Error"),
    );
    composer.add(
        "Symfony_Component_ErrorHandler_Tests_Fixtures",
        source_dir.join("Tests").join("Fixtures"),
    );
    let composer = Autoloader::Composer(Arc::new(composer));
    let autoloader = match loader {
        Loader::None => None,
        Loader::Composer => Some(composer),
        Loader::Debug => Some(Autoloader::Debug(Arc::new(DebugClassLoader::new(composer)))),
        Loader::Closure => Some(Autoloader::Other),
    };

    let autoloaders = autoloader.map(|autoloader| {
        let autoloaders = engine::spl_autoload_unregister_all();
        engine::spl_autoload_register(autoloader);
        autoloaders
    });
    let expected_line = line!();
    let error = ClassNotFoundErrorEnhancer.enhance(
        &Thrown::new("Error", original_message, 0)
            .with_property("file", Value::from(file!()))
            .with_property("line", Value::Int(i64::from(expected_line))),
    );
    if let Some(autoloaders) = autoloaders {
        engine::spl_autoload_unregister_all();
        for autoloader in autoloaders {
            engine::spl_autoload_register(autoloader);
        }
    }
    std::fs::remove_dir_all(&source_dir).unwrap();

    let error = error.expect("a ClassNotFoundError");
    assert!(error::instance_of(&error, CLASS_NOT_FOUND_ERROR));
    assert_eq!(
        enhanced_message,
        String::from_utf8_lossy(error.message.as_bytes())
    );
    assert_eq!(file!().as_bytes(), error::file(&error).as_bytes());
    assert_eq!(i64::from(expected_line), error::line(&error));
}

#[test]
fn testEnhanceWithFatalError() {
    error::register_classes();
    let expected_file = file!();
    let expected_line = line!();
    let mut fatal = PhpArray::new();
    fatal.insert("type", Value::Int(E_ERROR));
    fatal.insert("message", Value::from("Class 'FooBarCcc' not found"));
    fatal.insert("file", Value::from(expected_file));
    fatal.insert("line", Value::Int(i64::from(expected_line)));
    let error = ClassNotFoundErrorEnhancer
        .enhance(&error::fatal_error(
            FATAL_ERROR,
            b"foo",
            0,
            fatal,
            true,
            None,
        ))
        .expect("a ClassNotFoundError");

    assert!(error::instance_of(&error, CLASS_NOT_FOUND_ERROR));
    assert_eq!(
        "Attempted to load class \"FooBarCcc\" from the global namespace.\nDid you forget a \"use\" statement?",
        String::from_utf8_lossy(error.message.as_bytes())
    );
    assert_eq!(expected_file.as_bytes(), error::file(&error).as_bytes());
    assert_eq!(i64::from(expected_line), error::line(&error));
}
