//! Port of Symfony\Bridge\Twig\Tests\Mime\TemplatedEmailTest.php.
//!
//! testSerialize, testSymfonySerialize and
//! testUnserializeRejectsObjectInTypedStringProperty need the
//! serialization of a `TemplatedEmail`: not ported yet.
//!
//! Upstream: symfony/twig-bridge Tests/Mime/TemplatedEmailTest.php

use php_value::{Value, php_array};
use symfony_twig_bridge::mime::{TemplatedEmail, TemplatedEmailExt};

#[test]
fn test() {
    let mut email = TemplatedEmail::create(None, None);
    let context = php_array!["product" => Value::from("Symfony")];
    email.context(context.clone()).unwrap();
    assert_eq!(context, email.get_context().unwrap());

    let template = "text";
    email.text_template(Some(template)).unwrap();
    assert_eq!(
        Some(template.to_owned()),
        email.get_text_template().unwrap()
    );

    let template = "html";
    email.html_template(Some(template)).unwrap();
    assert_eq!(
        Some(template.to_owned()),
        email.get_html_template().unwrap()
    );
}
