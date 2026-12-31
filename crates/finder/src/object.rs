//! `Finder` and its files as PHP objects, for a template or another caller
//! that has only the value: `file.getRelativePathname`, `finder.directories()`
//! or a loop over the finder.
//!
//! [`SplFileInfo`] is a PHP object itself. A finder changes in its methods,
//! so [`FinderObject`] holds it; each method that gives `$this` gives another
//! handle of the same finder.
//!
//! Upstream: symfony/finder Finder.php, SplFileInfo.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::ops::to_string;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::Args;
use crate::exception::Error;
use crate::finder::Finder;
use crate::spl_file::{self, FILE_INFO_METHODS, FILE_INFO_TYPES, file_info_call};
use crate::spl_file_info::SplFileInfo;

/// `Symfony\Component\Finder\SplFileInfo::class`.
const FILE_CLASS: &str = r"Symfony\Component\Finder\SplFileInfo";
/// The methods that Finder's class adds to PHP's.
const FILE_METHODS: [&str; 6] = [
    "getRelativePath",
    "getRelativePathname",
    "getFilenameWithoutExtension",
    "getContents",
    "openFile",
    "__toString",
];
/// The classes and interfaces of a finder.
const FINDER_TYPES: [&str; 4] = [
    FinderObject::CLASS,
    "IteratorAggregate",
    "Traversable",
    "Countable",
];
/// The methods of a finder that a caller with values can call.
const FINDER_METHODS: [&str; 31] = [
    "directories",
    "files",
    "depth",
    "date",
    "name",
    "notName",
    "contains",
    "notContains",
    "path",
    "notPath",
    "size",
    "exclude",
    "ignoreDotFiles",
    "ignoreVCS",
    "ignoreVCSIgnored",
    "sortByExtension",
    "sortByName",
    "sortByCaseInsensitiveName",
    "sortBySize",
    "sortByType",
    "sortByAccessedTime",
    "reverseSorting",
    "sortByChangedTime",
    "sortByModifiedTime",
    "followLinks",
    "useUnixPaths",
    "ignoreUnreadableDirs",
    "in",
    "getIterator",
    "hasResults",
    "count",
];

fn bytes(text: &[u8]) -> Value {
    Value::String(PhpString::from(text.to_vec()))
}

fn is_one_of(types: &[&str], class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    types.iter().any(|name| name.eq_ignore_ascii_case(class))
}

impl PhpObject for SplFileInfo {
    fn class(&self) -> &'static str {
        FILE_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(&[FILE_CLASS], class) || is_one_of(FILE_INFO_TYPES, class)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.get_pathname().to_vec()))
    }

    fn methods(&self) -> Vec<String> {
        let methods = FILE_INFO_METHODS.iter().chain(&FILE_METHODS);
        methods.map(|name| (*name).to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "getrelativepath" => Ok(bytes(self.get_relative_path())),
            "getrelativepathname" => Ok(bytes(self.get_relative_pathname())),
            "getfilenamewithoutextension" => Ok(bytes(self.get_filename_without_extension())),
            "getcontents" => self
                .get_contents()
                .map(|contents| bytes(&contents))
                .map_err(|error| error.to_thrown()),
            "openfile" => spl_file::open_file(self.get_pathname()).map(Value::new_object),
            "__tostring" => Ok(bytes(self.get_pathname())),
            _ => return file_info_call(self.get_pathname(), name, arguments),
        })
    }
}

/// A [`Finder`] as a PHP object.
#[derive(Clone)]
pub struct FinderObject(Arc<Mutex<Finder>>);

impl fmt::Debug for FinderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FinderObject").finish_non_exhaustive()
    }
}

impl From<Finder> for FinderObject {
    fn from(finder: Finder) -> Self {
        Self(Arc::new(Mutex::new(finder)))
    }
}

/// `(array) $argument` as texts.
fn texts(argument: &Value) -> Result<Args, Thrown> {
    let text = |value: &Value| to_string(value).map(|text| text.as_bytes().to_vec());
    let texts: Result<Vec<_>, _> = match argument {
        Value::Array(list) => list.values().map(text).collect(),
        value => std::iter::once(value).map(text).collect(),
    };
    texts.map(Args)
}

impl FinderObject {
    /// `Finder::class`.
    pub const CLASS: &str = r"Symfony\Component\Finder\Finder";

    /// The finder as it is now.
    pub fn finder(&self) -> Finder {
        self.change(|finder| finder.clone())
    }

    fn change<T>(&self, change: impl FnOnce(&mut Finder) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn files(&self) -> Result<Vec<(Value, Value)>, Error> {
        let pair = |file: Result<SplFileInfo, Error>| {
            file.map(|file| (bytes(file.get_pathname()), Value::new_object(file)))
        };
        self.finder().get_iterator()?.map(pair).collect()
    }

    /// Calls a method that gives `$this`; `None` for another method.
    fn configure(&self, name: &str, arguments: &[Value]) -> Option<Result<(), Thrown>> {
        let first = arguments.first();
        let list = || first.map_or_else(|| Ok(Args(Vec::new())), texts);
        // The default value of a switch is `true`, but for the sort methods.
        let is_on = first.is_none_or(Value::is_truthy);
        let is_natural = first.is_some_and(Value::is_truthy);
        let simple = |change: &dyn Fn(&mut Finder) -> &mut Finder| {
            self.change(|finder| {
                change(finder);
            });
            Ok(())
        };
        let with_list = |change: &dyn Fn(&mut Finder, Args) -> Result<(), Error>| {
            let list = list()?;
            self.change(|finder| change(finder, list))
                .map_err(|error| error.to_thrown())
        };
        let add = |add: fn(&mut Finder, Args) -> &mut Finder| {
            with_list(&|finder, list| {
                add(finder, list);
                Ok(())
            })
        };
        Some(match name {
            "directories" => simple(&|f| f.directories()),
            "files" => simple(&|f| f.files()),
            "depth" => with_list(&|f, list| f.depth(list).map(drop)),
            "date" => with_list(&|f, list| f.date(list).map(drop)),
            "size" => with_list(&|f, list| f.size(list).map(drop)),
            "in" => with_list(&|f, list| f.r#in(list).map(drop)),
            "name" => add(Finder::name),
            "notname" => add(Finder::not_name),
            "contains" => add(Finder::contains),
            "notcontains" => add(Finder::not_contains),
            "path" => add(Finder::path),
            "notpath" => add(Finder::not_path),
            "exclude" => add(Finder::exclude),
            "ignoredotfiles" => simple(&|f| f.ignore_dot_files(is_on)),
            "ignorevcs" => simple(&|f| f.ignore_vcs(is_on)),
            "ignorevcsignored" => simple(&|f| f.ignore_vcs_ignored(is_on)),
            "ignoreunreadabledirs" => simple(&|f| f.ignore_unreadable_dirs(is_on)),
            "sortbyname" => simple(&|f| f.sort_by_name(is_natural)),
            "sortbycaseinsensitivename" => simple(&|f| f.sort_by_case_insensitive_name(is_natural)),
            "sortbyextension" => simple(&|f| f.sort_by_extension()),
            "sortbysize" => simple(&|f| f.sort_by_size()),
            "sortbytype" => simple(&|f| f.sort_by_type()),
            "sortbyaccessedtime" => simple(&|f| f.sort_by_accessed_time()),
            "sortbychangedtime" => simple(&|f| f.sort_by_changed_time()),
            "sortbymodifiedtime" => simple(&|f| f.sort_by_modified_time()),
            "reversesorting" => simple(&|f| f.reverse_sorting()),
            "followlinks" => simple(&|f| f.follow_links()),
            "useunixpaths" => simple(&|f| f.use_unix_paths()),
            _ => return None,
        })
    }
}

impl PhpObject for FinderObject {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(&FINDER_TYPES, class)
    }

    fn methods(&self) -> Vec<String> {
        FINDER_METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        let result = match name.as_str() {
            "getiterator" => self.files().map(|files| {
                let mut list = PhpArray::new();
                for (path, file) in files {
                    list.insert(path.to_php_string().unwrap_or_default(), file);
                }
                Value::new_object(ArrayIterator::new(list))
            }),
            "hasresults" => self.finder().has_results().map(Value::Bool),
            "count" => self.files().map(|files| count(files.len()).into()),
            _ => {
                let result = self.configure(&name, arguments)?;
                return Some(result.map(|()| Value::new_object(self.clone())));
            }
        };
        Some(result.map_err(|error| error.to_thrown()))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        let files = self.files().map(|files| count(files.len()));
        Some(files.map_err(|error| error.to_thrown()))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(self.files().map_err(|error| error.to_thrown()))
    }
}

fn count(number: usize) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}
