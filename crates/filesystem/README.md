# Symfony Filesystem

Private workspace crate: a port of `symfony/filesystem` v8.1.9
(`43d109c8`), as installed by symfony/demo, on local paths and `file://`
URLs. MIT; Symfony source and tests copyright Fabien Potencier. No PHP
source code is used: the PHP built-ins (`src/php.rs`) are written from
documentation and PHP's recorded answers. Unofficial, not affiliated with
or endorsed by Symfony or PHP.

```rust
use symfony_filesystem::{Filesystem, Path};

assert_eq!(Path::canonicalize(b"/css/../style.css").unwrap(), b"/style.css");
assert!(Path::is_absolute(b"vfs://root/file.txt"));
let _ = Filesystem::new();
```

| Contract | Source | Evidence |
|---|---|---|
| `dumpFile()`: the atomic write (temporary file from `tempnam()` in the target's directory, content, the target's mode or `0666 & ~umask()`, `rename()` over the target, the temporary file removed on failure), missing directories created, symbolic links followed (absolute, relative, chains, dangling; a link whose target is `"0"` replaced), `file://` URLs; upstream's IOException and InvalidArgumentException messages with PHP's warnings | `Filesystem.php` | FilesystemTest's dumpFile tests (5); recorded `filesystem` (22 dumpFile calls) |
| `readFile()` (including "No such file or directory" for missing files on Windows), `chmod()` (mode and umask, several files), `mkdir()`, `rename()`, `readlink()`, `tempnam()` (local and `file://` directories, the 63-character prefix, the system's temporary directory as fallback) | `Filesystem.php` | FilesystemTest (10 more); recorded `filesystem` (17 calls) |
| `Path::canonicalize()`, `normalize()`, `getRoot()`, `isAbsolute()` / `isRelative()` (`parse_url()` giving anything but null), `makeAbsolute()`, `getHomeDirectory()` | `Path.php` | PathTest (12 of its tests, the rows for `/` as `DIRECTORY_SEPARATOR`) |
| `Path::join()` (empty parts skipped, a part after `scheme://` keeps its slashes) and `makeRelative()` (a relative path against the root loses its leading `./` and `../` segments only; upstream's messages for an absolute path against a relative base and for different roots) | `Path.php` | PathTest's testJoin, testJoinVarArgs, testMakeRelative and its three failure tests |
| `copy()` of local files: FileNotFoundException for a missing origin, the target directory created, no copy over a target as new (whole seconds) unless forced, the source's mode masked by the umask and its modification time kept, upstream's IOException messages with PHP's warnings; `remove()` of files, links and directories (recursively, through a hidden temporary name beside a directory), missing paths ignored, "Failed to remove file" with PHP's warning | `Filesystem.php`, `Exception/FileNotFoundException.php` | FilesystemTest's testCopy* (9 of 10: a URL origin is refused, not copied) and testRemove* (5 of 8: those needing `symlink()`/`link()` wait for them) |
| `exists()`, `symlink()` (an existing link to the same target kept, another replaced, parent directories made), `hardlink()` (one or more targets; a target with the origin's inode kept), `makePathRelative()` (`.` and `..` resolved, a file without trailing slash, drive letters), `mirror()` (default walk in the system's listing order with directories listed when entered, a custom path iterator, `delete`, `override`, `follow_symlinks`, the deprecated `copy_on_windows`, links copied as links, the target inside the origin skipped) | `Filesystem.php` | FilesystemTest's testSymlink* (4), testLink* (5), testMakePathRelative* (4, 31 provider rows) and testMirror* (13) |
| `mkdir()` of several directories (made recursively; a file in the way an IOException), `touch()` (missing files created, now or the given modification and access times, upstream's message with PHP's "Unable to create file" or "Utime failed" warning), `chmod()` recursive (the directory first, then its `FilesystemIterator` entries, links not followed), `chown()` / `chgrp()` by name or id (a directory's entries first when recursive, `lchown()` / `lchgrp()` for a link, PHP's "Unable to find uid/gid" warning for an unknown name; Unix only), `appendToFile()` (`FILE_APPEND`, `LOCK_EX`, missing directory created, links followed), `rename()`, `readlink($path, true)` (the `realpath()` of an existing path), `tempnam()` with a suffix (10 names `<dir>/<prefix><8 hex digits><suffix>` opened with `'x+'` as private files; `http://` and `https://` refuse it with PHP's warnings) | `Filesystem.php` | FilesystemTest's testMkdir* (4), testTouch* (5), testFilesExists* and testInvalidFileNotExists (5), testChmod* (3), testChown* (9), testChgrp* (9), testRename* (4), testRead*Link* and testReadUnreadableFile (8), testRemove* (3), testAppendToFile* (4), testTempnam* (4), testDump* (3); PHP 8.4's warnings checked in its container |
| `Path::getDirectory()`, `getFilenameWithoutExtension()`, `getExtension()` / `hasExtension()` (lowercased as `mb_strtolower()` for UTF-8, else `strtolower()`), `changeExtension()`, `isLocal()`, `getLongestCommonBasePath()`, `isBasePath()` | `Path.php` | PathTest's 8 tests for them (the rows for `/` as `DIRECTORY_SEPARATOR`) |
| Exceptions: IOException (with `getPath()`), FileNotFoundException (its generated message with or without a path), InvalidArgumentException, RuntimeException | `Exception/*.php` | ExceptionTest (4) and the tests above |

## Rust shape

- Paths and contents are bytes. `DIRECTORY_SEPARATOR` is `/` on every
  system (Linux behaviour is canonical, as in symfony-finder): Path's
  Windows branches (`\`, `C:`) are not ported. On Windows a mode only
  sets or clears the read-only attribute, as PHP's `chmod()` does there,
  and `umask()` is 0.
- `umask()` is read (from `/proc/self/status` on Linux, from a probe file
  elsewhere on Unix), never set: Rust has no safe call for it. So
  testDumpFile expects `0666 & ~umask()` for the umask the tests run with.
- Path reads `HOME`, `HOMEDRIVE` and `HOMEPATH` through an `Env` (the
  process's by default) because Rust cannot change its environment
  safely; upstream's tests use `putenv()`. Its canonical-path buffer is a
  cache only and is not ported.
- `tempnam()` names are the prefix and 19 random characters (13 from
  `[a-z0-9]`, 6 from `[a-zA-Z0-9]`), the form PHP 8.4's take, from the
  OS random source (`getrandom`); files are created with `O_EXCL` and
  mode 0600.
- Missing files and paths through a file (`a.txt/x`) read as "No such
  file or directory" on every host, as the pinned PHP tests expect.
  Other failure reasons retain the host's native error text.
- Content is a string; a stream resource has no counterpart.
- A `string|iterable` of paths is a slice (`&[&[u8]]`); `mkdir()` of one
  directory keeps its own method next to `mkdir_many()`. Optional and
  boolean arguments that change what a method does are their own methods:
  `chmod_recursive()`, `readlink_canonical()`, `tempnam_with_suffix()`.
  A `string|int` user or group is an `Owner` (a name or an id).
- `chown()` and `chgrp()` look names up in the system's user and group
  databases with `uzers`; off Unix they are refused with
  `Class::Unsupported`.
- Refused with `Class::Unsupported`: stream wrappers other than `file://`
  (`compress.zlib://`, `gs://`, user wrappers) and renaming a directory
  (upstream's `mirror()` fallback).

## Not ported

Stream resources as content, and the `compress.zlib://`, `php://temp`,
`phar://` and user stream wrappers (9 upstream tests, `n/a` in
`parity/symfony/filesystem.tsv`).

Vectors: `scripts/record.sh config-cache` records the Filesystem calls
with Config's caches (`crates/config/tests/data/cache.json`, replayed by
`crates/config/tests/recorded_cache.rs`).
