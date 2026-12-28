//! Port of Symfony\Component\Form\Tests\Extension\Csrf\Type\FormTypeCsrfExtensionTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/Csrf/Type/FormTypeCsrfExtensionTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::abstract_extension::AbstractExtension;
use php2rs_rustfony_form::exception::{Class, Error};
use php2rs_rustfony_form::extension::core::core_extension::CoreLoader;
use php2rs_rustfony_form::extension::core::types::{collection_type, form_type, text_type};
use php2rs_rustfony_form::extension::csrf::csrf_extension;
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_error::FormError;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use symfony_security_csrf::exception::Error as CsrfError;
use symfony_security_csrf::values::{token_manager_value, token_value};
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerInterface};
use symfony_translation_contracts::TranslatorTrait;

use crate::common::assert_equals;

/// `FormTypeCsrfExtensionTest_ChildType`.
#[derive(Debug, Clone, Copy)]
struct ChildType;

impl ChildType {
    const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\Extension\\Csrf\\Type\\FormTypeCsrfExtensionTest_ChildType";
}

impl FormTypeInterface for ChildType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        // The form needs a child in order to trigger CSRF protection by
        // default
        builder.add(
            BuilderChild::from("name"),
            Some(text_type::CLASS),
            PhpArray::new(),
        )?;
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `$this->createMock(CsrfTokenManagerInterface::class)`: records the
/// calls of `getToken()` and `isTokenValid()`.
#[derive(Debug, Default)]
struct MockTokenManager {
    /// What `getToken()` returns (`willReturn()`), or a token without
    /// value.
    token: Option<CsrfToken>,
    /// What `isTokenValid()` returns.
    valid: bool,
    get_token_calls: Mutex<Vec<String>>,
    is_token_valid_calls: Mutex<Vec<CsrfToken>>,
}

impl MockTokenManager {
    fn get_token_calls(&self) -> Vec<String> {
        self.get_token_calls
            .lock()
            .map_or_else(|_| Vec::new(), |calls| calls.clone())
    }

    fn is_token_valid_calls(&self) -> Vec<CsrfToken> {
        self.is_token_valid_calls
            .lock()
            .map_or_else(|_| Vec::new(), |calls| calls.clone())
    }
}

impl CsrfTokenManagerInterface for MockTokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        if let Ok(mut calls) = self.get_token_calls.lock() {
            calls.push(token_id.to_owned());
        }
        Ok(self
            .token
            .clone()
            .unwrap_or_else(|| CsrfToken::new("", None)))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        Ok(CsrfToken::new(token_id, None))
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, CsrfError> {
        let _ = token_id;
        Ok(None)
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, CsrfError> {
        if let Ok(mut calls) = self.is_token_valid_calls.lock() {
            calls.push(token.clone());
        }
        Ok(self.valid)
    }
}

/// The test state: the mock, its PHP object and the factory.
struct Test {
    token_manager: Arc<MockTokenManager>,
    token_manager_value: Value,
    factory: FormFactoryRef,
}

/// `setUp()` with a mock that returns `token` from `getToken()` and
/// `valid` from `isTokenValid()`.
fn set_up(token: Option<CsrfToken>, valid: bool) -> Test {
    let token_manager = Arc::new(MockTokenManager {
        token,
        valid,
        ..MockTokenManager::default()
    });
    let token_manager_value = token_manager_value(token_manager.clone());
    let mut builder = FormFactoryBuilder::new(true);
    builder.add_extension(Arc::new(AbstractExtension::new(CoreLoader::new(
        None, None, None,
    ))));
    builder.add_extension(Arc::new(csrf_extension(
        token_manager_value.clone(),
        Some(Arc::new(TranslatorTrait::new())),
        None,
    )));
    builder.add_type(Arc::new(ChildType));
    Test {
        token_manager,
        token_manager_value,
        factory: builder.get_form_factory(),
    }
}

/// `new CsrfToken('TOKEN_ID', 'token')`.
fn token() -> CsrfToken {
    CsrfToken::new("TOKEN_ID", Some("token"))
}

/// The `value` variable of the view child `name`.
fn child_value(form: &FormRef, name: &str) -> Result<Value, Error> {
    let view = form.create_view(None)?;
    Ok(view
        .offset_get(name)
        .map_or(Value::Null, |child| child.var("value")))
}

#[test]
fn testCsrfProtectionByDefaultIfRootAndCompound() -> Result<(), Error> {
    let test = set_up(Some(token()), false);

    let form = test.factory.create(
        form_type::CLASS,
        Value::Null,
        arr! {"csrf_field_name" => "csrf", "compound" => true},
    )?;
    let view = form.create_view(None)?;

    assert_eq!(test.token_manager.get_token_calls(), ["form"]);
    assert!(view.offset_exists("csrf"));
    assert_eq!(child_value(&form, "csrf")?, Value::from("token"));
    Ok(())
}

#[test]
fn testNoCsrfProtectionByDefaultIfCompoundButNotRoot() -> Result<(), Error> {
    let test = set_up(None, false);

    let child = test.factory.create_named_builder(
        "form",
        form_type::CLASS,
        Value::Null,
        arr! {
            "csrf_field_name" => "csrf",
            "csrf_token_id" => "child_token_id",
            "compound" => true,
        },
    )?;
    let builder = test.factory.create_named_builder(
        "root",
        form_type::CLASS,
        Value::Null,
        arr! {"csrf_token_id" => "root_token_id"},
    )?;
    builder.add(BuilderChild::Builder(child), None, PhpArray::new())?;
    let view = builder.get_form()?.get("form")?.create_view(None)?;

    assert_eq!(test.token_manager.get_token_calls(), ["root_token_id"]);
    assert!(!view.offset_exists("csrf"));
    Ok(())
}

#[test]
fn testNoCsrfProtectionByDefaultIfRootButNotCompound() -> Result<(), Error> {
    let test = set_up(None, false);

    let view = test
        .factory
        .create(
            form_type::CLASS,
            Value::Null,
            arr! {"csrf_field_name" => "csrf", "compound" => false},
        )?
        .create_view(None)?;

    assert_eq!(test.token_manager.get_token_calls(), [] as [String; 0]);
    assert!(!view.offset_exists("csrf"));
    Ok(())
}

#[test]
fn testCsrfProtectionCanBeDisabled() -> Result<(), Error> {
    let test = set_up(None, false);

    let view = test
        .factory
        .create(
            form_type::CLASS,
            Value::Null,
            arr! {
                "csrf_field_name" => "csrf",
                "csrf_protection" => false,
                "compound" => true,
            },
        )?
        .create_view(None)?;

    assert_eq!(test.token_manager.get_token_calls(), [] as [String; 0]);
    assert!(!view.offset_exists("csrf"));
    Ok(())
}

#[test]
fn testGenerateCsrfToken() -> Result<(), Error> {
    let test = set_up(Some(token()), false);

    let form = test.factory.create(
        form_type::CLASS,
        Value::Null,
        arr! {
            "csrf_field_name" => "csrf",
            "csrf_token_manager" => test.token_manager_value.clone(),
            "csrf_token_id" => "TOKEN_ID",
            "compound" => true,
        },
    )?;

    assert_equals(&Value::from("token"), &child_value(&form, "csrf")?);
    assert_eq!(test.token_manager.get_token_calls(), ["TOKEN_ID"]);
    Ok(())
}

#[test]
fn testGenerateCsrfTokenUsesFormNameAsIntentionByDefault() -> Result<(), Error> {
    let test = set_up(Some(token()), false);

    let form = test.factory.create_named(
        "FORM_NAME",
        form_type::CLASS,
        Value::Null,
        arr! {
            "csrf_field_name" => "csrf",
            "csrf_token_manager" => test.token_manager_value.clone(),
            "compound" => true,
        },
    )?;

    assert_equals(&Value::from("token"), &child_value(&form, "csrf")?);
    assert_eq!(test.token_manager.get_token_calls(), ["FORM_NAME"]);
    Ok(())
}

#[test]
fn testGenerateCsrfTokenUsesTypeClassAsIntentionIfEmptyFormName() -> Result<(), Error> {
    let test = set_up(Some(token()), false);

    let form = test.factory.create_named(
        "",
        form_type::CLASS,
        Value::Null,
        arr! {
            "csrf_field_name" => "csrf",
            "csrf_token_manager" => test.token_manager_value.clone(),
            "compound" => true,
        },
    )?;

    assert_equals(&Value::from("token"), &child_value(&form, "csrf")?);
    assert_eq!(test.token_manager.get_token_calls(), [form_type::CLASS]);
    Ok(())
}

#[test]
fn testGenerateCsrfTokenWhenAttributesAreReplaced() -> Result<(), Error> {
    let test = set_up(Some(token()), false);

    let builder = test.factory.create_named_builder(
        "FORM_NAME",
        form_type::CLASS,
        Value::Null,
        arr! {
            "csrf_field_name" => "csrf",
            "csrf_token_manager" => test.token_manager_value.clone(),
            "compound" => true,
        },
    )?;
    builder.set_attributes(PhpArray::new())?;
    let form = builder.get_form()?;

    assert_equals(&Value::from("token"), &child_value(&form, "csrf")?);
    assert_eq!(test.token_manager.get_token_calls(), ["FORM_NAME"]);
    Ok(())
}

/// `provideBoolean()`.
const BOOLEANS: [bool; 2] = [true, false];

/// The submit tests: a form named `name` (or unnamed) with a `child`
/// text field, submitted with `csrf` = `token`.
fn validate_token_on_submit(
    valid: bool,
    name: Option<&str>,
    options: PhpArray,
    expected_token_id: &str,
) -> Result<(), Error> {
    let test = set_up(None, valid);
    let mut options = options;
    options.insert("csrf_field_name", Value::from("csrf"));
    options.insert("csrf_token_manager", test.token_manager_value.clone());
    options.insert("compound", Value::Bool(true));

    let builder = match name {
        Some(name) => {
            test.factory
                .create_named_builder(name, form_type::CLASS, Value::Null, options)?
        }
        None => test
            .factory
            .create_builder(form_type::CLASS, Value::Null, options)?,
    };
    builder.add(
        BuilderChild::from("child"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(arr! {"child" => "foobar", "csrf" => "token"}),
        true,
    )?;

    assert_eq!(
        test.token_manager.is_token_valid_calls(),
        [CsrfToken::new(expected_token_id, Some("token"))]
    );
    // Remove token from data
    assert_eq!(form.get_data()?, Value::Array(arr! {"child" => "foobar"}));

    // Validate accordingly
    assert_eq!(form.is_valid()?, valid);
    Ok(())
}

#[test]
fn testValidateTokenOnSubmitIfRootAndCompound() -> Result<(), Error> {
    for valid in BOOLEANS {
        validate_token_on_submit(
            valid,
            None,
            arr! {"csrf_token_id" => "TOKEN_ID"},
            "TOKEN_ID",
        )?;
    }
    Ok(())
}

#[test]
fn testValidateTokenOnSubmitIfRootAndCompoundUsesFormNameAsIntentionByDefault() -> Result<(), Error>
{
    for valid in BOOLEANS {
        validate_token_on_submit(valid, Some("FORM_NAME"), PhpArray::new(), "FORM_NAME")?;
    }
    Ok(())
}

#[test]
fn testValidateTokenOnSubmitIfRootAndCompoundUsesTypeClassAsIntentionIfEmptyFormName()
-> Result<(), Error> {
    for valid in BOOLEANS {
        validate_token_on_submit(valid, Some(""), PhpArray::new(), form_type::CLASS)?;
    }
    Ok(())
}

#[test]
fn testFailIfRootAndCompoundAndTokenMissing() -> Result<(), Error> {
    let test = set_up(None, false);

    let builder = test.factory.create_builder(
        form_type::CLASS,
        Value::Null,
        arr! {
            "csrf_field_name" => "csrf",
            "csrf_token_manager" => test.token_manager_value.clone(),
            "csrf_token_id" => "TOKEN_ID",
            "compound" => true,
        },
    )?;
    builder.add(
        BuilderChild::from("child"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    let form = builder.get_form()?;

    form.submit(
        Value::Array(arr! {
            "child" => "foobar",
            // token is missing
        }),
        true,
    )?;

    assert_eq!(test.token_manager.is_token_valid_calls(), []);
    // Remove token from data
    assert_eq!(form.get_data()?, Value::Array(arr! {"child" => "foobar"}));

    // Validate accordingly
    assert!(!form.is_valid()?);
    Ok(())
}

#[test]
fn testDontValidateTokenIfCompoundButNoRoot() -> Result<(), Error> {
    let test = set_up(None, false);

    let child = test.factory.create_named_builder(
        "form",
        form_type::CLASS,
        Value::Null,
        arr! {
            "csrf_field_name" => "csrf",
            "csrf_token_manager" => test.token_manager_value.clone(),
            "csrf_token_id" => "TOKEN_ID",
            "compound" => true,
        },
    )?;
    let builder = test.factory.create_named_builder(
        "root",
        form_type::CLASS,
        Value::Null,
        PhpArray::new(),
    )?;
    builder.add(BuilderChild::Builder(child), None, PhpArray::new())?;
    let form = builder.get_form()?.get("form")?;

    form.submit(
        Value::Array(arr! {"child" => "foobar", "csrf" => "token"}),
        true,
    )?;

    assert_eq!(test.token_manager.is_token_valid_calls(), []);
    Ok(())
}

#[test]
fn testDontValidateTokenIfRootButNotCompound() -> Result<(), Error> {
    let test = set_up(None, false);

    let form = test.factory.create(
        form_type::CLASS,
        Value::Null,
        arr! {
            "csrf_field_name" => "csrf",
            "csrf_token_manager" => test.token_manager_value.clone(),
            "csrf_token_id" => "TOKEN_ID",
            "compound" => false,
        },
    )?;

    form.submit(Value::Array(arr! {"csrf" => "token"}), true)?;

    assert_eq!(test.token_manager.is_token_valid_calls(), []);
    Ok(())
}

#[test]
fn testNoCsrfProtectionOnPrototype() -> Result<(), Error> {
    let test = set_up(None, false);

    let view = test
        .factory
        .create(
            collection_type::CLASS,
            Value::Null,
            arr! {
                "entry_type" => ChildType::CLASS,
                "entry_options" => arr! {"csrf_field_name" => "csrf"},
                "prototype" => true,
                "allow_add" => true,
            },
        )?
        .create_view(None)?;
    let prototype_view = php2rs_rustfony_form::form_view::view_of(&view.var("prototype"))
        .ok_or_else(|| Error::new(Class::Logic, "no prototype view"))?;

    assert_eq!(test.token_manager.get_token_calls(), ["collection"]);
    assert!(!prototype_view.offset_exists("csrf"));
    assert_eq!(prototype_view.count(), 1);
    Ok(())
}

#[test]
fn testsTranslateCustomErrorMessage() -> Result<(), Error> {
    let test = set_up(None, false);
    let csrf_token = CsrfToken::new("TOKEN_ID", Some("token"));

    let form = test
        .factory
        .create_builder(
            form_type::CLASS,
            Value::Null,
            arr! {
                "csrf_field_name" => "csrf",
                "csrf_token_manager" => test.token_manager_value.clone(),
                "csrf_message" => "[trans]Foobar[/trans]",
                "csrf_token_id" => "TOKEN_ID",
                "compound" => true,
            },
        )?
        .get_form()?;

    form.submit(Value::Array(arr! {"csrf" => "token"}), true)?;

    let errors = form.get_errors(false, true)?;
    let expected = FormError::new(
        "[trans]Foobar[/trans]",
        None,
        PhpArray::new(),
        None,
        token_value(csrf_token.clone()),
    );
    expected.set_origin(&form)?;

    assert_eq!(test.token_manager.is_token_valid_calls(), [csrf_token]);
    assert!(errors.count() > 0);
    assert_eq!(errors.offset_get(0)?.error(), Some(&expected));
    Ok(())
}
