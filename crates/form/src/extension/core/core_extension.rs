//! Port of Symfony\Component\Form\Extension\Core\CoreExtension.php.
//!
//! It loads the core types that are ported: `FormType`, `TextType`,
//! `TextareaType`, `PasswordType`, `RangeType`, `ButtonType`, `SubmitType`,
//! `ResetType`, `CollectionType`, `FileType`, `CheckboxType`, `RadioType`,
//! `ChoiceType`, `CountryType`, `CurrencyType`, `DateIntervalType`,
//! `LanguageType`, `LocaleType`, `TimezoneType`, `IntegerType`,
//! `MoneyType`, `NumberType` and `PercentType`. The other types join as
//! they are ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/CoreExtension.php

use std::sync::Arc;

use symfony_property_access::PropertyAccess;
use symfony_translation_contracts::TranslatorInterface;

use crate::abstract_extension::{AbstractExtension, ExtensionLoader};
use crate::choice_list::factory::caching_factory_decorator::CachingFactoryDecorator;
use crate::choice_list::factory::choice_list_factory_interface::ChoiceListFactoryRef;
use crate::choice_list::factory::default_choice_list_factory::DefaultChoiceListFactory;
use crate::choice_list::factory::property_access_decorator::{
    PropertyAccessDecorator, PropertyAccessorRef,
};
use crate::exception::Error;
use crate::extension::core::types;
use crate::extension::core::types::{
    ButtonType, CheckboxType, ChoiceType, CollectionType, ColorType, CountryType, CurrencyType,
    DateIntervalType, EmailType, FileType, FormType, HiddenType, LanguageType, LocaleType,
    PasswordType, RadioType, RangeType, RepeatedType, ResetType, SearchType, SubmitType, TelType,
    TextType, TextareaType, TimezoneType, TransformationFailureExtension, UrlType,
};
use crate::flow::types as flow;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_interface::FormTypeRef;

/// The `load*()` methods of `CoreExtension`.
pub struct CoreLoader {
    property_accessor: PropertyAccessorRef,
    choice_list_factory: ChoiceListFactoryRef,
    translator: Option<Arc<dyn TranslatorInterface>>,
}

/// `CoreExtension`: the main form extension, with the core types.
pub type CoreExtension = AbstractExtension<CoreLoader>;

impl CoreLoader {
    /// `new CoreExtension($propertyAccessor, $choiceListFactory,
    /// $translator)`.
    pub fn new(
        property_accessor: Option<PropertyAccessorRef>,
        choice_list_factory: Option<ChoiceListFactoryRef>,
        translator: Option<Arc<dyn TranslatorInterface>>,
    ) -> Self {
        let property_accessor = property_accessor
            .unwrap_or_else(|| Arc::new(PropertyAccess::create_property_accessor()));
        let choice_list_factory = choice_list_factory.unwrap_or_else(|| {
            Arc::new(CachingFactoryDecorator::new(Arc::new(
                PropertyAccessDecorator::new(
                    Arc::new(DefaultChoiceListFactory),
                    Some(Arc::clone(&property_accessor)),
                ),
            )))
        });
        Self {
            property_accessor,
            choice_list_factory,
            translator,
        }
    }

    /// The choice list factory the choice types use.
    pub fn choice_list_factory(&self) -> &ChoiceListFactoryRef {
        &self.choice_list_factory
    }
}

/// `new CoreExtension()`.
pub fn core_extension() -> CoreExtension {
    AbstractExtension::new(CoreLoader::new(None, None, None))
}

impl ExtensionLoader for CoreLoader {
    fn load_types(&self) -> Result<Vec<FormTypeRef>, Error> {
        Ok(vec![
            Arc::new(FormType::new(Some(Arc::clone(&self.property_accessor)))),
            Arc::new(TextType),
            Arc::new(PasswordType),
            Arc::new(RangeType),
            Arc::new(ButtonType),
            Arc::new(SubmitType),
            Arc::new(ResetType),
            Arc::new(CollectionType),
            Arc::new(TextareaType),
            Arc::new(FileType::new(self.translator.clone())),
            Arc::new(CheckboxType),
            Arc::new(RadioType),
            Arc::new(ChoiceType::new(
                Some(Arc::clone(&self.choice_list_factory)),
                self.translator.clone(),
            )),
            Arc::new(CountryType),
            Arc::new(CurrencyType),
            Arc::new(DateIntervalType),
            Arc::new(LanguageType),
            Arc::new(LocaleType),
            Arc::new(TimezoneType),
            Arc::new(EmailType),
            Arc::new(HiddenType),
            Arc::new(SearchType),
            Arc::new(TelType),
            Arc::new(UrlType),
            Arc::new(ColorType::new(self.translator.clone())),
            Arc::new(RepeatedType),
            Arc::new(types::IntegerType),
            Arc::new(types::MoneyType),
            Arc::new(types::NumberType),
            Arc::new(types::PercentType),
            Arc::new(types::DateType),
            Arc::new(types::DateTimeType),
            Arc::new(types::TimeType),
            Arc::new(types::BirthdayType),
            Arc::new(types::WeekType),
            Arc::new(flow::ButtonFlowType),
            Arc::new(flow::FinishFlowType),
            Arc::new(flow::NavigatorFlowType),
            Arc::new(flow::NextFlowType),
            Arc::new(flow::PreviousFlowType),
            Arc::new(flow::FormFlowType::new(Some(Arc::clone(
                &self.property_accessor,
            )))),
        ])
    }

    fn load_type_extensions(&self) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(vec![Arc::new(TransformationFailureExtension::new(
            self.translator.clone(),
        ))])
    }
}
