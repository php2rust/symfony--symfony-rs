//! Port of Tests/Extension/WorkflowExtensionTest.php, with its `Subject`
//! class.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/WorkflowExtensionTest.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use rstest::{fixture, rstest};
use symfony_twig_bridge::extension::WorkflowExtension;
use symfony_twig_bridge::extension::workflow_extension::MetadataSubjectArg;
use symfony_workflow::marking_store::MethodMarkingStore;
use symfony_workflow::metadata::InMemoryMetadataStore;
use symfony_workflow::support_strategy::InstanceOfSupportStrategy;
use symfony_workflow::{Definition, InitialPlaces, Registry, Transition, Workflow};

/// `Symfony\Bridge\Twig\Tests\Extension\Subject`.
const SUBJECT: &str = "Symfony\\Bridge\\Twig\\Tests\\Extension\\Subject";

static SUBJECT_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(SUBJECT)
        .property(
            PropertyInfo::new("marking")
                .visibility(Visibility::Private)
                .typed("array"),
        )
        .method(
            MethodInfo::new("__construct").parameter(
                ParameterInfo::new("marking")
                    .typed("array")
                    .optional(Value::Array(PhpArray::new())),
            ),
        )
        .method(MethodInfo::new("getMarking").returns("array"))
        .method(
            MethodInfo::new("setMarking")
                .parameter(ParameterInfo::new("marking"))
                .returns("void"),
        )
});

/// `final class Subject`: its private `array $marking`, `getMarking()`
/// and `setMarking($marking)`.
#[derive(Debug)]
struct Subject {
    store: PropertyStore,
}

impl Subject {
    /// `new Subject($marking)`.
    fn new(marking: PhpArray) -> Arc<Self> {
        let subject = Arc::new(Self {
            store: PropertyStore::new(&SUBJECT_CLASS),
        });
        subject.store.set("marking", Value::Array(marking));
        subject
    }

    fn marking(&self) -> Value {
        self.store.get("marking").unwrap_or(Value::Null)
    }
}

impl PhpObject for Subject {
    fn class(&self) -> &str {
        SUBJECT
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn instance_of(&self, class: &str) -> bool {
        SUBJECT_CLASS.is_a(class)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&SUBJECT_CLASS)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name {
            "getMarking" => self.marking(),
            "setMarking" => {
                self.store
                    .set("marking", arguments.first().cloned().unwrap_or(Value::Null));
                Value::Null
            }
            _ => return None,
        }))
    }
}

/// `new Subject()`.
fn subject() -> Object {
    Subject::new(PhpArray::new())
}

/// `$this->extension` and `$this->t1`.
struct Case {
    extension: WorkflowExtension,
    t1: Arc<Transition>,
}

/// `setUp()`.
#[fixture]
fn case() -> Case {
    let places = ["ordered", "waiting_for_payment", "processed"];
    let t1 = Arc::new(Transition::new("t1", ["ordered"], ["waiting_for_payment"]).unwrap());
    let transitions = [
        Arc::clone(&t1),
        Arc::new(Transition::new("t2", ["waiting_for_payment"], ["processed"]).unwrap()),
    ];

    let transitions_metadata = vec![(Arc::clone(&t1), php_array!["title" => "t1 title"])];
    let metadata_store = InMemoryMetadataStore::new(
        php_array!["title" => "workflow title"],
        php_array!["orderer" => php_array!["title" => "ordered title"]],
        transitions_metadata,
    );
    let definition = Definition::new(
        places,
        transitions,
        InitialPlaces::None,
        Some(Arc::new(metadata_store)),
    )
    .unwrap();
    let workflow = Workflow::new(
        Arc::new(definition),
        Some(Arc::new(MethodMarkingStore::default())),
        None,
        "unnamed",
        None,
    )
    .unwrap();

    let registry = Registry::new();
    let support_strategy = InstanceOfSupportStrategy::new(SUBJECT);
    registry.add_workflow(workflow, Arc::new(support_strategy));

    Case {
        extension: WorkflowExtension::new(Arc::new(registry)),
        t1,
    }
}

#[rstest]
fn testCanTransition(case: Case) {
    let subject = subject();

    assert!(case.extension.can_transition(&subject, "t1", None).unwrap());
    assert!(!case.extension.can_transition(&subject, "t2", None).unwrap());
}

#[rstest]
fn testGetEnabledTransitions(case: Case) {
    let subject = subject();

    let transitions = case
        .extension
        .get_enabled_transitions(&subject, None)
        .unwrap();

    assert_eq!(1, transitions.len());
    assert_eq!("t1", transitions[0].get_name());
}

#[rstest]
fn testGetEnabledTransition(case: Case) {
    let subject = subject();

    let transition = case
        .extension
        .get_enabled_transition(&subject, "t1", None)
        .unwrap()
        .unwrap();

    assert_eq!("t1", transition.get_name());
}

#[rstest]
fn testHasMarkedPlace(case: Case) {
    let subject: Object = Subject::new(php_array!["ordered" => 1, "waiting_for_payment" => 1]);

    assert!(
        case.extension
            .has_marked_place(&subject, "ordered", None)
            .unwrap()
    );
    assert!(
        case.extension
            .has_marked_place(&subject, "waiting_for_payment", None)
            .unwrap()
    );
    assert!(
        !case
            .extension
            .has_marked_place(&subject, "processed", None)
            .unwrap()
    );
}

#[rstest]
fn testGetMarkedPlaces(case: Case) {
    let subject = Subject::new(php_array!["ordered" => 1, "waiting_for_payment" => 1]);
    let object: Object = subject.clone();

    assert_eq!(
        php_array!["ordered", "waiting_for_payment"],
        case.extension
            .get_marked_places(&object, true, None)
            .unwrap()
    );
    assert_eq!(
        subject.marking(),
        Value::Array(
            case.extension
                .get_marked_places(&object, false, None)
                .unwrap()
        )
    );
}

#[rstest]
fn testGetMetadata(case: Case) {
    let subject = subject();
    let metadata = |key: &str, metadata_subject: MetadataSubjectArg| {
        case.extension
            .get_metadata(&subject, key, &metadata_subject, None)
            .unwrap()
    };

    assert_eq!(
        Value::from("workflow title"),
        metadata("title", MetadataSubjectArg::Workflow)
    );
    assert_eq!(
        Value::from("ordered title"),
        metadata("title", MetadataSubjectArg::Place("orderer".to_owned()))
    );
    assert_eq!(
        Value::from("t1 title"),
        metadata(
            "title",
            MetadataSubjectArg::Transition(Arc::clone(&case.t1))
        )
    );
    assert_eq!(
        Value::Null,
        metadata("not found", MetadataSubjectArg::Workflow)
    );
    assert_eq!(
        Value::Null,
        metadata(
            "not found",
            MetadataSubjectArg::Transition(Arc::clone(&case.t1))
        )
    );
}

#[rstest]
fn testbuildTransitionBlockerList(case: Case) {
    let subject = subject();

    let list = case
        .extension
        .build_transition_blocker_list(&subject, "t1", None)
        .unwrap();
    assert!(list.is_empty());
}
