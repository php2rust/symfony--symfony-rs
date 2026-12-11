//! Port of Symfony\Component\Messenger\Tests\Stamp\SerializerStampTest.php.
//!
//! Upstream: symfony/messenger Tests/Stamp/SerializerStampTest.php

use std::sync::Arc;

use php_value::php_array;
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{SerializerStamp, Stamp};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use crate::support::std_class;

#[test]
fn testSerializable() {
    // ObjectNormalizer::GROUPS
    let stamp = SerializerStamp::new(php_array!["groups" => php_array!["Default", "Extra"]]);

    // unserialize(serialize($stamp)), through the envelope that carries it
    let serializer = PhpSerializer::new();
    let envelope = Envelope::new(std_class(), vec![Arc::new(stamp.clone()) as Stamp]);
    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap()
        .last_of::<SerializerStamp>(SerializerStamp::CLASS)
        .unwrap();

    assert_eq!(stamp, decoded);
}
