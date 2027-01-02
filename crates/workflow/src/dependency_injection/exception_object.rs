//! `NotEnabledTransitionException` and `UndefinedTransitionException` as
//! PHP objects, for code that catches one and asks it for its transition
//! and its blockers.
//!
//! Upstream: symfony/workflow Exception/NotEnabledTransitionException.php Exception/TransitionException.php Exception/UndefinedTransitionException.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use super::workflow_object::workflow_value;
use crate::exception::{Class, TransitionData};

const METHODS: [&str; 11] = [
    "getMessage",
    "getCode",
    "getPrevious",
    "getFile",
    "getLine",
    "getTraceAsString",
    "getSubject",
    "getTransitionName",
    "getWorkflow",
    "getContext",
    "getTransitionBlockerList",
];

struct TransitionExceptionObject {
    class: Class,
    message: String,
    data: TransitionData,
}

/// The object of a `TransitionException`.
pub(crate) fn transition_exception(class: Class, message: String, data: TransitionData) -> Object {
    Arc::new(TransitionExceptionObject {
        class,
        message,
        data,
    })
}

impl fmt::Debug for TransitionExceptionObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(self.class.name())
            .field("message", &self.message)
            .finish_non_exhaustive()
    }
}

impl PhpObject for TransitionExceptionObject {
    fn class(&self) -> &str {
        self.class.name()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let ancestry = self.class.ancestry().iter();
        ancestry
            .chain([&self.class.name()])
            .any(|known| known.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let has_blockers = self.data.blockers.is_some();
        METHODS
            .iter()
            .filter(|name| has_blockers || **name != "getTransitionBlockerList")
            .map(|&name| name.to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => self.message.as_str().into(),
            "getcode" | "getline" => 0.into(),
            "getprevious" => Value::Null,
            "getfile" | "gettraceasstring" => "".into(),
            "getsubject" => Value::Object(Arc::clone(&self.data.subject)),
            "gettransitionname" => self.data.transition_name.as_str().into(),
            "getworkflow" => workflow_value(Arc::clone(&self.data.workflow)),
            "getcontext" => self.data.context.clone().into(),
            "gettransitionblockerlist" => Value::new_object(self.data.blockers.clone()?),
            _ => return None,
        }))
    }
}
