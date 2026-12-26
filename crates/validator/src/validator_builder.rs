//! Port of Symfony\Component\Validator\ValidatorBuilder.php: configures
//! and builds a [`RecursiveValidator`].
//!
//! The XML and YAML mappings need the features `xml` and `yaml` (upstream
//! needs symfony/config and symfony/yaml installed for them).
//! `setMappingCache()` takes any psr-cache pool ([`MetadataCache`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ValidatorBuilder.php

use std::sync::Arc;

use symfony_translation_contracts::{LocaleAwareInterface, TranslatorTrait};

use crate::constraint_validator_factory::{
    ConstraintValidatorFactory, ConstraintValidatorFactoryInterface,
};
use crate::context::execution_context::TranslatorRef;
use crate::context::execution_context_factory::ExecutionContextFactory;
use crate::exception::{Class, Error};
use crate::mapping::factory::MetadataFactoryInterface;
use crate::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
use crate::mapping::factory::metadata_cache::MetadataCache;
use crate::mapping::factory::shared_metadata_factory::SharedMetadataFactory;
use crate::mapping::loader::loader_chain::MappedClasses;
use crate::mapping::loader::{AttributeLoader, LoaderChain, LoaderInterface, StaticMethodLoader};
use crate::object_initializer_interface::ObjectInitializerInterface;
use crate::validator::recursive_contextual_validator::GroupProviderLocator;
use crate::validator::recursive_validator::RecursiveValidator;
use crate::violation::constraint_violation_builder::TranslationDomain;

const MAPPINGS_AFTER_FACTORY: &str = "You cannot add custom mappings after setting a custom metadata factory. Configure your metadata factory instead.";

/// `ValidatorBuilder`.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two independent flags, set by their own methods"
)]
pub struct ValidatorBuilder {
    initializers: Vec<Arc<dyn ObjectInitializerInterface>>,
    loaders: Vec<Arc<dyn LoaderInterface>>,
    xml_mappings: Vec<String>,
    yaml_mappings: Vec<String>,
    method_mappings: Vec<String>,
    /// Each class and the classes whose attributes it gets.
    attribute_mappings: Vec<(String, Vec<String>)>,
    /// Each mapping file and the classes it maps.
    mapped_classes: Vec<(String, Vec<String>)>,
    enable_attribute_mapping: bool,
    metadata_factory: Option<Arc<dyn MetadataFactoryInterface>>,
    mapping_cache: Option<Arc<dyn MetadataCache>>,
    shared_metadata_key: Option<String>,
    validator_factory: Option<Arc<dyn ConstraintValidatorFactoryInterface>>,
    group_provider_locator: Option<Arc<dyn GroupProviderLocator>>,
    translator: Option<TranslatorRef>,
    translation_domain: TranslationDomain,
    property_metadata_existence_check: bool,
}

impl std::fmt::Debug for ValidatorBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValidatorBuilder")
            .field("xml_mappings", &self.xml_mappings)
            .field("yaml_mappings", &self.yaml_mappings)
            .field("method_mappings", &self.method_mappings)
            .field("attribute_mappings", &self.attribute_mappings)
            .field("enable_attribute_mapping", &self.enable_attribute_mapping)
            .field("translation_domain", &self.translation_domain)
            .finish_non_exhaustive()
    }
}

impl ValidatorBuilder {
    /// `new ValidatorBuilder()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `ValidatorException` of the mapping methods once a metadata
    /// factory is set.
    fn check_no_metadata_factory(&self, message: &str) -> Result<(), Error> {
        if self.metadata_factory.is_some() {
            return Err(Error::new(Class::Validator, message));
        }
        Ok(())
    }

    /// `addObjectInitializer($initializer)`.
    pub fn add_object_initializer(
        &mut self,
        initializer: Arc<dyn ObjectInitializerInterface>,
    ) -> &mut Self {
        self.initializers.push(initializer);
        self
    }

    /// `addObjectInitializers($initializers)`.
    pub fn add_object_initializers(
        &mut self,
        initializers: impl IntoIterator<Item = Arc<dyn ObjectInitializerInterface>>,
    ) -> &mut Self {
        self.initializers.extend(initializers);
        self
    }

    /// `addXmlMapping($path)`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    #[cfg(feature = "xml")]
    pub fn add_xml_mapping(&mut self, path: &str) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(MAPPINGS_AFTER_FACTORY)?;
        self.xml_mappings.push(path.to_owned());
        Ok(self)
    }

    /// `addXmlMappings($paths)`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    #[cfg(feature = "xml")]
    pub fn add_xml_mappings(
        &mut self,
        paths: impl IntoIterator<Item = String>,
    ) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(MAPPINGS_AFTER_FACTORY)?;
        self.xml_mappings.extend(paths);
        Ok(self)
    }

    /// `addYamlMapping($path)`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    #[cfg(feature = "yaml")]
    pub fn add_yaml_mapping(&mut self, path: &str) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(MAPPINGS_AFTER_FACTORY)?;
        self.yaml_mappings.push(path.to_owned());
        Ok(self)
    }

    /// `addYamlMappings($paths)`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    #[cfg(feature = "yaml")]
    pub fn add_yaml_mappings(
        &mut self,
        paths: impl IntoIterator<Item = String>,
    ) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(MAPPINGS_AFTER_FACTORY)?;
        self.yaml_mappings.extend(paths);
        Ok(self)
    }

    /// `addAttributeMappings($classes)`: `array_merge_recursive()`, so
    /// the source classes of a class given twice are appended.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    pub fn add_attribute_mappings(
        &mut self,
        classes: impl IntoIterator<Item = (String, Vec<String>)>,
    ) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(MAPPINGS_AFTER_FACTORY)?;
        for (class, sources) in classes {
            match self
                .attribute_mappings
                .iter_mut()
                .find(|(c, _)| *c == class)
            {
                Some((_, existing)) => existing.extend(sources),
                None => self.attribute_mappings.push((class, sources)),
            }
        }
        Ok(self)
    }

    /// `addMappedClasses($classesByFile)`: declares which classes the
    /// given mapping files map. A file that is not in the list is read for
    /// every class.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    pub fn add_mapped_classes(
        &mut self,
        classes_by_file: impl IntoIterator<Item = (String, Vec<String>)>,
    ) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(MAPPINGS_AFTER_FACTORY)?;
        for (file, classes) in classes_by_file {
            match self.mapped_classes.iter_mut().find(|(f, _)| *f == file) {
                Some((_, existing)) => *existing = classes,
                None => self.mapped_classes.push((file, classes)),
            }
        }
        Ok(self)
    }

    /// `addMethodMapping($methodName)`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    pub fn add_method_mapping(&mut self, method_name: &str) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(MAPPINGS_AFTER_FACTORY)?;
        self.method_mappings.push(method_name.to_owned());
        Ok(self)
    }

    /// `addMethodMappings($methodNames)`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    pub fn add_method_mappings(
        &mut self,
        method_names: impl IntoIterator<Item = String>,
    ) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(MAPPINGS_AFTER_FACTORY)?;
        self.method_mappings.extend(method_names);
        Ok(self)
    }

    /// `enableAttributeMapping()`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    pub fn enable_attribute_mapping(&mut self) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(
            "You cannot enable attribute mapping after setting a custom metadata factory. Configure your metadata factory instead.",
        )?;
        self.enable_attribute_mapping = true;
        Ok(self)
    }

    /// `disableAttributeMapping()`.
    pub fn disable_attribute_mapping(&mut self) -> &mut Self {
        self.enable_attribute_mapping = false;
        self
    }

    /// `setMetadataFactory($metadataFactory)`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once mappings are added.
    pub fn set_metadata_factory(
        &mut self,
        metadata_factory: Arc<dyn MetadataFactoryInterface>,
    ) -> Result<&mut Self, Error> {
        if !self.xml_mappings.is_empty()
            || !self.yaml_mappings.is_empty()
            || !self.method_mappings.is_empty()
            || !self.attribute_mappings.is_empty()
            || self.enable_attribute_mapping
        {
            return Err(Error::new(
                Class::Validator,
                "You cannot set a custom metadata factory after adding custom mappings. You should do either of both.",
            ));
        }
        self.metadata_factory = Some(metadata_factory);
        Ok(self)
    }

    /// `setMappingCache($cache)`.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    pub fn set_mapping_cache(&mut self, cache: Arc<dyn MetadataCache>) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(
            "You cannot set a custom mapping cache after setting a custom metadata factory. Configure your metadata factory instead.",
        )?;
        self.mapping_cache = Some(cache);
        Ok(self)
    }

    /// `setSharedMetadataKey($key)`: the validators created with the same
    /// key share the metadata they load. They must use the same mapping.
    ///
    /// # Errors
    ///
    /// A `ValidatorException` once a metadata factory is set.
    pub fn set_shared_metadata_key(&mut self, key: Option<&str>) -> Result<&mut Self, Error> {
        self.check_no_metadata_factory(
            "You cannot set a shared metadata key after setting a custom metadata factory. Configure your metadata factory instead.",
        )?;
        self.shared_metadata_key = key.map(str::to_owned);
        Ok(self)
    }

    /// `setConstraintValidatorFactory($validatorFactory)`.
    pub fn set_constraint_validator_factory(
        &mut self,
        validator_factory: Arc<dyn ConstraintValidatorFactoryInterface>,
    ) -> &mut Self {
        self.validator_factory = Some(validator_factory);
        self
    }

    /// `setGroupProviderLocator($groupProviderLocator)`.
    pub fn set_group_provider_locator(
        &mut self,
        group_provider_locator: Arc<dyn GroupProviderLocator>,
    ) -> &mut Self {
        self.group_provider_locator = Some(group_provider_locator);
        self
    }

    /// `setTranslator($translator)`.
    pub fn set_translator(&mut self, translator: TranslatorRef) -> &mut Self {
        self.translator = Some(translator);
        self
    }

    /// `setTranslationDomain($translationDomain)`: `None` is the
    /// translator's default domain.
    pub fn set_translation_domain(&mut self, translation_domain: Option<&str>) -> &mut Self {
        self.translation_domain = translation_domain.map_or(TranslationDomain::Default, |d| {
            TranslationDomain::Domain(d.to_owned())
        });
        self
    }

    /// `disableTranslation()`.
    pub fn disable_translation(&mut self) -> &mut Self {
        self.translation_domain = TranslationDomain::Disabled;
        self
    }

    /// `enablePropertyMetadataExistenceCheck()`.
    pub fn enable_property_metadata_existence_check(&mut self) -> &mut Self {
        self.property_metadata_existence_check = true;
        self
    }

    /// `addLoader($loader)`.
    pub fn add_loader(&mut self, loader: Arc<dyn LoaderInterface>) -> &mut Self {
        self.loaders.push(loader);
        self
    }

    /// `getLoaders()`.
    pub fn get_loaders(&self) -> Vec<Arc<dyn LoaderInterface>> {
        self.create_loaders().0
    }

    /// `createLoaders()`: the loaders, and the classes that the loaders of
    /// mapping files map.
    fn create_loaders(&self) -> (Vec<Arc<dyn LoaderInterface>>, MappedClasses) {
        let mut loaders: Vec<Arc<dyn LoaderInterface>> = Vec::new();
        let mut mapped_classes = MappedClasses::new();

        let files = self.xml_mappings.iter().chain(&self.yaml_mappings);
        for (position, file) in files.enumerate() {
            if let Some((_, classes)) = self.mapped_classes.iter().find(|(f, _)| f == file) {
                mapped_classes.push((position, classes.iter().cloned().collect()));
            }
        }

        #[cfg(feature = "xml")]
        for xml_mapping in &self.xml_mappings {
            loaders.push(Arc::new(crate::mapping::loader::XmlFileLoader::new(
                xml_mapping.as_str(),
            )));
        }

        #[cfg(feature = "yaml")]
        for yaml_mapping in &self.yaml_mappings {
            loaders.push(Arc::new(crate::mapping::loader::YamlFileLoader::new(
                yaml_mapping.as_str(),
            )));
        }

        for method_name in &self.method_mappings {
            loaders.push(Arc::new(StaticMethodLoader::new(method_name)));
        }

        if self.enable_attribute_mapping || !self.attribute_mappings.is_empty() {
            loaders.push(Arc::new(AttributeLoader::new(
                self.enable_attribute_mapping,
                self.attribute_mappings.clone(),
            )));
        }

        loaders.extend(self.loaders.iter().cloned());
        (loaders, mapped_classes)
    }

    /// `getValidator()`.
    pub fn get_validator(&self) -> Arc<RecursiveValidator> {
        let metadata_factory = self.metadata_factory.clone().unwrap_or_else(|| {
            let (mut loaders, mapped_classes) = self.create_loaders();
            let loader: Option<Arc<dyn LoaderInterface>> =
                if loaders.len() > 1 || !mapped_classes.is_empty() {
                    Some(Arc::new(LoaderChain::from_parts(loaders, mapped_classes)))
                } else {
                    loaders.pop()
                };
            let metadata_factory = Arc::new(LazyLoadingMetadataFactory::with_cache(
                loader,
                self.mapping_cache.clone(),
            ));
            match &self.shared_metadata_key {
                Some(key) => Arc::new(SharedMetadataFactory::new(metadata_factory, key.as_str())),
                None => metadata_factory,
            }
        });

        let validator_factory = self
            .validator_factory
            .clone()
            .unwrap_or_else(|| Arc::new(ConstraintValidatorFactory::default()));

        let translator = self.translator.clone().unwrap_or_else(|| {
            let mut translator = TranslatorTrait::new();
            // Force the locale to be 'en' when no translator is provided
            // rather than relying on the Intl default locale. This avoids
            // depending on Intl or the stub implementation being
            // available. It also ensures that Symfony validation messages
            // are pluralized properly even when the default locale gets
            // changed because they are in English.
            translator.set_locale("en");
            Arc::new(translator)
        });

        let context_factory = Arc::new(ExecutionContextFactory::new(
            translator,
            self.translation_domain.clone(),
        ));

        RecursiveValidator::new(
            context_factory,
            metadata_factory,
            validator_factory,
            self.initializers.clone(),
            self.group_provider_locator.clone(),
            self.property_metadata_existence_check,
        )
    }
}
