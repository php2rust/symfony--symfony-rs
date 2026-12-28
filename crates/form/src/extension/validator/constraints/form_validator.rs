//! Port of Symfony\Component\Form\Extension\Validator\Constraints\FormValidator.php.
//!
//! Form flows are not ported: a form is never the current step of a flow.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/Constraints/FormValidator.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_validator::constraint::{Constraint, ConstraintRef, DEFAULT_GROUP};
use symfony_validator::constraint_validator::ConstraintValidatorInterface;
use symfony_validator::constraint_validator_factory::ConstraintValidatorRef;
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraint_violation_list::ConstraintViolationList;
use symfony_validator::constraints::group_sequence::{GroupSequence, Step};
use symfony_validator::constraints::valid::Valid;
use symfony_validator::constraints::{Common, expect_constraint};
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::groups::{Group, Groups};
use symfony_validator::validator::Constraints;

use super::form::Form;
use crate::callable::Callable;
use crate::exception::{Class, Error as FormError, MissingConstructorArguments};
use crate::form_interface::{FormRef, form_object, form_of};
use crate::php;

type ValidatorError = symfony_validator::Error;

/// A form-component error, as the validator passes it on.
fn to_validator(error: &crate::exception::Error) -> ValidatorError {
    ValidatorError::php(error.to_thrown())
}

/// What `getValidationGroups()` gives: a group sequence, or a list of
/// groups (names and sequences), or `false`: a callable that skips the
/// constraints.
#[derive(Debug, Clone)]
enum ValidationGroups {
    Sequence(GroupSequence),
    List(Vec<Group>),
    Skip,
}

/// The groups a parent chose for a child, or `None` for `false`.
type ResolvedGroups = Vec<(FormRef, Option<Vec<Group>>)>;

/// `FormValidator`: the validator of the [`Form`] constraint.
#[derive(Default)]
pub struct FormValidator {
    /// `$resolvedGroups`: the groups a parent chose for its children.
    resolved_groups: Mutex<ResolvedGroups>,
}

impl fmt::Debug for FormValidator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FormValidator").finish_non_exhaustive()
    }
}

/// `$validator->atPath($path)->validate($value, $constraints, $groups)`
/// with `$validator = $context->getValidator()->inContext($context)`.
fn validate_at(
    context: &mut ExecutionContext,
    path: &str,
    value: &Value,
    constraints: Option<Constraints>,
    groups: Option<Groups>,
) -> Result<(), ValidatorError> {
    let validator = context.get_validator();
    let mut contextual = validator.in_context(context);
    contextual.at_path(path)?;
    contextual.validate(value, constraints, groups)
}

/// `$this->context->setNode($this->context->getValue(), $field,
/// $this->context->getMetadata(), $this->context->getPropertyPath())`.
fn set_field_node(context: &mut ExecutionContext, field: &FormRef) {
    let value = context.node_value().clone();
    let metadata = context.get_metadata().cloned();
    let property_path = context.get_property_path("");
    let object = form_object(field).as_object().cloned();
    context.set_node(value, object, metadata, &property_path);
}

/// `$formConstraint` as a shared constraint: the context's constraint
/// when it is the same object (as the validator passes it), else a copy.
fn shared_constraint(context: &ExecutionContext, constraint: &Form) -> ConstraintRef {
    if let Some(current) = context.get_constraint()
        && std::ptr::addr_eq(Arc::as_ptr(current), std::ptr::from_ref(constraint))
    {
        return Arc::clone(current);
    }
    constraint.clone_constraint()
}

/// `in_array($group, $constraint->groups, true)`.
fn in_groups(group: &str, constraint: &dyn Constraint) -> bool {
    constraint.groups().iter().any(|g| g == group)
}

/// `(array) $group` of one step of a group sequence.
fn step_groups(step: &Step) -> Vec<String> {
    match step {
        Step::Group(group) => vec![group.clone()],
        Step::Groups(groups) => groups.clone(),
    }
}

/// `getConstraintsInGroups($constraints, $group)`.
fn constraints_in_groups(constraints: &[ConstraintRef], groups: &[String]) -> Vec<ConstraintRef> {
    constraints
        .iter()
        .filter(|constraint| groups.iter().any(|group| in_groups(group, &***constraint)))
        .cloned()
        .collect()
}

/// `\is_object($data) || \is_array($data)`.
const fn is_object_or_array(data: &Value) -> bool {
    matches!(data, Value::Object(_) | Value::Array(_))
}

/// The groups of a list as the validator takes them.
fn names(groups: &[String]) -> Groups {
    Groups::List(groups.iter().cloned().map(Group::Name).collect())
}

impl FormValidator {
    /// `new FormValidator()` as a constraint validator.
    pub fn create() -> ConstraintValidatorRef {
        Arc::new(Self::default())
    }

    fn resolved_groups(&self) -> std::sync::MutexGuard<'_, ResolvedGroups> {
        self.resolved_groups
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn set_resolved_groups(&self, form: &FormRef, groups: Option<Vec<Group>>) {
        let mut resolved = self.resolved_groups();
        if let Some(entry) = resolved.iter_mut().find(|(f, _)| Arc::ptr_eq(f, form)) {
            entry.1 = groups;
        } else {
            resolved.push((form.clone(), groups));
        }
    }

    /// `getValidationGroups($form)`.
    fn get_validation_groups(&self, form: &FormRef) -> Result<ValidationGroups, ValidatorError> {
        // The clicked button of the whole form tree.
        let clicked_button = if form.has_clicked_button_method() {
            form.get_clicked_button()
        } else {
            None
        };

        if let Some(button) = clicked_button {
            let groups = button
                .get_config()
                .get_option("validation_groups", Value::Null);
            if !groups.is_null() {
                return Self::resolve_validation_groups(&groups, form);
            }
        }

        let mut current = Some(form.clone());
        while let Some(form) = current {
            let groups = form
                .get_config()
                .get_option("validation_groups", Value::Null);
            if !groups.is_null() {
                return Self::resolve_validation_groups(&groups, &form);
            }

            if let Some((_, groups)) = self
                .resolved_groups()
                .iter()
                .find(|(f, _)| Arc::ptr_eq(f, &form))
            {
                return Ok(groups
                    .clone()
                    .map_or(ValidationGroups::Skip, ValidationGroups::List));
            }

            current = form.get_parent();
        }

        Ok(ValidationGroups::List(vec![Group::from(DEFAULT_GROUP)]))
    }

    /// `isCurrentFlowStep($form)`.
    fn is_current_flow_step(form: &FormRef) -> bool {
        form.get_parent().is_some_and(|parent| {
            crate::flow::form_flow::FormFlow::of(&parent)
                .is_some_and(|flow| form.get_name() == flow.get_cursor().get_current_step())
        })
    }

    /// `resolveValidationGroups($groups, $form)`.
    fn resolve_validation_groups(
        groups: &Value,
        form: &FormRef,
    ) -> Result<ValidationGroups, ValidatorError> {
        let groups = match Callable::from_value(groups) {
            Some(callable) if !matches!(groups, Value::String(_)) => callable
                .call(&[form_object(form)])
                .map_err(|e| to_validator(&e))?,
            _ => groups.clone(),
        };

        // A callable may return false to skip the constraints
        if matches!(groups, Value::Bool(false)) {
            return Ok(ValidationGroups::Skip);
        }

        if let Some(Group::Sequence(sequence)) = Group::from_value(&groups) {
            return Ok(ValidationGroups::Sequence(sequence));
        }

        // `(array) $groups`
        let list = match &groups {
            Value::Array(array) => array.values().cloned().collect(),
            Value::Null => Vec::new(),
            other => vec![other.clone()],
        };
        let groups = list
            .iter()
            .map(|group| match Group::from_value(group) {
                Some(group) => Ok(group),
                None => php::string_cast(group)
                    .map(|name| Group::Name(name.to_string_lossy().into_owned()))
                    .map_err(|e| to_validator(&e)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ValidationGroups::List(groups))
    }

    /// The validation of a submitted, synchronized form.
    #[expect(
        clippy::too_many_lines,
        reason = "one function, as upstream's validate()"
    )]
    fn validate_submitted(
        &self,
        form: &FormRef,
        form_constraint: &Form,
        context: &mut ExecutionContext,
    ) -> Result<(), ValidatorError> {
        let config = form.get_config();
        // Validate the form data only if transformation succeeded.
        let groups = self.get_validation_groups(form)?;

        // A "validation_groups" callable returning false only skips the constraints:
        // unlike the false option value, transformation failures of the children and
        // extra fields are still reported
        if matches!(&groups, ValidationGroups::List(list) if list.is_empty()) {
            return Ok(());
        }

        let data = form.get_data().map_err(|e| to_validator(&e))?;
        // Validate the data of the root form and of the current step of a
        // flow against its own constraints
        let validate_data_graph = (form.is_root()
            || (Self::is_current_flow_step(form) && !form.get_config().get_inherit_data()))
            && is_object_or_array(&data)
            && match &groups {
                ValidationGroups::List(_) => true,
                ValidationGroups::Sequence(sequence) => !sequence.groups.is_empty(),
                ValidationGroups::Skip => false,
            };

        // The constraints defined in the form.
        let constraints = if matches!(groups, ValidationGroups::Skip) {
            Vec::new()
        } else {
            Constraints::from_value(
                &config.get_option("constraints", Value::Array(PhpArray::new())),
            )?
            .map_or_default(|constraints| constraints.to_list())
        };

        let has_children = form.count() > 0;

        if has_children && form.is_root() {
            self.resolved_groups().clear();
        }

        match groups {
            ValidationGroups::Sequence(sequence) => {
                // Validate the data, the form AND nested fields in sequence.
                let violations_count = context.get_violations().count();

                for step in &sequence.groups {
                    let step_names = step_groups(step);
                    let step_group = match step {
                        Step::Group(name) => Groups::One(Group::Name(name.clone())),
                        Step::Groups(list) => names(list),
                    };
                    if validate_data_graph {
                        validate_at(context, "data", &data, None, Some(step_group.clone()))?;
                    }

                    let grouped = constraints_in_groups(&constraints, &step_names);
                    if !grouped.is_empty() {
                        validate_at(
                            context,
                            "data",
                            &data,
                            Some(Constraints::List(grouped)),
                            Some(step_group.clone()),
                        )?;
                    }

                    for (_, field) in form.all() {
                        if field.is_submitted() {
                            // Validate this field in one group only, else
                            // resolving the groups would reuse the same
                            // sequence recursively.
                            self.set_resolved_groups(
                                &field,
                                Some(step_names.iter().cloned().map(Group::Name).collect()),
                            );
                            let field_form_constraint = Form::new(Common::default());
                            field_form_constraint.base.set_groups(step_names.clone());
                            set_field_node(context, &field);
                            validate_at(
                                context,
                                &format!("children[{}]", field.get_name()),
                                &form_object(&field),
                                Some(Constraints::One(Arc::new(field_form_constraint))),
                                Some(step_group.clone()),
                            )?;
                        }
                    }

                    if violations_count < context.get_violations().count() {
                        break;
                    }
                }
            }
            ValidationGroups::List(groups) => {
                if validate_data_graph {
                    validate_at(
                        context,
                        "data",
                        &data,
                        None,
                        Some(Groups::List(groups.clone())),
                    )?;
                }

                let mut grouped: Vec<(String, Vec<ConstraintRef>)> = Vec::new();

                for constraint in &constraints {
                    // For the "Valid" constraint, validate the data in all
                    // groups.
                    if constraint.downcast_ref::<Valid>().is_some() {
                        if is_object_or_array(&data) {
                            validate_at(
                                context,
                                "data",
                                &data,
                                Some(Constraints::One(constraint.clone())),
                                Some(Groups::List(groups.clone())),
                            )?;
                        }
                        continue;
                    }

                    // Otherwise validate a constraint only once, for the
                    // first matching group.
                    for group in &groups {
                        let Group::Name(group) = group else { continue };
                        if in_groups(group, &**constraint) {
                            match grouped.iter_mut().find(|(g, _)| g == group) {
                                Some((_, list)) => list.push(constraint.clone()),
                                None => grouped.push((group.clone(), vec![constraint.clone()])),
                            }
                            // Prevent duplicate validation.
                            if !constraint.is_composite() {
                                break;
                            }
                        }
                    }
                }

                for (group, constraints) in grouped {
                    validate_at(
                        context,
                        "data",
                        &data,
                        Some(Constraints::List(constraints)),
                        Some(Groups::One(Group::Name(group))),
                    )?;
                }

                self.validate_fields(form, form_constraint, Some(&groups), context)?;
            }
            ValidationGroups::Skip => {
                self.validate_fields(form, form_constraint, None, context)?;
            }
        }

        if has_children && form.is_root() {
            // Free the storage.
            self.resolved_groups().clear();
        }
        Ok(())
    }

    /// The validation of the submitted fields in the groups of their
    /// parent.
    fn validate_fields(
        &self,
        form: &FormRef,
        form_constraint: &Form,
        groups: Option<&[Group]>,
        context: &mut ExecutionContext,
    ) -> Result<(), ValidatorError> {
        for (_, field) in form.all() {
            if field.is_submitted() {
                self.set_resolved_groups(&field, groups.map(<[Group]>::to_vec));
                set_field_node(context, &field);
                validate_at(
                    context,
                    &format!("children[{}]", field.get_name()),
                    &form_object(&field),
                    Some(Constraints::One(shared_constraint(
                        context,
                        form_constraint,
                    ))),
                    None,
                )?;
            }
        }
        Ok(())
    }

    /// The validation of a form that is not synchronized.
    fn validate_not_synchronized(
        &self,
        form: &FormRef,
        form_constraint: &Form,
        context: &mut ExecutionContext,
    ) -> Result<(), ValidatorError> {
        let config = form.get_config();
        let children_synchronized =
            validate_unsynchronized_children(form, form_constraint, "", context)?;

        // Mark the form with an error if it is not synchronized BUT all of
        // its children are: else the error shows on a child already.
        let failure = form.get_transformation_failure();

        if let Some(failure) = &failure
            && let Class::MissingConstructorArguments(missing) = &failure.class
        {
            return self.validate_empty_arguments(form, failure, missing, form_constraint, context);
        }

        if !children_synchronized {
            return Ok(());
        }

        let view_data = form.get_view_data().map_err(|e| to_validator(&e))?;
        let client_data_as_string = string_or_type(&view_data)?;

        let invalid_message = failure.as_ref().and_then(|failure| {
            failure
                .invalid_message()
                .and_then(|invalid| invalid.message.clone())
        });
        let message = match invalid_message {
            Some(message) => Value::from(message),
            None => config.get_option("invalid_message", Value::Null),
        };
        let message = php::string_cast(&message).map_err(|e| to_validator(&e))?;

        let mut defaults = PhpArray::new();
        defaults.insert("{{ value }}", Value::String(client_data_as_string));
        let configured = match config.get_option("invalid_message_parameters", Value::Null) {
            Value::Array(parameters) => parameters,
            _ => PhpArray::new(),
        };
        let failure_parameters = failure
            .as_ref()
            .and_then(|failure| failure.invalid_message())
            .map_or_default(|invalid| invalid.parameters.clone());
        let parameters = php::array_replace(&defaults, &[&configured, &failure_parameters]);

        context.set_constraint(shared_constraint(context, form_constraint));
        context
            .build_violation(message)?
            .set_parameters(parameters)
            .set_invalid_value(view_data)
            .set_code(Form::NOT_SYNCHRONIZED_ERROR)
            .set_cause(failure.map_or(Value::Null, |failure| failure.to_value()))
            .add_violation()
    }

    /// `validateEmptyArguments($form, $failure, $formConstraint)`: reports
    /// the fields whose empty data could not be passed to the constructor
    /// of the data class.
    ///
    /// There is no object to validate, so the constraints of the property
    /// a field is mapped to are validated against its data. The violations
    /// are reported like transformation failures of the field, since its
    /// parent form is not synchronized.
    fn validate_empty_arguments(
        &self,
        form: &FormRef,
        failure: &FormError,
        missing: &MissingConstructorArguments,
        form_constraint: &Form,
        context: &mut ExecutionContext,
    ) -> Result<(), ValidatorError> {
        let groups = match self.get_validation_groups(form)? {
            ValidationGroups::Skip => None,
            ValidationGroups::List(groups) if groups.is_empty() => None,
            ValidationGroups::List(groups) => Some(Groups::List(groups)),
            ValidationGroups::Sequence(sequence) => Some(Groups::One(Group::Sequence(sequence))),
        };
        let constraint = shared_constraint(context, form_constraint);

        for (property, empty_form) in &missing.empty_forms {
            let mut path = format!("children[{}]", empty_form.get_name());

            let mut parent = empty_form.get_parent();
            while let Some(current) = parent.filter(|parent| !Arc::ptr_eq(parent, form)) {
                path = format!("children[{}].{path}", current.get_name());
                parent = current.get_parent();
            }

            let violations = match &groups {
                Some(groups) => context.get_validator().validate_property_value(
                    &Value::from(missing.class.as_str()),
                    property,
                    &empty_form.get_data().map_err(|e| to_validator(&e))?,
                    Some(groups.clone()),
                )?,
                None => ConstraintViolationList::default(),
            };

            context.set_constraint(Arc::clone(&constraint));

            for violation in violations.iter() {
                let mut builder = context
                    .build_violation(violation.get_message_template())?
                    .set_parameters(violation.get_parameters().clone())
                    .at_path(&path)
                    .set_invalid_value(violation.get_invalid_value().clone())
                    .set_code(Form::NOT_SYNCHRONIZED_ERROR)
                    .set_cause(ViolationObject::value(Arc::clone(violation)));

                if let Some(plural) = violation.get_plural() {
                    builder = builder.set_plural(plural);
                }

                builder.add_violation()?;
            }

            if violations.count() == 0 {
                let config = empty_form.get_config();
                let view_data = empty_form.get_view_data().map_err(|e| to_validator(&e))?;
                let message = php::string_cast(&config.get_option("invalid_message", Value::Null))
                    .map_err(|e| to_validator(&e))?;
                let mut defaults = PhpArray::new();
                defaults.insert("{{ value }}", Value::String(string_or_type(&view_data)?));
                let configured = match config.get_option("invalid_message_parameters", Value::Null)
                {
                    Value::Array(parameters) => parameters,
                    _ => PhpArray::new(),
                };

                context
                    .build_violation(message)?
                    .at_path(&path)
                    .set_parameters(php::array_replace(&defaults, &[&configured]))
                    .set_invalid_value(view_data)
                    .set_code(Form::NOT_SYNCHRONIZED_ERROR)
                    .set_cause(failure.to_value())
                    .add_violation()?;
            }
        }
        Ok(())
    }
}

/// `\is_scalar($data) ? (string) $data : get_debug_type($data)`.
fn string_or_type(data: &Value) -> Result<PhpString, ValidatorError> {
    match data {
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            php::string_cast(data).map_err(|e| to_validator(&e))
        }
        other => Ok(PhpString::from(other.debug_type())),
    }
}

/// `validateUnsynchronizedChildren($form, $validator, $formConstraint,
/// $path)`: validates the unsynchronized children of the form, including
/// the ones of its children that inherit its data. Whether all these
/// children are synchronized.
fn validate_unsynchronized_children(
    form: &FormRef,
    form_constraint: &Form,
    path: &str,
    context: &mut ExecutionContext,
) -> Result<bool, ValidatorError> {
    let mut synchronized = true;

    for (_, child) in form.all() {
        let child_path = format!("{path}children[{}]", child.get_name());

        if !child.is_synchronized() {
            synchronized = false;
            set_field_node(context, &child);
            validate_at(
                context,
                &child_path,
                &form_object(&child),
                Some(Constraints::One(shared_constraint(
                    context,
                    form_constraint,
                ))),
                None,
            )?;
        } else if child.get_config().get_inherit_data()
            && !validate_unsynchronized_children(
                &child,
                form_constraint,
                &format!("{child_path}."),
                context,
            )?
        {
            synchronized = false;
        }
    }

    Ok(synchronized)
}

impl ConstraintValidatorInterface for FormValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), ValidatorError> {
        let form_constraint = expect_constraint::<Form>(constraint)?;

        let Some(form) = form_of(value) else {
            return Ok(());
        };

        if form.is_submitted() && form.is_synchronized() {
            self.validate_submitted(&form, form_constraint, context)?;
        } else if !form.is_synchronized() {
            self.validate_not_synchronized(&form, form_constraint, context)?;
        }

        // Mark the form with an error if it contains extra fields.
        let config = form.get_config();
        let extra_data = form.get_extra_data();
        let allow_extra_fields = config.get_option("allow_extra_fields", Value::Null);
        if !allow_extra_fields.is_truthy() && !extra_data.is_empty() {
            let message =
                php::string_cast(&config.get_option("extra_fields_message", Value::from("")))
                    .map_err(|e| to_validator(&e))?;
            let fields = extra_data
                .keys()
                .map(|key: &Key| String::from_utf8_lossy(&key.bytes()).into_owned())
                .collect::<Vec<_>>()
                .join("\", \"");
            context.set_constraint(shared_constraint(context, form_constraint));
            context
                .build_violation(message)?
                .set_parameter("{{ extra_fields }}", format!("\"{fields}\""))
                .set_plural(i64::try_from(extra_data.len()).unwrap_or(i64::MAX))
                .set_invalid_value(Value::Array(extra_data))
                .set_code(Form::NO_SUCH_FIELD_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
