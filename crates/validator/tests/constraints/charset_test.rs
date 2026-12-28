//! Port of CharsetTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CharsetTest.php

use php2rs_rustfony_validator::constraints::charset::Charset;
use php2rs_rustfony_validator::constraints::{Common, Names};
use php2rs_rustfony_validator::exception::{Class, Error};

fn charset(encodings: Option<Names>) -> Result<Charset, Error> {
    Charset::new(encodings, None, Common::default())
}

#[test]
fn testSingleEncodingCanBeSet() -> Result<(), Error> {
    let encoding = charset(Some(Names::One("UTF-8".to_owned())))?;

    assert_eq!(encoding.encodings, Names::One("UTF-8".to_owned()));
    Ok(())
}

#[test]
fn testMultipleEncodingCanBeSet() -> Result<(), Error> {
    let encoding = charset(Some(Names::Many(vec![
        "ASCII".to_owned(),
        "UTF-8".to_owned(),
    ])))?;

    assert_eq!(
        encoding.encodings,
        Names::Many(vec!["ASCII".to_owned(), "UTF-8".to_owned()])
    );
    Ok(())
}

#[test]
fn testThrowsOnNoCharset() {
    let error = charset(None).err();

    assert!(
        matches!(&error, Some(e) if matches!(e.class, Class::ConstraintDefinition)
            && e.message == "The \"Symfony\\Component\\Validator\\Constraints\\Charset\" constraint requires at least one encoding."),
        "{error:?}"
    );
}

#[test]
fn testAttributes() {
    use crate::common::{load_attributes, property_constraint};

    let metadata = load_attributes("CharsetDummy");

    let a: Charset = property_constraint(&metadata, "a");
    assert_eq!(a.encodings, Names::One("UTF-8".to_owned()));

    let b: Charset = property_constraint(&metadata, "b");
    assert_eq!(
        b.encodings,
        Names::Many(vec!["ASCII".to_owned(), "UTF-8".to_owned()])
    );
}
