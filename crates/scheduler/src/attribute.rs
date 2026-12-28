//! The attributes that declare schedules and tasks: `#[AsSchedule]`,
//! `#[AsCronTask]` and `#[AsPeriodicTask]`. Each is an object of its
//! PHP class whose public properties are the constructor's promoted
//! parameters, as `get_object_vars()` gives them.
//!
//! Upstream: none

mod as_cron_task;
mod as_periodic_task;
mod as_schedule;

pub use as_cron_task::AsCronTask;
pub use as_periodic_task::AsPeriodicTask;
pub use as_schedule::AsSchedule;
use php2rs_compatibility_tools::value::args::{self, Parameter};
use php2rs_compatibility_tools::value::reflection::types::{self, Scope, Type};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

/// A promoted constructor parameter: its name, its declared type and
/// its default value (`None` when it is required).
struct Promoted {
    name: &'static str,
    ty: &'static str,
    default: Option<Value>,
}

/// `new $class(...$arguments)` for a constructor whose parameters are
/// all promoted: the property values, in declaration order, as the
/// engine passes them in coercive mode.
fn construct(
    class: &str,
    parameters: &[Promoted],
    arguments: &PhpArray,
) -> Result<PhpArray, Thrown> {
    let declared: Vec<Parameter> = parameters
        .iter()
        .map(|p| match &p.default {
            Some(default) => Parameter::optional(p.name, default.clone()),
            None => Parameter::required(p.name),
        })
        .collect();
    let function = format!("{class}::__construct");
    let values = args::bind(&function, &declared, arguments)?;
    let mut properties = PhpArray::new();
    for (position, (parameter, value)) in parameters.iter().zip(values).enumerate() {
        let ty = Type::parse(parameter.ty)
            .map_err(|_| Thrown::new("Error", format!("Invalid type {}", parameter.ty), 0))?;
        let scope = Scope {
            declaring_class: class,
            parent_class: None,
            called_class: class,
        };
        let value = types::coerce(&ty, &value, scope).map_err(|error| match error {
            Ok(thrown) => thrown,
            Err(_) => Thrown::new(
                "TypeError",
                format!(
                    "{function}(): Argument #{} (${}) must be of type {}, {} given",
                    position + 1,
                    parameter.name,
                    parameter.ty,
                    value.debug_type()
                ),
                0,
            ),
        })?;
        properties.insert(parameter.name, value);
    }
    Ok(properties)
}
