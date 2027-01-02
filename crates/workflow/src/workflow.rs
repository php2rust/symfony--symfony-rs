//! Port of Symfony\Component\Workflow\Workflow.php and StateMachine.php.
//!
//! A workflow is shared: [`Workflow::new`] gives an `Arc<Workflow>`, and
//! the events and exceptions it makes hold that same workflow (PHP's
//! `$this`), so `$e->getWorkflow() === $workflow` holds
//! ([`crate::workflow_interface::same_workflow`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Workflow.php StateMachine.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};

use crate::definition::Definition;
use crate::event::{
    AnnounceEvent, CompletedEvent, EnterEvent, EnteredEvent, GuardEvent, LeaveEvent,
    TransitionEvent,
};
use crate::exception::{Error, Result};
use crate::marking::Marking;
use crate::marking_store::{MarkingStoreInterface, MethodMarkingStore};
use crate::metadata::MetadataStoreInterface;
use crate::transition::Transition;
use crate::transition_blocker::TransitionBlocker;
use crate::transition_blocker_list::TransitionBlockerList;
use crate::workflow_events::WorkflowEvents;
use crate::workflow_interface::WorkflowInterface;

pub struct Workflow {
    me: Weak<Self>,
    class: &'static str,
    definition: Arc<Definition>,
    marking_store: Arc<dyn MarkingStoreInterface>,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    name: String,
    events_to_dispatch: Option<Vec<String>>,
}

impl Workflow {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Workflow";
    pub const STATE_MACHINE_CLASS: &'static str = "Symfony\\Component\\Workflow\\StateMachine";

    pub const DISABLE_LEAVE_EVENT: &'static str = "workflow_disable_leave_event";
    pub const DISABLE_TRANSITION_EVENT: &'static str = "workflow_disable_transition_event";
    pub const DISABLE_ENTER_EVENT: &'static str = "workflow_disable_enter_event";
    pub const DISABLE_ENTERED_EVENT: &'static str = "workflow_disable_entered_event";
    pub const DISABLE_COMPLETED_EVENT: &'static str = "workflow_disable_completed_event";
    pub const DISABLE_ANNOUNCE_EVENT: &'static str = "workflow_disable_announce_event";

    /// The events that [`Self::new`]'s `events_to_dispatch` can stop.
    const DISPATCHABLE_EVENTS: [&'static str; 6] = [
        WorkflowEvents::LEAVE,
        WorkflowEvents::TRANSITION,
        WorkflowEvents::ENTER,
        WorkflowEvents::ENTERED,
        WorkflowEvents::COMPLETED,
        WorkflowEvents::ANNOUNCE,
    ];

    /// `new Workflow($definition, $markingStore, $dispatcher, $name,
    /// $eventsToDispatch)`. Without a marking store, a
    /// `MethodMarkingStore()`.
    ///
    /// `events_to_dispatch` controls which [`WorkflowEvents`] are
    /// dispatched (the `GuardEvent` always is):
    ///
    /// - `None`: every event;
    /// - an empty list: no event;
    /// - an allow-list, such as `workflow.transition`: only the listed
    ///   events;
    /// - a block-list, such as `!workflow.announce`: every event except
    ///   the listed ones.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a list that mixes both forms, and
    /// for one that blocks the `GuardEvent`.
    pub fn new(
        definition: Arc<Definition>,
        marking_store: Option<Arc<dyn MarkingStoreInterface>>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        name: impl Into<String>,
        events_to_dispatch: Option<Vec<String>>,
    ) -> Result<Arc<Self>> {
        let store = marking_store.unwrap_or_else(|| Arc::new(MethodMarkingStore::default()));
        Self::make(
            Self::CLASS,
            definition,
            store,
            dispatcher,
            name.into(),
            events_to_dispatch,
        )
    }

    /// `new StateMachine(...)`: without a marking store, a
    /// `MethodMarkingStore(true)`.
    ///
    /// # Errors
    ///
    /// Those of [`Self::new`].
    pub fn state_machine(
        definition: Arc<Definition>,
        marking_store: Option<Arc<dyn MarkingStoreInterface>>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        name: impl Into<String>,
        events_to_dispatch: Option<Vec<String>>,
    ) -> Result<Arc<Self>> {
        let store =
            marking_store.unwrap_or_else(|| Arc::new(MethodMarkingStore::new(true, "marking")));
        Self::make(
            Self::STATE_MACHINE_CLASS,
            definition,
            store,
            dispatcher,
            name.into(),
            events_to_dispatch,
        )
    }

    /// The default name, `'unnamed'`.
    pub const UNNAMED: &'static str = "unnamed";

    fn make(
        class: &'static str,
        definition: Arc<Definition>,
        marking_store: Arc<dyn MarkingStoreInterface>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        name: String,
        events_to_dispatch: Option<Vec<String>>,
    ) -> Result<Arc<Self>> {
        let events_to_dispatch = events_to_dispatch
            .map(|events| Self::allowed_events(events, &name))
            .transpose()?;
        Ok(Arc::new_cyclic(|me| Self {
            me: me.clone(),
            class,
            definition,
            marking_store,
            dispatcher,
            name,
            events_to_dispatch,
        }))
    }

    /// `$eventsToDispatch` as an allow-list.
    fn allowed_events(events: Vec<String>, name: &str) -> Result<Vec<String>> {
        let blocked: Vec<&str> = events.iter().filter_map(|e| e.strip_prefix('!')).collect();
        if blocked.is_empty() {
            return Ok(events);
        }
        if blocked.len() != events.len() {
            return Err(Error::invalid_argument(format!(
                "Cannot mix allow-list and block-list entries in $eventsToDispatch for workflow \"{name}\": every entry must start with \"!\" (block-list mode) or none of them must (allow-list mode)."
            )));
        }
        if blocked.contains(&WorkflowEvents::GUARD) {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" event cannot be disabled in $eventsToDispatch for workflow \"{name}\": it is always dispatched.",
                WorkflowEvents::GUARD
            )));
        }
        Ok(Self::DISPATCHABLE_EVENTS
            .into_iter()
            .filter(|event| !blocked.contains(event))
            .map(str::to_owned)
            .collect())
    }

    /// `Workflow::DEFAULT_INITIAL_CONTEXT`.
    pub fn default_initial_context() -> PhpArray {
        let mut context = PhpArray::new();
        context.insert("initial", Value::Bool(true));
        context
    }

    /// Whether this is a `StateMachine`.
    pub fn is_state_machine(&self) -> bool {
        self.class == Self::STATE_MACHINE_CLASS
    }

    fn this(&self) -> Arc<dyn WorkflowInterface> {
        match self.me.upgrade() {
            Some(workflow) => workflow,
            None => unreachable!("a Workflow is used through the Arc that Workflow::new gives"),
        }
    }

    fn dispatch(&self, event: &mut dyn EventObject, name: &str) -> Result<()> {
        match &self.dispatcher {
            Some(dispatcher) => dispatcher
                .dispatch(event, Some(name))
                .map_err(Error::listener),
            None => Ok(()),
        }
    }

    fn transitions_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Arc<Transition>> {
        self.definition
            .get_transitions()
            .iter()
            .filter(move |t| t.get_name() == name)
    }

    fn build_transition_blocker_list_for_transition(
        &self,
        subject: &Object,
        marking: &Marking,
        transition: &Arc<Transition>,
    ) -> Result<TransitionBlockerList> {
        for arc in transition.froms() {
            if marking.get_token_count(&arc.place) < arc.weight {
                return Ok(TransitionBlockerList::new([
                    TransitionBlocker::create_blocked_by_marking(marking),
                ]));
            }
        }
        if self.dispatcher.is_none() {
            return Ok(TransitionBlockerList::default());
        }
        let event = self.guard_transition(subject, marking, transition)?;
        if event.is_blocked() {
            return Ok(event.into_blocker_list());
        }
        Ok(TransitionBlockerList::default())
    }

    fn guard_transition(
        &self,
        subject: &Object,
        marking: &Marking,
        transition: &Arc<Transition>,
    ) -> Result<GuardEvent> {
        let mut event = GuardEvent::new(
            subject.clone(),
            marking.clone(),
            transition.clone(),
            Some(self.this()),
        );
        self.dispatch(&mut event, WorkflowEvents::GUARD)?;
        self.dispatch(&mut event, &format!("workflow.{}.guard", self.name))?;
        self.dispatch(
            &mut event,
            &format!("workflow.{}.guard.{}", self.name, transition.get_name()),
        )?;
        Ok(event)
    }

    fn leave(
        &self,
        subject: &Object,
        transition: &Arc<Transition>,
        marking: &mut Marking,
        context: &PhpArray,
    ) -> Result<()> {
        let arcs = transition.froms();
        if self.should_dispatch_event(WorkflowEvents::LEAVE, context) {
            let mut event = LeaveEvent::new(
                subject.clone(),
                marking.clone(),
                Some(transition.clone()),
                Some(self.this()),
                context.clone(),
            );
            self.dispatch(&mut event, WorkflowEvents::LEAVE)?;
            self.dispatch(&mut event, &format!("workflow.{}.leave", self.name))?;
            for arc in arcs {
                self.dispatch(
                    &mut event,
                    &format!("workflow.{}.leave.{}", self.name, arc.place),
                )?;
            }
        }
        for arc in arcs {
            marking.unmark_tokens(&arc.place, arc.weight)?;
        }
        Ok(())
    }

    fn transition(
        &self,
        subject: &Object,
        transition: &Arc<Transition>,
        marking: &Marking,
        context: PhpArray,
    ) -> Result<PhpArray> {
        if !self.should_dispatch_event(WorkflowEvents::TRANSITION, &context) {
            return Ok(context);
        }
        let mut event = TransitionEvent::new(
            subject.clone(),
            marking.clone(),
            Some(transition.clone()),
            Some(self.this()),
            context,
        );
        self.dispatch(&mut event, WorkflowEvents::TRANSITION)?;
        self.dispatch(&mut event, &format!("workflow.{}.transition", self.name))?;
        self.dispatch(
            &mut event,
            &format!(
                "workflow.{}.transition.{}",
                self.name,
                transition.get_name()
            ),
        )?;
        Ok(event.get_context().clone())
    }

    fn enter(
        &self,
        subject: &Object,
        transition: &Arc<Transition>,
        marking: &mut Marking,
        context: &PhpArray,
    ) -> Result<()> {
        let arcs = transition.tos();
        if self.should_dispatch_event(WorkflowEvents::ENTER, context) {
            let mut event = EnterEvent::new(
                subject.clone(),
                marking.clone(),
                Some(transition.clone()),
                Some(self.this()),
                context.clone(),
            );
            self.dispatch(&mut event, WorkflowEvents::ENTER)?;
            self.dispatch(&mut event, &format!("workflow.{}.enter", self.name))?;
            for arc in arcs {
                self.dispatch(
                    &mut event,
                    &format!("workflow.{}.enter.{}", self.name, arc.place),
                )?;
            }
        }
        for arc in arcs {
            marking.mark_tokens(&arc.place, arc.weight)?;
        }
        Ok(())
    }

    fn entered(
        &self,
        subject: &Object,
        transition: Option<&Arc<Transition>>,
        marking: &Marking,
        context: &PhpArray,
    ) -> Result<()> {
        if !self.should_dispatch_event(WorkflowEvents::ENTERED, context) {
            return Ok(());
        }
        let mut event = EnteredEvent::new(
            subject.clone(),
            marking.clone(),
            transition.cloned(),
            Some(self.this()),
            context.clone(),
        );
        self.dispatch(&mut event, WorkflowEvents::ENTERED)?;
        self.dispatch(&mut event, &format!("workflow.{}.entered", self.name))?;
        let places: Vec<String> = match transition {
            Some(transition) => transition.get_tos(),
            None => self.definition.get_initial_places().to_vec(),
        };
        for place in places {
            self.dispatch(
                &mut event,
                &format!("workflow.{}.entered.{place}", self.name),
            )?;
        }
        Ok(())
    }

    fn completed(
        &self,
        subject: &Object,
        transition: &Arc<Transition>,
        marking: &Marking,
        context: &PhpArray,
    ) -> Result<()> {
        if !self.should_dispatch_event(WorkflowEvents::COMPLETED, context) {
            return Ok(());
        }
        let mut event = CompletedEvent::new(
            subject.clone(),
            marking.clone(),
            Some(transition.clone()),
            Some(self.this()),
            context.clone(),
        );
        self.dispatch(&mut event, WorkflowEvents::COMPLETED)?;
        self.dispatch(&mut event, &format!("workflow.{}.completed", self.name))?;
        self.dispatch(
            &mut event,
            &format!("workflow.{}.completed.{}", self.name, transition.get_name()),
        )
    }

    fn announce(
        &self,
        subject: &Object,
        initial_transition: &Arc<Transition>,
        marking: &Marking,
        context: &PhpArray,
    ) -> Result<()> {
        if !self.should_dispatch_event(WorkflowEvents::ANNOUNCE, context) {
            return Ok(());
        }
        let mut event = AnnounceEvent::new(
            subject.clone(),
            marking.clone(),
            Some(initial_transition.clone()),
            Some(self.this()),
            context.clone(),
        );
        self.dispatch(&mut event, WorkflowEvents::ANNOUNCE)?;
        self.dispatch(&mut event, &format!("workflow.{}.announce", self.name))?;
        for transition in self.get_enabled_transitions(subject)? {
            self.dispatch(
                &mut event,
                &format!("workflow.{}.announce.{}", self.name, transition.get_name()),
            )?;
        }
        Ok(())
    }

    fn should_dispatch_event(&self, event_name: &str, context: &PhpArray) -> bool {
        if self.dispatcher.is_none() {
            return false;
        }
        let disable = WorkflowEvents::disable_context_key(event_name);
        if let Some(key) = disable
            && context.get(&Key::from(key)).is_some_and(Value::is_truthy)
        {
            return false;
        }
        match &self.events_to_dispatch {
            None => true,
            Some(events) => events.iter().any(|e| e == event_name),
        }
    }
}

impl WorkflowInterface for Workflow {
    fn class(&self) -> &str {
        self.class
    }

    fn get_marking(&self, subject: &Object, context: &PhpArray) -> Result<Marking> {
        let mut marking = self.marking_store.get_marking(subject)?;
        // Check if the subject is already in the workflow.
        if marking.places().is_empty() {
            if self.definition.get_initial_places().is_empty() {
                return Err(Error::logic(format!(
                    "The Marking is empty and there is no initial place for workflow \"{}\".",
                    self.name
                )));
            }
            for place in self.definition.get_initial_places() {
                marking.mark(place);
            }
            // Update the subject with the new marking.
            self.marking_store
                .set_marking(subject, &marking, &PhpArray::new())?;
            let context = if context.is_empty() {
                Self::default_initial_context()
            } else {
                context.clone()
            };
            self.entered(subject, None, &marking, &context)?;
        }
        // Check that the subject has a known place.
        for (place, _) in marking.places() {
            if !self.definition.has_place(place) {
                let mut message = format!(
                    "Place \"{place}\" is not valid for workflow \"{}\".",
                    self.name
                );
                if self.definition.places().is_empty() {
                    message.push_str(" It seems you forgot to add places to the current workflow.");
                }
                return Err(Error::logic(message));
            }
        }
        Ok(marking)
    }

    fn can(&self, subject: &Object, transition_name: &str) -> Result<bool> {
        let marking = self.get_marking(subject, &PhpArray::new())?;
        for transition in self.transitions_named(transition_name) {
            if self
                .build_transition_blocker_list_for_transition(subject, &marking, transition)?
                .is_empty()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn build_transition_blocker_list(
        &self,
        subject: &Object,
        transition_name: &str,
    ) -> Result<TransitionBlockerList> {
        let marking = self.get_marking(subject, &PhpArray::new())?;
        let mut best: Option<TransitionBlockerList> = None;
        for transition in self.transitions_named(transition_name) {
            let blockers =
                self.build_transition_blocker_list_for_transition(subject, &marking, transition)?;
            if blockers.is_empty() {
                return Ok(blockers);
            }
            // Transitions blocked by something else than the marking are
            // preferred, as in apply().
            if best.is_none() || !blockers.has(TransitionBlocker::BLOCKED_BY_MARKING) {
                best = Some(blockers);
            }
        }
        best.ok_or_else(|| {
            Error::undefined_transition(subject, transition_name, self.this(), PhpArray::new())
        })
    }

    fn apply(&self, subject: &Object, transition_name: &str, context: PhpArray) -> Result<Marking> {
        let mut marking = self.get_marking(subject, &context)?;
        let mut transition_exist = false;
        let mut approved = Vec::new();
        let mut best: Option<TransitionBlockerList> = None;
        for transition in self.transitions_named(transition_name) {
            transition_exist = true;
            let blockers =
                self.build_transition_blocker_list_for_transition(subject, &marking, transition)?;
            if blockers.is_empty() {
                approved.push(transition.clone());
                continue;
            }
            if best.is_none() || !blockers.has(TransitionBlocker::BLOCKED_BY_MARKING) {
                best = Some(blockers);
            }
        }
        if !transition_exist {
            return Err(Error::undefined_transition(
                subject,
                transition_name,
                self.this(),
                context,
            ));
        }
        if approved.is_empty() {
            return Err(Error::not_enabled_transition(
                subject,
                transition_name,
                self.this(),
                best.unwrap_or_default(),
                context,
            ));
        }
        let mut context = context;
        for transition in &approved {
            self.leave(subject, transition, &mut marking, &context)?;
            context = self.transition(subject, transition, &marking, context)?;
            self.enter(subject, transition, &mut marking, &context)?;
            self.marking_store
                .set_marking(subject, &marking, &context)?;
            self.entered(subject, Some(transition), &marking, &context)?;
            self.completed(subject, transition, &marking, &context)?;
            self.announce(subject, transition, &marking, &context)?;
        }
        marking.set_context(context);
        Ok(marking)
    }

    fn get_enabled_transitions(&self, subject: &Object) -> Result<Vec<Arc<Transition>>> {
        let marking = self.get_marking(subject, &PhpArray::new())?;
        let mut enabled = Vec::new();
        for transition in self.definition.get_transitions() {
            if self
                .build_transition_blocker_list_for_transition(subject, &marking, transition)?
                .is_empty()
            {
                enabled.push(transition.clone());
            }
        }
        Ok(enabled)
    }

    fn get_enabled_transition(
        &self,
        subject: &Object,
        name: &str,
    ) -> Result<Option<Arc<Transition>>> {
        let marking = self.get_marking(subject, &PhpArray::new())?;
        for transition in self.transitions_named(name) {
            if self
                .build_transition_blocker_list_for_transition(subject, &marking, transition)?
                .is_empty()
            {
                return Ok(Some(transition.clone()));
            }
        }
        Ok(None)
    }

    fn get_name(&self) -> &str {
        &self.name
    }

    fn get_definition(&self) -> &Arc<Definition> {
        &self.definition
    }

    fn get_marking_store(&self) -> &Arc<dyn MarkingStoreInterface> {
        &self.marking_store
    }

    fn get_metadata_store(&self) -> &Arc<dyn MetadataStoreInterface> {
        self.definition.get_metadata_store()
    }
}
