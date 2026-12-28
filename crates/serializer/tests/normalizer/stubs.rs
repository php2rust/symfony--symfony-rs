//! PHPUnit stubs of the component's interfaces: `createStub()` answers
//! each method with the default value of its return type.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_serializer::normalizer::{
    NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use php2rs_rustfony_serializer::{Context, Result, SerializerComponent, SerializerInterface};

/// `createStub(SerializerInterface&NormalizerInterface)`.
#[derive(Debug)]
pub struct NullSerializer;

impl SerializerInterface for NullSerializer {
    fn serialize(&self, _: &Value, _: &str, _: &Context) -> Result<PhpString> {
        Ok(PhpString::from(""))
    }

    fn deserialize(&self, _: &Value, _: &str, _: &str, _: &Context) -> Result<Value> {
        Ok(Value::Null)
    }
}

impl SupportedTypesInterface for NullSerializer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        Vec::new()
    }
}

impl NormalizerInterface for NullSerializer {
    fn normalize(&self, _: &Value, _: Option<&str>, _: &Context) -> Result<Value> {
        Ok(Value::Null)
    }

    fn supports_normalization(&self, _: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        Ok(false)
    }
}

impl SerializerComponent for NullSerializer {
    fn debug_type(&self) -> String {
        "MockObject_SerializerInterface".to_owned()
    }

    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        Some(self)
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

/// `createStub(SerializerInterface)`: a serializer that is no normalizer.
#[derive(Debug)]
pub struct SerializerOnly;

impl SerializerInterface for SerializerOnly {
    fn serialize(&self, _: &Value, _: &str, _: &Context) -> Result<PhpString> {
        Ok(PhpString::from(""))
    }

    fn deserialize(&self, _: &Value, _: &str, _: &str, _: &Context) -> Result<Value> {
        Ok(Value::Null)
    }
}

impl SerializerComponent for SerializerOnly {
    fn debug_type(&self) -> String {
        "MockObject_SerializerInterface".to_owned()
    }

    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        Some(self)
    }
}
