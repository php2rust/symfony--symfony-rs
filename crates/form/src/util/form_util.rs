//! Port of Symfony\Component\Form\Util\FormUtil.php.
//!
//! An uploaded file is a `Symfony\Component\HttpFoundation\File\UploadedFile`
//! object (`instanceof`) or an array with the keys of a PHP file upload.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Util/FormUtil.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `UploadedFile`.
const UPLOADED_FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\UploadedFile";

/// `FormUtil`: static methods only, as upstream.
#[derive(Debug)]
pub struct FormUtil {
    _private: (),
}

impl FormUtil {
    /// `FormUtil::isEmpty($data)`: `null` or `''`.
    pub fn is_empty(data: &Value) -> bool {
        // Should not do a check for [] === $data!!!
        // This method is used in occurrences where arrays are
        // not considered to be empty, ever.
        match data {
            Value::Null => true,
            Value::String(s) => s.as_bytes().is_empty(),
            _ => false,
        }
    }

    /// `FormUtil::mergeParamsAndFiles($params, $files)`.
    pub fn merge_params_and_files(params: &PhpArray, files: &PhpArray) -> PhpArray {
        match Self::merge(&Value::Array(params.clone()), &Value::Array(files.clone())) {
            Value::Array(merged) => merged,
            _ => unreachable!("two arrays merge into an array"),
        }
    }

    fn merge(params: &Value, files: &Value) -> Value {
        if matches!(params, Value::Null) {
            return files.clone();
        }

        if matches!(params, Value::Array(_)) && Self::is_file_upload(files) {
            return files.clone(); // if the array is a file upload field, it has the precedence
        }

        if let (Value::Array(p), Value::Array(f)) = (params, files) {
            // if both are lists and both do not contain arrays, then merge them and return
            if p.is_list()
                && Self::does_not_contain_non_file_upload_array(p)
                && f.is_list()
                && Self::does_not_contain_non_file_upload_array(f)
            {
                let mut merged = PhpArray::list(p.values().cloned());
                for value in f.values() {
                    let _ = merged.push(value.clone());
                }
                return Value::Array(merged);
            }

            // heuristics to preserve order, the bigger array wins
            let (first, second) = if f.len() > p.len() { (f, p) } else { (p, f) };
            let mut keys: Vec<Key> = Vec::new();
            for key in first.keys().chain(second.keys()) {
                // array_unique() compares the keys as strings.
                if !keys.iter().any(|k| k.bytes() == key.bytes()) {
                    keys.push(key.clone());
                }
            }

            let mut result = PhpArray::new();
            for key in keys {
                let value = Self::merge(
                    p.get(&key).unwrap_or(&Value::Null),
                    f.get(&key).unwrap_or(&Value::Null),
                );
                result.insert(key, value);
            }

            return Value::Array(result);
        }

        if matches!(params, Value::Array(_)) {
            return params.clone(); // params has the precedence
        }

        if Self::is_file_upload(files) {
            return files.clone(); // if the array is a file upload field, it has the precedence
        }

        params.clone()
    }

    fn is_file_upload(value: &Value) -> bool {
        if let Value::Object(object) = value
            && object.instance_of(UPLOADED_FILE)
        {
            return true;
        }

        let Value::Array(array) = value else {
            return false;
        };
        if !matches!(array.len(), 5 | 6) {
            return false;
        }

        let mut keys: Vec<Vec<u8>> = array
            .keys()
            .filter(|k| k.bytes().as_ref() != b"full_path")
            .map(|k| k.bytes().into_owned())
            .collect();
        keys.sort();

        // `===` on the sorted keys: all string keys, in this order.
        keys.len() == 5
            && array.keys().all(|k| matches!(k, Key::Str(_)))
            && keys
                == [
                    b"error".to_vec(),
                    b"name".to_vec(),
                    b"size".to_vec(),
                    b"tmp_name".to_vec(),
                    b"type".to_vec(),
                ]
    }

    fn does_not_contain_non_file_upload_array(array: &PhpArray) -> bool {
        array
            .values()
            .all(|value| !matches!(value, Value::Array(_)) || Self::is_file_upload(value))
    }
}
