//! Port of the Attribute namespace of symfony/workflow: the
//! `#[As*Listener]` attributes, each an `AsEventListener` whose event name
//! is built from a workflow and a transition or place
//! (BuildEventNameTrait.php).
//!
//! The seven classes are one Rust type with a [`Kind`]; `event`,
//! `method`, `priority` and `dispatcher` are `AsEventListener`'s
//! properties.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Attribute/AsAnnounceListener.php
//! Attribute/AsCompletedListener.php Attribute/AsEnterListener.php
//! Attribute/AsEnteredListener.php Attribute/AsGuardListener.php
//! Attribute/AsLeaveListener.php Attribute/AsTransitionListener.php
//! Attribute/BuildEventNameTrait.php

use crate::exception::{Error, Result};

/// Which `#[As*Listener]` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Announce,
    Completed,
    Enter,
    Entered,
    Guard,
    Leave,
    Transition,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Announce,
        Self::Completed,
        Self::Enter,
        Self::Entered,
        Self::Guard,
        Self::Leave,
        Self::Transition,
    ];

    /// The attribute's PHP class.
    pub fn class(self) -> &'static str {
        match self {
            Self::Announce => "Symfony\\Component\\Workflow\\Attribute\\AsAnnounceListener",
            Self::Completed => "Symfony\\Component\\Workflow\\Attribute\\AsCompletedListener",
            Self::Enter => "Symfony\\Component\\Workflow\\Attribute\\AsEnterListener",
            Self::Entered => "Symfony\\Component\\Workflow\\Attribute\\AsEnteredListener",
            Self::Guard => "Symfony\\Component\\Workflow\\Attribute\\AsGuardListener",
            Self::Leave => "Symfony\\Component\\Workflow\\Attribute\\AsLeaveListener",
            Self::Transition => "Symfony\\Component\\Workflow\\Attribute\\AsTransitionListener",
        }
    }

    /// The keyword of the event name.
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Announce => "announce",
            Self::Completed => "completed",
            Self::Enter => "enter",
            Self::Entered => "entered",
            Self::Guard => "guard",
            Self::Leave => "leave",
            Self::Transition => "transition",
        }
    }

    /// The name of the second constructor argument: `transition` or
    /// `place`.
    pub fn node_argument(self) -> &'static str {
        match self {
            Self::Enter | Self::Entered | Self::Leave => "place",
            Self::Announce | Self::Completed | Self::Guard | Self::Transition => "transition",
        }
    }
}

/// An `#[As*Listener]` attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsListener {
    pub kind: Kind,
    /// `AsEventListener::$event`.
    pub event: String,
    pub method: Option<String>,
    pub priority: i64,
    pub dispatcher: Option<String>,
}

impl AsListener {
    /// `new As*Listener($workflow, $transitionOrPlace, $method, $priority,
    /// $dispatcher)`.
    pub fn new(
        kind: Kind,
        workflow: Option<&str>,
        node: Option<&str>,
        method: Option<&str>,
        priority: i64,
        dispatcher: Option<&str>,
    ) -> Result<Self> {
        Ok(Self {
            kind,
            event: build_event_name(kind, workflow, node)?,
            method: method.map(str::to_owned),
            priority,
            dispatcher: dispatcher.map(str::to_owned),
        })
    }
}

/// `buildEventName($keyword, $argument, $workflow, $node)`.
fn build_event_name(kind: Kind, workflow: Option<&str>, node: Option<&str>) -> Result<String> {
    let keyword = kind.keyword();
    match (workflow, node) {
        (None, Some(_)) => Err(Error::logic(format!(
            "The \"{}\" argument of \"{}\" cannot be used without a \"workflow\" argument.",
            kind.node_argument(),
            kind.class()
        ))),
        (None, None) => Ok(format!("workflow.{keyword}")),
        (Some(workflow), None) => Ok(format!("workflow.{workflow}.{keyword}")),
        (Some(workflow), Some(node)) => Ok(format!("workflow.{workflow}.{keyword}.{node}")),
    }
}
