//! Port of Symfony\Component\Form\Extension\Validator\ValidatorExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/ValidatorExtension.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use symfony_http_foundation::{file, uploaded_file};
use symfony_translation_contracts::TranslatorInterface;
use symfony_type_info::class_table;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::arguments::{self, Signature};
use symfony_validator::constraints::traverse::Traverse;
use symfony_validator::mapping::MetadataInterface;
use symfony_validator::mapping::class_metadata::SharedClassMetadata;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};
use symfony_validator::validator::ValidatorInterface;

use super::constraints::{Form, FormValidator};
use super::types::{
    BoundsTypeValidatorExtension, FormTypeValidatorExtension, RepeatedTypeValidatorExtension,
    SubmitTypeValidatorExtension,
};
use super::validator_type_guesser::ValidatorTypeGuesser;
use super::violation_mapper::ViolationMapperInterface;
use crate::abstract_extension::{AbstractExtension, ExtensionLoader};
use crate::exception::Error;
use crate::form_renderer::FormRendererInterface;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_guesser_interface::FormTypeGuesserRef;

/// `Form::class`.
pub const FORM_CLASS: &str = "Symfony\\Component\\Form\\Form";
const FORM_INTERFACE: &str = "Symfony\\Component\\Form\\FormInterface";
const CLEARABLE_ERRORS_INTERFACE: &str = "Symfony\\Component\\Form\\ClearableErrorsInterface";
const TRAVERSE_CLASS: &str = "Symfony\\Component\\Validator\\Constraints\\Traverse";

/// What `new ValidatorExtension(...)` loads: the validator type
/// extensions and the [`ValidatorTypeGuesser`].
pub struct ValidatorLoader {
    validator: Arc<dyn ValidatorInterface>,
    violation_mapper: Option<Arc<dyn ViolationMapperInterface>>,
    form_renderer: Option<Arc<dyn FormRendererInterface>>,
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl fmt::Debug for ValidatorLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ValidatorLoader").finish_non_exhaustive()
    }
}

/// `ValidatorExtension`.
pub type ValidatorExtension = AbstractExtension<ValidatorLoader>;

/// Declares the classes PHP's autoloader would give the validator: the
/// `Form` class and its interfaces (for its metadata), with its
/// attributes, and the [`Form`] constraint (`new Form(...)`) with its
/// `FormValidator`.
pub fn register_classes() {
    if !class_table::interface_exists(FORM_INTERFACE) {
        class_table::declare_interface(
            FORM_INTERFACE,
            &["ArrayAccess", "Traversable", "Countable"],
        );
    }
    if !class_table::interface_exists(CLEARABLE_ERRORS_INTERFACE) {
        class_table::declare_interface(CLEARABLE_ERRORS_INTERFACE, &[]);
    }
    if !class_table::class_exists(FORM_CLASS) {
        let mut info = ClassInfo::new(FORM_CLASS);
        info.interfaces = [
            "IteratorAggregate",
            "Traversable",
            FORM_INTERFACE,
            "ArrayAccess",
            "Countable",
            CLEARABLE_ERRORS_INTERFACE,
        ]
        .map(str::to_owned)
        .to_vec();
        class_table::declare_class(info);
    }
    // `FormFlow extends Form` (its metadata has the `Form` constraint too)
    if !class_table::interface_exists(crate::flow::form_flow::INTERFACE) {
        class_table::declare_interface(crate::flow::form_flow::INTERFACE, &[FORM_INTERFACE]);
    }
    if !class_table::class_exists(crate::flow::form_flow::CLASS) {
        let mut info = ClassInfo::new(crate::flow::form_flow::CLASS);
        info.parents = vec![FORM_CLASS.to_owned()];
        info.interfaces = [
            crate::flow::form_flow::INTERFACE,
            "IteratorAggregate",
            "Traversable",
            FORM_INTERFACE,
            "ArrayAccess",
            "Countable",
            CLEARABLE_ERRORS_INTERFACE,
        ]
        .map(str::to_owned)
        .to_vec();
        class_table::declare_class(info);
    }
    // the data of a `FileType` form
    let files = [uploaded_file::CLASS, file::CLASS, "SplFileInfo"];
    for (position, name) in files.iter().enumerate() {
        if !class_table::class_exists(name) {
            let mut info = ClassInfo::new(name);
            let parents = &files[position + 1..];
            info.parents = parents.iter().map(|&name| name.to_owned()).collect();
            info.interfaces = vec!["Stringable".to_owned()];
            class_table::declare_class(info);
        }
    }
    symfony_validator::constraints::register_validator(
        &format!("{}Validator", Form::CLASS),
        || Some(FormValidator::create()),
    );
    // `#[AssertForm]` builds `new Form(...)`.
    arguments::register(
        Signature {
            class: Form::CLASS,
            parameters: &["options", "groups", "payload"],
            required: 0,
        },
        |bound| {
            bound.no_options("mixed")?;
            let form: ConstraintRef = Arc::new(Form::new(bound.common()?));
            Ok(form)
        },
    );
    // `#[AssertForm] #[Traverse(false)] class Form`, for the attribute
    // loader of a validator (FrameworkBundle maps the class).
    if attribute::get(FORM_CLASS).is_none() {
        attribute::declare(
            FORM_CLASS,
            ClassAttributes {
                class: vec![
                    Attribute::new(Form::CLASS),
                    Attribute::new(TRAVERSE_CLASS).with(Argument::Value(Value::Bool(false))),
                ],
                ..ClassAttributes::default()
            },
        );
    }
}

impl ValidatorLoader {
    /// `new ValidatorExtension($validator, $violationMapper,
    /// $formRenderer, $translator)`: adds the `Form` and `Traverse(false)`
    /// constraints to the metadata of the `Form` class, unless it has a
    /// `Form` constraint already.
    ///
    /// # Errors
    ///
    /// What reading or changing the metadata throws.
    pub fn new(
        validator: Arc<dyn ValidatorInterface>,
        violation_mapper: Option<Arc<dyn ViolationMapperInterface>>,
        form_renderer: Option<Arc<dyn FormRendererInterface>>,
        translator: Option<Arc<dyn TranslatorInterface>>,
    ) -> Result<Self, Error> {
        register_classes();

        let to_form = |e: symfony_validator::Error| Error::php(e.to_thrown());
        let metadata = validator
            .get_metadata_for(&Value::from(FORM_CLASS))
            .map_err(to_form)?;

        // Register the form constraints in the validator programmatically
        // (without a container, which loads validation.xml).
        if let Some(metadata) = metadata.downcast_ref::<SharedClassMetadata>() {
            let has_form_constraint = metadata
                .read()
                .get_constraints()
                .iter()
                .any(|constraint| constraint.downcast_ref::<Form>().is_some());
            if !has_form_constraint {
                let mut metadata = metadata.write();
                let form: ConstraintRef = Arc::new(Form::new(Common::default()));
                metadata.add_constraint(form).map_err(to_form)?;
                let traverse: ConstraintRef = Arc::new(Traverse::new(Some(false)));
                metadata.add_constraint(traverse).map_err(to_form)?;
            }
        }

        Ok(Self {
            validator,
            violation_mapper,
            form_renderer,
            translator,
        })
    }
}

impl ExtensionLoader for ValidatorLoader {
    fn load_type_extensions(&self) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(vec![
            Arc::new(FormTypeValidatorExtension::new(
                Arc::clone(&self.validator),
                self.violation_mapper.clone(),
                self.form_renderer.clone(),
                self.translator.clone(),
            )),
            Arc::new(BoundsTypeValidatorExtension),
            Arc::new(RepeatedTypeValidatorExtension),
            Arc::new(SubmitTypeValidatorExtension),
        ])
    }

    fn load_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        let metadata_factory: Arc<dyn MetadataFactoryInterface> = self.validator.clone();
        Ok(Some(Arc::new(ValidatorTypeGuesser::new(metadata_factory))))
    }
}

/// `new ValidatorExtension($validator, $violationMapper, $formRenderer,
/// $translator)`.
///
/// # Errors
///
/// What reading or changing the metadata of the `Form` class throws.
pub fn validator_extension(
    validator: Arc<dyn ValidatorInterface>,
    violation_mapper: Option<Arc<dyn ViolationMapperInterface>>,
    form_renderer: Option<Arc<dyn FormRendererInterface>>,
    translator: Option<Arc<dyn TranslatorInterface>>,
) -> Result<ValidatorExtension, Error> {
    ValidatorLoader::new(validator, violation_mapper, form_renderer, translator)
        .map(AbstractExtension::new)
}
