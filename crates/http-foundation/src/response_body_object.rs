//! `StreamedResponse` and `BinaryFileResponse` for code in PHP style: `new`
//! with the arguments of PHP and the methods that only these classes have
//! ([`crate::response_object`]). Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{Key, Object, PhpString, Thrown, Value};

use crate::bag_object::Arguments;
use crate::binary_file_response::{self, FileArgument};
use crate::file::{File, FileLike};
use crate::header_bag::ResponseHeaderBag;
use crate::request_object::{thrown, wrong_type};
use crate::response::Response;
use crate::streamed_response::{self, Callback, CallbackOrChunks, Throwable};
use crate::uploaded_file::UploadedFile;

/// The methods of `StreamedResponse` alone.
pub(crate) const STREAM_METHODS: &[&str] = &["setChunks", "setCallback", "getCallback"];

/// The methods of `BinaryFileResponse` alone.
pub(crate) const FILE_METHODS: &[&str] = &[
    "setFile",
    "getFile",
    "setChunkSize",
    "setAutoLastModified",
    "setAutoEtag",
    "setContentDisposition",
    "deleteFileAfterSend",
];

type Outcome<T> = std::result::Result<T, Thrown>;

/// The file object of an application: it stays the same object for
/// `getFile()`.
#[derive(Debug)]
struct GivenFile {
    object: Value,
    file: File,
}

impl FileLike for GivenFile {
    fn get_pathname(&self) -> &[u8] {
        self.file.get_pathname()
    }

    fn to_value(&self) -> Value {
        self.object.clone()
    }
}

/// `\SplFileInfo|string $file`.
fn file_argument(method: &str, given: &Value) -> Outcome<FileArgument> {
    let Value::Object(object) = given else {
        let path = text_of(given)?;
        return Ok(FileArgument::Path(path.as_bytes().to_vec()));
    };
    let file = if let Some(file) = object.downcast_ref::<File>() {
        file.clone()
    } else if let Some(file) = object.downcast_ref::<UploadedFile>() {
        file.file().clone()
    } else if object.instance_of("SplFileInfo") {
        let path = match object.call_method("getPathname", &[]) {
            Some(path) => text_of(&path?)?,
            None => text_of(given)?,
        };
        File::unchecked(path.as_bytes().to_vec())
    } else {
        let expected = ("file", "SplFileInfo|string");
        let class = binary_file_response::CLASS;
        return Err(wrong_type(class, method, expected, given));
    };
    let object = given.clone();
    Ok(FileArgument::File(Arc::new(GivenFile { object, file })))
}

/// `(string) $value`.
fn text_of(value: &Value) -> Outcome<PhpString> {
    let Value::Object(object) = value else {
        return Ok(value.to_php_string().unwrap_or_default());
    };
    object.to_php_string().ok_or_else(|| {
        let class = object.class();
        let message = format!("Object of class {class} could not be converted to string");
        Thrown::new("Error", message, 0)
    })
}

/// Calls `callable` without arguments; `None` when it is not callable.
fn callback_of(callable: &Value) -> Option<Callback> {
    match callable {
        Value::Object(object) => {
            if object.downcast_ref::<Closure>().is_some() {
                let object = Object::clone(object);
                return Some(calling(move || {
                    let closure = object.downcast_ref::<Closure>();
                    closure.map(|closure| closure.call(&[]))
                }));
            }
            method_of(object, "__invoke")
        }
        Value::Array(pair) if pair.len() == 2 => {
            match (pair.get(&Key::Int(0)), pair.get(&Key::Int(1))) {
                (Some(Value::Object(object)), Some(Value::String(method))) => {
                    method_of(object, &method.to_string_lossy())
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Calls `$object->$method()`.
fn method_of(object: &Object, method: &str) -> Option<Callback> {
    let object = Object::clone(object);
    let method = method.to_owned();
    has_method(&object, &method).then(|| calling(move || object.call_method(&method, &[])))
}

fn calling(call: impl Fn() -> Option<Outcome<Value>> + Send + Sync + 'static) -> Callback {
    Arc::new(move || match call() {
        Some(Err(error)) => Err(Arc::new(error) as Throwable),
        _ => Ok(()),
    })
}

fn has_method(object: &Object, method: &str) -> bool {
    let methods = object.methods();
    methods.iter().any(|name| name.eq_ignore_ascii_case(method))
}

/// `iterable $chunks`, each as `echo` writes it.
fn chunks(given: &Value) -> Option<Outcome<Vec<PhpString>>> {
    let pairs = match given {
        Value::Array(chunks) => Ok(chunks.iter().map(|(_, chunk)| chunk.clone()).collect()),
        Value::Object(object) => object
            .traverse()?
            .map(|pairs| pairs.into_iter().map(|(_, chunk)| chunk).collect()),
        _ => return None,
    };
    Some(pairs.and_then(|chunks: Vec<Value>| chunks.iter().map(text_of).collect()))
}

/// `new StreamedResponse($callbackOrChunks, $status, $headers)`.
pub(crate) fn streamed(
    first: &Value,
    status: i64,
    headers: ResponseHeaderBag,
) -> Outcome<Response> {
    let callback_or_chunks = if first.is_null() {
        CallbackOrChunks::None
    } else if let Some(callback) = callback_of(first) {
        CallbackOrChunks::Callback(callback)
    } else if let Some(chunks) = chunks(first) {
        CallbackOrChunks::Chunks(chunks?)
    } else {
        let expected = ("callbackOrChunks", "callable|iterable|null");
        let class = streamed_response::CLASS;
        return Err(wrong_type(class, "__construct", expected, first));
    };
    streamed_response::new(callback_or_chunks, status, headers).map_err(|error| thrown(&error))
}

/// `new BinaryFileResponse($file, $status, $headers, $public,
/// $contentDisposition, $autoEtag, $autoLastModified)`.
pub(crate) fn binary(arguments: &Arguments<'_>, status: i64) -> Outcome<Response> {
    let disposition = arguments.nullable(4);
    binary_file_response::new(
        file_argument("__construct", &arguments.value(0))?,
        status,
        arguments.headers(2),
        arguments.flag(3, true),
        disposition.as_ref().map(PhpString::as_bytes),
        arguments.flag(5, false),
        arguments.flag(6, true),
    )
    .map_err(|error| thrown(&error))
}

/// The methods of `StreamedResponse`; `Some(None)` is `$this`.
pub(crate) fn call_stream(
    response: &mut Response,
    name: &str,
    arguments: &Arguments<'_>,
) -> Option<Outcome<Option<Value>>> {
    let stream = response.stream_mut()?;
    let given = arguments.value(0);
    let wrong = |method, expected| {
        let class = streamed_response::CLASS;
        Some(Err(wrong_type(class, method, expected, &given)))
    };
    match name {
        "getcallback" => {
            let callback = stream.get_callback().map(|callback| {
                Closure::throwing_object(move |_| match callback() {
                    Ok(()) => Ok(Value::Null),
                    Err(error) => Err(thrown_of(&error)),
                })
            });
            return Some(Ok(Some(callback.unwrap_or(Value::Null))));
        }
        "setcallback" => match callback_of(&given) {
            Some(callback) => stream.set_callback(callback),
            None => return wrong("setCallback", ("callback", "callable")),
        },
        "setchunks" => match chunks(&given) {
            Some(Ok(chunks)) => stream.set_chunks(chunks),
            Some(Err(error)) => return Some(Err(error)),
            None => return wrong("setChunks", ("chunks", "Traversable|array")),
        },
        _ => return None,
    };
    Some(Ok(None))
}

/// The exception that a callback threw, for the code that called it.
fn thrown_of(error: &Throwable) -> Thrown {
    if let Some(error) = error.downcast_ref::<Thrown>() {
        return error.clone();
    }
    match error.downcast_ref::<crate::exception::Error>() {
        Some(error) => thrown(error),
        None => Thrown::new("RuntimeException", error.to_string(), 0),
    }
}

/// The methods of `BinaryFileResponse`; `Some(None)` is `$this`.
pub(crate) fn call_file(
    response: &mut Response,
    name: &str,
    arguments: &Arguments<'_>,
) -> Option<Outcome<Option<Value>>> {
    let changed = match name {
        "getfile" => {
            let file = response.binary_file()?.get_file().to_value();
            return Some(Ok(Some(file)));
        }
        "setfile" => {
            let file = match file_argument("setFile", &arguments.value(0)) {
                Ok(file) => file,
                Err(error) => return Some(Err(error)),
            };
            let disposition = arguments.nullable(1);
            let disposition = disposition.as_ref().map(PhpString::as_bytes);
            let etag = arguments.flag(2, false);
            let modified = arguments.flag(3, true);
            let set = response.set_file(file, disposition, etag, modified);
            set.map(|_| ())
        }
        "setchunksize" => {
            let size = to_int(&arguments.value(0));
            let binary = response.binary_file_mut()?;
            binary.set_chunk_size(size).map(|_| ())
        }
        "setautolastmodified" => response.set_auto_last_modified().map(|_| ()),
        "setautoetag" => response.set_auto_etag().map(|_| ()),
        "setcontentdisposition" => {
            let [disposition, name, fallback] = [0, 1, 2].map(|index| arguments.string(index));
            let set = response.set_content_disposition(
                disposition.as_bytes(),
                name.as_bytes(),
                fallback.as_bytes(),
            );
            set.map(|_| ())
        }
        "deletefileaftersend" => {
            let binary = response.binary_file_mut()?;
            binary.delete_file_after_send(arguments.flag(0, true));
            Ok(())
        }
        _ => return None,
    };
    Some(changed.map(|()| None).map_err(|error| thrown(&error)))
}
