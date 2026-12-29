# php2rs-rustfony-joli-notif-notifier

Port of [symfony/joli-notif-notifier](https://github.com/symfony/joli-notif-notifier)
(pin in `parity/packages.tsv`): the desktop notifications of
`php2rs-rustfony-notifier`.

```text
jolinotif://default
```

- `JoliNotifTransport` shows a `DesktopMessage` with a program of the
  operating system.
- `JoliNotifOptions` holds the path of an icon and the extra options
  (`subtitle`, `sound` and `url`), which some programs can use.
- `JoliNotifTransportFactory` creates the transport from a `jolinotif` DSN.

The module `jolinotif` is the part of
[jolicode/jolinotif](https://github.com/jolicode/JoliNotif) 3.4.2 (MIT) that
the bridge uses. It selects the best program that is installed:

| System | Programs |
|---|---|
| Linux and other Unix | `kdialog`, `growlnotify`, `notify-send`, `terminal-notifier` |
| macOS | `growlnotify`, `terminal-notifier`, `osascript` |
| Windows 10 or higher, WSL | `powershell.exe`, `snoretoast` |

These parts of the library are not ported:

- `LibNotifyDriver`, which calls the C library libnotify. `notify-send`, from
  the same project, does this work;
- the programs `snoretoast-x86.exe` and `notifu.exe` that are in the PHP
  package. An installed `snoretoast` is used. `notifu` is for Windows 7, where
  Rust programs do not run;
- icons in a PHAR file.

Tests: `cargo test -p php2rs-rustfony-joli-notif-notifier`. No test shows a
notification.
