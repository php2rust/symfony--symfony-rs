//! Upstream: symfony/messenger Tests/WorkerMetadataTest.php

use php2rs_rustfony_messenger::WorkerMetadata;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

#[test]
fn testItReturnsDefaultValuesIfNoneProvided() {
    let metadata = WorkerMetadata::new(None, None);

    assert!(metadata.get_queue_names().is_none());
    assert_eq!(metadata.get_transport_names(), [] as [String; 0]);
}

#[test]
fn testItReturnsProvidedMetadata() {
    let metadata =
        WorkerMetadata::new(Some(names(&["c", "b", "a"])), Some(names(&["a", "b", "c"])));

    assert_eq!(
        Some(names(&["c", "b", "a"]).as_slice()),
        metadata.get_queue_names()
    );
    assert_eq!(
        names(&["a", "b", "c"]).as_slice(),
        metadata.get_transport_names()
    );
}

#[test]
fn testItSetsMetadataViaSetter() {
    let mut metadata = WorkerMetadata::new(None, None);
    metadata.set_queue_names(Some(names(&["c", "b", "a"])));
    metadata.set_transport_names(names(&["a", "b", "c"]));

    assert_eq!(
        Some(names(&["c", "b", "a"]).as_slice()),
        metadata.get_queue_names()
    );
    assert_eq!(
        names(&["a", "b", "c"]).as_slice(),
        metadata.get_transport_names()
    );
}
