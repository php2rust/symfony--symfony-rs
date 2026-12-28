//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\UploadedFileDenormalizer.php:
//! gives the uploaded files of a request payload to the properties and
//! parameters typed for files. It is in this crate because this crate
//! depends on symfony-http-kernel.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/UploadedFileDenormalizer.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyKind, Visibility,
};
use symfony_http_kernel::uploaded_file_reference::UploadedFileReference;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};

use crate::exception::Error;
use crate::normalizer::data_uri_normalizer::{UPLOADED_FILE, declare_file_classes};
use crate::normalizer::date_time_zone_normalizer::deserialization_path;
use crate::normalizer::{DenormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::{Context, Result, SerializerComponent, php};

/// `\SplFileInfo::class`.
const SPL_FILE_INFO: &str = "SplFileInfo";

/// `final class UploadedFileDenormalizer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UploadedFileDenormalizer;

impl UploadedFileDenormalizer {
    /// `UploadedFileDenormalizer::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UploadedFileDenormalizer";
}

/// `UploadedFileReference::class` in the class table, with its private
/// `$file`: a payload that still holds one can be normalized.
pub(crate) fn declare_reference_class() {
    let mut property = PropertyInfo::new("file")
        .visibility(Visibility::Private)
        .typed(UPLOADED_FILE);
    UploadedFileReference::CLASS.clone_into(&mut property.class);
    property.kind = PropertyKind::Readonly;
    let constructor =
        MethodInfo::new("__construct").parameter(ParameterInfo::new("file").typed(UPLOADED_FILE));
    let class = ClassInfo::new(UploadedFileReference::CLASS)
        .property(property)
        .method(constructor);
    class_table::declare_with_source(
        class,
        ClassKind::Class,
        ClassSource {
            promoted_properties: vec!["file".to_owned()],
            ..ClassSource::default()
        },
    );
}

/// The reference that `data` is.
fn reference(data: &Value) -> Option<&UploadedFileReference> {
    match data {
        Value::Object(object) => object.downcast_ref(),
        _ => None,
    }
}

impl DenormalizerInterface for UploadedFileDenormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        declare_file_classes();
        let file = reference(&data).map_or(&data, UploadedFileReference::file);

        if !php::value_instance_of(file, ty) {
            return Err(Error::for_unexpected_data_type(
                format!("An uploaded file cannot be denormalized to \"{ty}\"."),
                file,
                &[ty],
                deserialization_path(context).as_deref(),
                false,
            ));
        }

        Ok(file.clone())
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        declare_file_classes();
        Ok(reference(data).is_some() && php::is_a(ty, SPL_FILE_INFO))
    }
}

impl SupportedTypesInterface for UploadedFileDenormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(SPL_FILE_INFO.to_owned(), Some(false))]
    }
}

impl SerializerComponent for UploadedFileDenormalizer {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
