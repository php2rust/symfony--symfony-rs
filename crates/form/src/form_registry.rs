//! Port of Symfony\Component\Form\FormRegistry.php.
//!
//! `new $name()` for a type that no extension has: the type classes are
//! registered by name ([`register_type`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormRegistry.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

use crate::attribute::AsFormType;
use crate::class_reflection::class_attribute;
use crate::data_class_type::DataClassType;
use crate::exception::{Class, Error};
use crate::form_extension_interface::FormExtensionRef;
use crate::form_registry_interface::FormRegistryInterface;
use crate::form_type_guesser_chain::FormTypeGuesserChain;
use crate::form_type_guesser_interface::FormTypeGuesserRef;
use crate::form_type_interface::FormTypeRef;
use crate::objects::types::OwnFormType;
use crate::resolved_form_type_factory::ResolvedFormTypeFactoryRef;
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// `new $class()` of a form type class.
pub type TypeConstructor = fn() -> FormTypeRef;

/// The form type classes by lower-case name.
static TYPES: LazyLock<Mutex<HashMap<String, TypeConstructor>>> = LazyLock::new(Mutex::default);

/// Registers a form type class, so that `getType($class)` can create it
/// with `new $class()`. The class is declared for `class_exists()` too.
pub fn register_type(class: &str, constructor: TypeConstructor) {
    let class = class.trim_start_matches('\\');
    crate::php::declare_class(class);
    TYPES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_ascii_lowercase(), constructor);
}

/// The core types that are ported, which `new $name()` can make.
const BUILT_IN: [(&str, TypeConstructor); 47] = {
    use crate::extension::core::types::{
        BirthdayType, BoundsType, ButtonType, CheckboxType, ChoiceType, CollectionType, ColorType,
        CountryType, CurrencyType, DateIntervalType, DateTimeType, DateType, EmailType, EnumType,
        FileType, FormType, HiddenType, IntegerType, LanguageType, LocaleType, MoneyType,
        NumberType, PasswordType, PercentType, PolymorphicCollectionType, RadioType, RangeType,
        RepeatedType, ResetType, SearchType, SubmitType, TelType, TextType, TextareaType, TimeType,
        TimezoneType, UlidType, UrlType, UuidType, WeekType, birthday_type, bounds_type,
        button_type, checkbox_type, choice_type, collection_type, color_type, country_type,
        currency_type, date_interval_type, date_time_type, date_type, email_type, enum_type,
        file_type, form_type, hidden_type, integer_type, language_type, locale_type, money_type,
        number_type, password_type, percent_type, polymorphic_collection_type, radio_type,
        range_type, repeated_type, reset_type, search_type, submit_type, tel_type, text_type,
        textarea_type, time_type, timezone_type, ulid_type, url_type, uuid_type, week_type,
    };
    use crate::flow::types::{
        ButtonFlowType, FinishFlowType, FormFlowType, NavigatorFlowType, NextFlowType,
        PreviousFlowType, ResetFlowType, button_flow_type, finish_flow_type, form_flow_type,
        navigator_flow_type, next_flow_type, previous_flow_type, reset_flow_type,
    };
    [
        (form_type::CLASS, || Arc::new(FormType::default())),
        (text_type::CLASS, || Arc::new(TextType)),
        (password_type::CLASS, || Arc::new(PasswordType)),
        (range_type::CLASS, || Arc::new(RangeType)),
        (button_type::CLASS, || Arc::new(ButtonType)),
        (submit_type::CLASS, || Arc::new(SubmitType)),
        (reset_type::CLASS, || Arc::new(ResetType)),
        (collection_type::CLASS, || Arc::new(CollectionType)),
        (textarea_type::CLASS, || Arc::new(TextareaType)),
        (file_type::CLASS, || Arc::new(FileType::default())),
        (checkbox_type::CLASS, || Arc::new(CheckboxType)),
        (radio_type::CLASS, || Arc::new(RadioType)),
        (choice_type::CLASS, || Arc::new(ChoiceType::default())),
        (country_type::CLASS, || Arc::new(CountryType)),
        (currency_type::CLASS, || Arc::new(CurrencyType)),
        (date_interval_type::CLASS, || Arc::new(DateIntervalType)),
        (language_type::CLASS, || Arc::new(LanguageType)),
        (locale_type::CLASS, || Arc::new(LocaleType)),
        (timezone_type::CLASS, || Arc::new(TimezoneType)),
        (email_type::CLASS, || Arc::new(EmailType)),
        (hidden_type::CLASS, || Arc::new(HiddenType)),
        (search_type::CLASS, || Arc::new(SearchType)),
        (tel_type::CLASS, || Arc::new(TelType)),
        (url_type::CLASS, || Arc::new(UrlType)),
        (color_type::CLASS, || Arc::new(ColorType::default())),
        (repeated_type::CLASS, || Arc::new(RepeatedType)),
        (uuid_type::CLASS, || Arc::new(UuidType)),
        (ulid_type::CLASS, || Arc::new(UlidType)),
        (enum_type::CLASS, || Arc::new(EnumType)),
        (integer_type::CLASS, || Arc::new(IntegerType)),
        (money_type::CLASS, || Arc::new(MoneyType)),
        (number_type::CLASS, || Arc::new(NumberType)),
        (percent_type::CLASS, || Arc::new(PercentType)),
        (date_type::CLASS, || Arc::new(DateType)),
        (date_time_type::CLASS, || Arc::new(DateTimeType)),
        (time_type::CLASS, || Arc::new(TimeType)),
        (birthday_type::CLASS, || Arc::new(BirthdayType)),
        (bounds_type::CLASS, || Arc::new(BoundsType::default())),
        (polymorphic_collection_type::CLASS, || {
            Arc::new(PolymorphicCollectionType)
        }),
        (week_type::CLASS, || Arc::new(WeekType)),
        (button_flow_type::CLASS, || Arc::new(ButtonFlowType)),
        (finish_flow_type::CLASS, || Arc::new(FinishFlowType)),
        (navigator_flow_type::CLASS, || Arc::new(NavigatorFlowType)),
        (next_flow_type::CLASS, || Arc::new(NextFlowType)),
        (previous_flow_type::CLASS, || Arc::new(PreviousFlowType)),
        (reset_flow_type::CLASS, || Arc::new(ResetFlowType)),
        (form_flow_type::CLASS, || Arc::new(FormFlowType::default())),
    ]
};

/// The constructor of a core type class.
fn built_in(class: &str) -> Option<TypeConstructor> {
    let class = class.trim_start_matches('\\');
    BUILT_IN
        .iter()
        .find_map(|(name, constructor)| name.eq_ignore_ascii_case(class).then_some(*constructor))
}

/// The constructor of a type class: a core type or a registered one.
fn constructor(class: &str) -> Option<TypeConstructor> {
    if let Some(constructor) = built_in(class) {
        return Some(constructor);
    }
    TYPES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.trim_start_matches('\\').to_ascii_lowercase())
        .copied()
}

/// `class_exists($class) && is_subclass_of($class, FormTypeInterface::class)`:
/// a ported core type or a registered type class.
pub fn is_type_class(class: &str) -> bool {
    constructor(class).is_some()
}

/// `FormRegistry`: resolves the form types of its extensions.
pub struct FormRegistry {
    extensions: Vec<FormExtensionRef>,
    types: Mutex<Vec<(String, ResolvedFormTypeRef)>>,
    checked_types: Mutex<Vec<String>>,
    resolved_type_factory: ResolvedFormTypeFactoryRef,
    /// `$this->guesser`: unset until loaded (PHP's `false`).
    guesser: OnceLock<Option<FormTypeGuesserRef>>,
}

impl std::fmt::Debug for FormRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormRegistry").finish_non_exhaustive()
    }
}

impl FormRegistry {
    /// `new FormRegistry($extensions, $resolvedTypeFactory)`.
    pub fn new(
        extensions: Vec<FormExtensionRef>,
        resolved_type_factory: ResolvedFormTypeFactoryRef,
    ) -> Self {
        Self {
            extensions,
            types: Mutex::default(),
            checked_types: Mutex::default(),
            resolved_type_factory,
            guesser: OnceLock::new(),
        }
    }

    /// `resolveType($type)`.
    fn resolve_type(&self, type_: FormTypeRef) -> Result<ResolvedFormTypeRef, Error> {
        let parent_type = type_.get_parent();
        let fqcn = match type_.as_any().downcast_ref::<DataClassType>() {
            Some(type_) => type_.get_data_class().to_owned(),
            None => type_.class().to_owned(),
        };
        {
            let mut checked = self
                .checked_types
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if checked.contains(&fqcn) {
                let mut chain = checked.clone();
                chain.push(fqcn.clone());
                return Err(Error::new(
                    Class::Logic,
                    format!(
                        "Circular reference detected for form type \"{fqcn}\" ({}).",
                        chain.join(" > ")
                    ),
                ));
            }
            checked.push(fqcn.clone());
        }
        let result = (|| {
            let mut type_extensions = Vec::new();
            for extension in &self.extensions {
                type_extensions.extend(extension.get_type_extensions(&fqcn)?);
            }
            let parent = match &parent_type {
                Some(parent) => Some(self.get_type(parent)?),
                None => None,
            };
            self.resolved_type_factory
                .create_resolved_type(type_, type_extensions, parent)
        })();
        self.checked_types
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|c| *c != fqcn);
        result
    }
}

impl FormRegistryInterface for FormRegistry {
    fn get_type(&self, name: &str) -> Result<ResolvedFormTypeRef, Error> {
        if let Some((_, resolved)) = self
            .types
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(n, _)| n == name)
        {
            return Ok(Arc::clone(resolved));
        }
        let mut type_ = None;
        for extension in &self.extensions {
            if extension.has_type(name) {
                type_ = Some(extension.get_type(name)?);
                break;
            }
        }
        let type_ = match type_ {
            Some(type_) => type_,
            None => match constructor(name) {
                Some(constructor) => constructor(),
                None if crate::php::class_exists(name)
                    && class_attribute(name, AsFormType::CLASS).is_some() =>
                {
                    return Err(Error::new(
                        Class::InvalidArgument,
                        format!(
                            "Could not load type \"{name}\": the class uses the #[AsFormType] attribute but is not registered as a form type. Make sure the class is discovered by the service container."
                        ),
                    ));
                }
                None if crate::php::class_exists(name) => match OwnFormType::create(name)? {
                    Some(own) => Arc::new(own),
                    None => {
                        return Err(Error::new(
                            Class::InvalidArgument,
                            format!(
                                "Could not load type \"{name}\": class does not implement \"Symfony\\Component\\Form\\FormTypeInterface\"."
                            ),
                        ));
                    }
                },
                None => {
                    return Err(Error::new(
                        Class::InvalidArgument,
                        format!("Could not load type \"{name}\": class does not exist."),
                    ));
                }
            },
        };
        let resolved = self.resolve_type(type_)?;
        let mut resolved_types = self.types.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, existing)) = resolved_types.iter().find(|(n, _)| n == name) {
            return Ok(Arc::clone(existing));
        }
        resolved_types.push((name.to_owned(), Arc::clone(&resolved)));
        Ok(resolved)
    }

    fn has_type(&self, name: &str) -> bool {
        if self
            .types
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|(n, _)| n == name)
        {
            return true;
        }
        // PHP lets errors that are not the component's exceptions
        // through; here every error means the type is not there.
        self.get_type(name).is_ok()
    }

    fn get_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        if let Some(guesser) = self.guesser.get() {
            return Ok(guesser.clone());
        }
        let mut guessers = Vec::new();
        for extension in &self.extensions {
            if let Some(guesser) = extension.get_type_guesser()? {
                guessers.push(guesser);
            }
        }
        let guesser = (!guessers.is_empty())
            .then(|| Arc::new(FormTypeGuesserChain::new(guessers)) as FormTypeGuesserRef);
        Ok(self.guesser.get_or_init(|| guesser).clone())
    }

    fn get_extensions(&self) -> Vec<FormExtensionRef> {
        self.extensions.clone()
    }
}
