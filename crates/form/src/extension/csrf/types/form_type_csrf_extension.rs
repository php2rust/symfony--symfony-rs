//! Port of Symfony\Component\Form\Extension\Csrf\Type\FormTypeCsrfExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Csrf/Type/FormTypeCsrfExtension.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};
use symfony_security_csrf::CsrfTokenManagerRef;
use symfony_security_csrf::values::{CSRF_TOKEN_MANAGER_INTERFACE, token_manager_of};
use symfony_translation_contracts::TranslatorInterface;

use crate::exception::{Class, Error};
use crate::extension::core::types::{form_type, hidden_type, resolver_error};
use crate::extension::csrf::event_listener::{CsrfValidationListener, csrf_error};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_config_interface::FormConfigInterface;
use crate::form_interface::FormRef;
use crate::form_type_extension_interface::FormTypeExtensionInterface;
use crate::form_view::FormViewRef;
use crate::php;
use crate::util::server_params::ServerParams;

/// The `$defaultTokenId` argument: one token id, or one per form type
/// class.
#[derive(Debug, Clone, Default)]
pub enum DefaultTokenId {
    /// `null`.
    #[default]
    None,
    /// A string.
    Id(String),
    /// An array of token ids by form type class.
    ByType(PhpArray),
}

/// `FormTypeCsrfExtension`: adds a CSRF token field to root forms and
/// checks it on submit.
pub struct FormTypeCsrfExtension {
    /// The default token manager, as the PHP object the
    /// `csrf_token_manager` option defaults to.
    default_token_manager: Value,
    default_enabled: bool,
    default_field_name: String,
    translator: Option<Arc<dyn TranslatorInterface>>,
    translation_domain: Option<String>,
    server_params: Option<ServerParams>,
    field_attr: PhpArray,
    default_token_id: DefaultTokenId,
}

impl fmt::Debug for FormTypeCsrfExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FormTypeCsrfExtension")
            .field("default_enabled", &self.default_enabled)
            .field("default_field_name", &self.default_field_name)
            .finish_non_exhaustive()
    }
}

/// The token manager of the `csrf_token_manager` option.
fn token_manager(options: &PhpArray) -> Result<CsrfTokenManagerRef, Error> {
    options
        .get(&Key::from("csrf_token_manager"))
        .and_then(token_manager_of)
        .ok_or_else(|| {
            Error::new(
                Class::Logic,
                "The \"csrf_token_manager\" option holds no token manager.",
            )
        })
}

/// `(string) $value`.
fn string(value: &Value) -> Result<String, Error> {
    Ok(php::string_cast(value)?.to_string_lossy().into_owned())
}

/// The string option `name`.
fn string_option(options: &PhpArray, name: &str) -> Result<String, Error> {
    options
        .get(&Key::from(name))
        .map_or_else(|| Ok(String::new()), string)
}

/// The boolean option `name`.
fn bool_option(options: &PhpArray, name: &str) -> bool {
    options.get(&Key::from(name)).is_some_and(Value::is_truthy)
}

impl FormTypeCsrfExtension {
    /// `FormTypeCsrfExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Csrf\\Type\\FormTypeCsrfExtension";

    /// `new FormTypeCsrfExtension($defaultTokenManager)`: enabled, with
    /// the field `_token`. `default_token_manager` is the PHP object
    /// ([`token_manager_value`](symfony_security_csrf::values::token_manager_value)):
    /// the `csrf_token_id` default compares it by identity.
    pub fn new(default_token_manager: Value) -> Self {
        Self {
            default_token_manager,
            default_enabled: true,
            default_field_name: "_token".to_owned(),
            translator: None,
            translation_domain: None,
            server_params: None,
            field_attr: PhpArray::new(),
            default_token_id: DefaultTokenId::None,
        }
    }

    /// `$defaultEnabled`.
    #[must_use]
    pub const fn with_default_enabled(mut self, enabled: bool) -> Self {
        self.default_enabled = enabled;
        self
    }

    /// `$defaultFieldName`.
    #[must_use]
    pub fn with_default_field_name(mut self, name: impl Into<String>) -> Self {
        self.default_field_name = name.into();
        self
    }

    /// `$translator` and `$translationDomain`.
    #[must_use]
    pub fn with_translator(
        mut self,
        translator: Option<Arc<dyn TranslatorInterface>>,
        translation_domain: Option<&str>,
    ) -> Self {
        self.translator = translator;
        self.translation_domain = translation_domain.map(str::to_owned);
        self
    }

    /// `$serverParams`.
    #[must_use]
    pub fn with_server_params(mut self, server_params: ServerParams) -> Self {
        self.server_params = Some(server_params);
        self
    }

    /// `$fieldAttr`.
    #[must_use]
    pub fn with_field_attr(mut self, field_attr: PhpArray) -> Self {
        self.field_attr = field_attr;
        self
    }

    /// `$defaultTokenId`.
    #[must_use]
    pub fn with_default_token_id(mut self, default_token_id: DefaultTokenId) -> Self {
        self.default_token_id = default_token_id;
        self
    }

    /// `getCsrfTokenId()`: `$options['csrf_token_id'] ?:
    /// $this->defaultTokenId[$type] ?? $config->getName() ?: $type`.
    fn get_csrf_token_id(
        &self,
        config: &dyn FormConfigInterface,
        options: &PhpArray,
    ) -> Result<String, Error> {
        let type_ = config.get_type()?.get_inner_type().class();

        if let Some(id) = options.get(&Key::from("csrf_token_id"))
            && id.is_truthy()
        {
            return string(id);
        }
        let by_type = match &self.default_token_id {
            DefaultTokenId::ByType(ids) => ids
                .get(&Key::from(type_))
                .filter(|id| !id.is_null())
                .cloned(),
            _ => None,
        };
        let id = by_type.unwrap_or_else(|| Value::from(config.get_name()));
        if id.is_truthy() {
            string(&id)
        } else {
            Ok(type_.to_owned())
        }
    }
}

impl FormTypeExtensionInterface for FormTypeCsrfExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![form_type::CLASS.to_owned()]
    }

    /// Adds a CSRF field to the form when the CSRF protection is enabled.
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if !bool_option(options, "csrf_protection") {
            return Ok(());
        }

        let csrf_token_id = self.get_csrf_token_id(builder, options)?;
        builder.set_attribute("csrf_token_id", Value::from(csrf_token_id.as_str()))?;

        builder.add_event_subscriber(Arc::new(CsrfValidationListener::new(
            string_option(options, "csrf_field_name")?,
            token_manager(options)?,
            csrf_token_id,
            string_option(options, "csrf_message")?,
            self.translator.clone(),
            self.translation_domain.as_deref(),
            self.server_params.clone(),
        )))
    }

    /// Adds a CSRF field to the root form view.
    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if bool_option(options, "csrf_protection")
            && view.parent().is_none()
            && bool_option(options, "compound")
        {
            let config = form.get_config();
            let factory = config.get_form_factory()?;
            let token_id = match config.get_attribute("csrf_token_id", Value::Null) {
                Value::Null => self.get_csrf_token_id(&*config, options)?,
                id => string(&id)?,
            };
            let data = token_manager(options)?
                .get_token(&token_id)
                .map_err(|e| csrf_error(&e))?
                .to_string();

            let mut csrf_options = PhpArray::new();
            csrf_options.insert(Key::from("block_prefix"), Value::from("csrf_token"));
            csrf_options.insert(Key::from("mapped"), Value::Bool(false));
            csrf_options.insert(Key::from("attr"), Value::Array(self.field_attr.clone()));
            let field_name = string_option(options, "csrf_field_name")?;
            let csrf_form = factory.create_named(
                &field_name,
                hidden_type::CLASS,
                Value::from(data),
                csrf_options,
            )?;

            view.set_child(&field_name, csrf_form.create_view(Some(view))?);
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let default_token_id = match &self.default_token_id {
            DefaultTokenId::Id(id) if !id.is_empty() => {
                let default_token_manager = self.default_token_manager.clone();
                let id = id.clone();
                DefaultValue::lazy(move |options| {
                    Ok(
                        if options
                            .offset_get("csrf_token_manager")?
                            .identical(&default_token_manager)
                        {
                            Value::from(id.as_str())
                        } else {
                            Value::Null
                        },
                    )
                })
            }
            _ => DefaultValue::from(Value::Null),
        };

        (|| {
            resolver.set_defaults([
                (
                    "csrf_protection",
                    DefaultValue::from(Value::Bool(self.default_enabled)),
                ),
                (
                    "csrf_field_name",
                    DefaultValue::from(Value::from(self.default_field_name.as_str())),
                ),
                (
                    "csrf_message",
                    DefaultValue::from(Value::from(
                        "The CSRF token is invalid. Please try to resubmit the form.",
                    )),
                ),
                (
                    "csrf_token_manager",
                    DefaultValue::from(self.default_token_manager.clone()),
                ),
                ("csrf_token_id", default_token_id),
            ])?;

            resolver.set_allowed_types("csrf_protection", ["bool"])?;
            resolver.set_allowed_types("csrf_field_name", ["string"])?;
            resolver.set_allowed_types("csrf_message", ["string"])?;
            resolver.set_allowed_types("csrf_token_manager", [CSRF_TOKEN_MANAGER_INTERFACE])?;
            resolver.set_allowed_types("csrf_token_id", ["null", "string"])?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
