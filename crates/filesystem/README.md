<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Filesystem

A port of `symfony/filesystem` v8.2.3
(`e07f57c3`), as installed by symfony/demo: `Filesystem` and `Path` on
local paths and `file://` URLs. MIT; Symfony source and tests copyright Fabien Potencier. No PHP
source code is used: the PHP built-ins (`src/php.rs`) are written from
documentation and PHP's recorded answers. Unofficial, not affiliated with
or endorsed by Symfony or PHP.

```rust
use php2rs_rustfony_filesystem::{Filesystem, Path};

assert_eq!(Path::canonicalize(b"/css/../style.css").unwrap(), b"/style.css");
assert!(Path::is_absolute(b"vfs://root/file.txt"));
let _ = Filesystem::new();
```

| Contract | Source | Evidence |
|---|---|---|
| `dumpFile()`: the atomic write (temporary file from `tempnam()` in the target's directory, content, the target's mode or `0666 & ~umask()`, `rename()` over the target, the temporary file removed on failure), missing directories created, symbolic links followed (absolute, relative, chains, dangling; a link whose target is `"0"` replaced), `file://` URLs; upstream's IOException and InvalidArgumentException messages with PHP's warnings | `Filesystem.php` | FilesystemTest's dumpFile tests (5); recorded `filesystem` (22 dumpFile calls) |
| `readFile()` (including "No such file or directory" for missing files on Windows), `chmod()` (mode and umask, several files), `mkdir()`, `rename()`, `readlink()`, `tempnam()` (local and `file://` directories, the 63-character prefix, the system's temporary directory as fallback) | `Filesystem.php` | FilesystemTest (10 more); recorded `filesystem` (17 calls) |
| `Path::canonicalize()`, `normalize()`, `getRoot()`, `isAbsolute()` / `isRelative()` (only a valid URI scheme makes a root), `makeAbsolute()`, `getHomeDirectory()` | `Path.php` | PathTest (12 of its tests; the rows for `\` as `DIRECTORY_SEPARATOR` run on Windows) |
| `Path::join()` (empty parts skipped, a part after `scheme://` keeps its slashes) and `makeRelative()` (a relative path against the root loses its leading `./` and `../` segments only; upstream's messages for an absolute path against a relative base and for different roots) | `Path.php` | PathTest's testJoin, testJoinVarArgs, testMakeRelative and its three failure tests |
| `copy()` of local files: FileNotFoundException for a missing origin, the target directory created, no copy over a target as new (whole seconds) unless forced, the source's mode masked by the umask and its modification time kept, upstream's IOException messages with PHP's warnings; `remove()` of files, links and directories (recursively, through a hidden temporary name beside a directory, reserved atomically and put back when the removal fails), missing paths ignored, "Failed to remove file" with PHP's warning | `Filesystem.php`, `Exception/FileNotFoundException.php` | FilesystemTest's testCopy* (9 of 10: a URL origin is refused, not copied) and testRemove* (5 of 8: those needing `symlink()`/`link()` wait for them) |
| `exists()`, `symlink()` (an existing link to the same target kept, another replaced, parent directories made), `hardlink()` (one or more targets; a target with the origin's inode kept), `makePathRelative()` (`.` and `..` resolved, a file without trailing slash, drive letters), `mirror()` (default walk in the system's listing order with directories listed when entered, a custom path iterator, `delete`, `override`, `follow_symlinks`, the deprecated `copy_on_windows`, links copied as links, the target inside the origin skipped) | `Filesystem.php` | FilesystemTest's testSymlink* (4), testLink* (5), testMakePathRelative* (4, 31 provider rows) and testMirror* (13) |
| `mkdir()` and `touch()` of several paths (`mkdir_all`, `touch` with a list or an iterator; a missing file created, `time` and `atime`), `chmod()` recursively, `chown()` and `chgrp()` by name or id (`lchown()`/`lchgrp()` on links, recursive; names from `/etc/passwd` and `/etc/group`), `rename()` (a directory that cannot be renamed is mirrored and removed), `readlink($path, true)`, `appendToFile()` (links followed, `LOCK_EX`), stream content as any `Read` (`dump_file_from`, `append_to_file_from`), `tempnam()` with a suffix or on another wrapper (`fopen($name, 'x+')`: `php://temp`, `http://` and `compress.zlib://` as PHP answers) | `Filesystem.php` | FilesystemTest's remaining tests (66 more); PHP's warnings checked with `php -r` |
| `Path::getDirectory()`, `getFilenameWithoutExtension()`, `getExtension()` (`mb_strtolower()` for UTF-8), `hasExtension()`, `changeExtension()`, `isLocal()`, `getLongestCommonBasePath()`, `isBasePath()` | `Path.php` | PathTest's tests of them (the `\` rows on Windows) |
| Exceptions: IOException (with `getPath()`), FileNotFoundException's generated messages, InvalidArgumentException, RuntimeException | `Exception/*.php` | ExceptionTest and the tests above |
| The public methods by name on PHP values (`by_name::call()`), as PHP-style code calls the `filesystem` service: paths as a text, an array or a `\Traversable`, options of `mirror()`, `getPath()` of an IOException; a stream as content is refused | `Filesystem.php` | recorded `objects-by-name` (9 cases, 56 calls) |

## Rust shape

- Paths and contents are bytes. The paths this crate makes have `/` on
  every system (as in symfony-finder). On Windows Path also reads `\`
  and `C:`, with upstream's Windows branches. On Windows a mode only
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
- Content is a string, or any `std::io::Read` where upstream takes a
  stream resource (its remaining bytes are written).
- `tempnam()` with a suffix or on another wrapper creates the file
  with mode 0600 where upstream sets `umask(0o077)` around `fopen()`;
  the process umask is never changed.
- Owner and group names are read from `/etc/passwd` and `/etc/group`
  (the C library's local files); other name services are not asked.
- Refused with `Class::Unsupported`: stream wrappers other than `file://`
  (`compress.zlib://`, `gs://`, user wrappers) outside `tempnam()`, and
  `phar://`, `glob://`, `data:` and `zip://` in it.

## Not ported

Six FilesystemTest tests are `n/a` in `parity/symfony/filesystem.tsv`:
copying from an `http://` URL (no HTTP stream wrapper), `tempnam()` on a
PHP userland stream wrapper (`stream_wrapper_register()`) and on
`phar://`, `remove()` with `rename()` in PHP's `disable_functions`, and
two Windows-only tests.

Vectors: `scripts/record.sh config-cache` records the Filesystem calls
with Config's caches (`crates/config/tests/data/cache.json`, replayed by
`crates/config/tests/recorded_cache.rs`).
