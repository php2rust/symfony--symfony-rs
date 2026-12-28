//! Port of Symfony\Component\Workflow\Transition.php.
//!
//! A transition's identity matters (metadata is keyed by the transition
//! object, `SplObjectStorage`): definitions hold transitions as
//! `std::sync::Arc<Transition>` and compare them with `Arc::ptr_eq`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Transition.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::is_instance;

use crate::arc::Arc;
use crate::exception::{Class, Error, Result};

/// A `$froms` or `$tos` argument entry: a place name or an [`Arc`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArcArg {
    Place(String),
    Arc(Arc),
}

impl From<&str> for ArcArg {
    fn from(place: &str) -> Self {
        Self::Place(place.to_owned())
    }
}

impl From<String> for ArcArg {
    fn from(place: String) -> Self {
        Self::Place(place)
    }
}

impl From<Arc> for ArcArg {
    fn from(arc: Arc) -> Self {
        Self::Arc(arc)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    name: String,
    from_arcs: Vec<Arc>,
    to_arcs: Vec<Arc>,
}

impl Transition {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Transition";

    /// `new Transition($name, $froms, $tos)`. A place name becomes an arc
    /// of weight 1, so an empty name is refused as [`Arc::new`] refuses
    /// it.
    pub fn new<F, T>(
        name: impl Into<String>,
        froms: impl IntoIterator<Item = F>,
        tos: impl IntoIterator<Item = T>,
    ) -> Result<Self>
    where
        F: Into<ArcArg>,
        T: Into<ArcArg>,
    {
        let normalize = |arc: ArcArg| match arc {
            ArcArg::Arc(arc) => Ok(arc),
            ArcArg::Place(place) => Arc::place(&place),
        };
        Ok(Self {
            name: name.into(),
            from_arcs: froms
                .into_iter()
                .map(|a| normalize(a.into()))
                .collect::<Result<_>>()?,
            to_arcs: tos
                .into_iter()
                .map(|a| normalize(a.into()))
                .collect::<Result<_>>()?,
        })
    }

    /// `new Transition($name, $froms, $tos)` with PHP values: a string,
    /// an `Arc` object or an array of them on each side. Anything else in
    /// the arrays is the upstream `\TypeError`.
    pub fn from_values(name: impl Into<String>, froms: &Value, tos: &Value) -> Result<Self> {
        Ok(Self {
            name: name.into(),
            from_arcs: arcs_of(froms)?,
            to_arcs: arcs_of(tos)?,
        })
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getFroms(true)`.
    pub fn froms(&self) -> &[Arc] {
        &self.from_arcs
    }

    /// `getTos(true)`.
    pub fn tos(&self) -> &[Arc] {
        &self.to_arcs
    }

    /// `getFroms()`: the place names.
    pub fn get_froms(&self) -> Vec<String> {
        self.from_arcs.iter().map(|a| a.place.clone()).collect()
    }

    /// `getTos()`: the place names.
    pub fn get_tos(&self) -> Vec<String> {
        self.to_arcs.iter().map(|a| a.place.clone()).collect()
    }
}

/// `array_map($this->normalize(...), (array) $value)`.
fn arcs_of(value: &Value) -> Result<Vec<Arc>> {
    match value {
        Value::Array(items) => items.iter().map(|(_, v)| normalize(v)).collect(),
        // `(array)` of an object gives its properties: an Arc object would
        // give its place and weight. Only a string or an array is typed.
        other => Ok(vec![normalize(other)?]),
    }
}

/// `normalize(mixed $arc): Arc`.
fn normalize(value: &Value) -> Result<Arc> {
    match value {
        Value::String(place) => Arc::place(&place.to_string_lossy()),
        Value::Object(object) if is_instance(object.as_ref(), Arc::CLASS) => {
            let place = object
                .property(b"place")
                .and_then(|v| v.to_php_string())
                .map(|s| s.to_string_lossy().into_owned());
            let weight = match object.property(b"weight") {
                Some(Value::Int(weight)) => Some(weight),
                _ => None,
            };
            match (place, weight) {
                (Some(place), Some(weight)) => Arc::new(place, weight),
                _ => Err(type_error(value)),
            }
        }
        other => Err(type_error(other)),
    }
}

fn type_error(value: &Value) -> Error {
    Error::new(
        Class::TypeError,
        format!(
            "The type of arc is invalid. Expected string or Arc, got \"{}\".",
            value.debug_type()
        ),
    )
}
