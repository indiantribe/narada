# Narada — Progress and Technical Lessons

What has been built, the decisions behind it, and the problems worth
remembering. This is a condensed version of the original development log.

## Status (0.9.0)

- **macOS:** all planned signals work. Not signed or notarized yet.
- **Android:** runs on an emulator with a smaller set of signals.
- **Windows, Linux:** a build workflow exists but has never been run. Fonts,
  cookies and Wi-Fi code is macOS-specific.
- **iOS:** not started.

**Before v1:** host a privacy policy, set up signing and notarization, test the
permission switches and cookie reading with Full Disk Access, look over every
screen, and re-test Android.

## Design decisions

- **Plain HTML, CSS and JavaScript, no framework.** Less to learn and maintain,
  and no bundler.
- **Signals come first, permissions are optional.** The point is what any app
  can read with no permission, so nothing is hidden behind a setup step.
- **A permission switch means "Narada may use this now".** Only macOS can grant
  or revoke. The switches start off on every launch and nothing is stored.
- **Read-only.** Narada reports what is present. It doesn't block anything or
  help disable security or management tools.
- **Show a count and a sample**, not full lists of processes or fonts.
- **Only show sections that fit the platform**, using `data-platforms` in the
  HTML and a `get_platform` command.

## Scope boundaries

- **Cookies:** site, name and expiry only. No query may name the `value` or
  `encrypted_value` columns. Decrypting stored cookies is what
  credential-stealing malware does.
- **Keyboards:** installed keyboards and their declared permissions only. Never
  keystrokes, not even for a demo.
- **Local AI servers:** list models, never send a prompt.

## Lessons: macOS

- **Open the packaged app, not just `tauri dev`.** A release build once crashed
  on launch with `Library not loaded: libswift_Concurrency.dylib`, while
  development builds ran fine. `corelocation-rs` requests the Swift library
  path, but Cargo doesn't pass a dependency's linker arguments on, so
  `build.rs` has to add `-rpath /usr/lib/swift`. Debug builds link that library
  as optional, which hid the problem.
- **An app started from a terminal reports the terminal's permissions.** macOS
  treats the terminal as responsible. Test permissions by opening the packaged
  app normally.
- **"Not allowed to look" is not "nothing there".** macOS 27 can refuse to open
  browser data folders ("Operation not permitted"). Skipping that error showed
  "no cookies found", which was wrong. Check for `PermissionDenied` and say
  "blocked".
- **Other apps create folders for browsers that aren't installed**, so a
  browser's folder doesn't prove the browser is there.
- **Wi-Fi readings of 0 mean "no reading".** `system_profiler` can report
  `0 dBm`. Real signal values are negative.
- **Wi-Fi names need Location permission.** Without it macOS returns
  `<redacted>`, but still gives the number of networks, channels and security.
- **`system_profiler` takes seconds for Wi-Fi.** Run it from an `async` command
  or the window freezes.
- **Traffic to the computer's own network address stays on loopback**, so
  checking whether a local server is reachable from the network sends nothing
  out.
- **Swift compatibility libraries live in different places** for Xcode and for
  the Command Line Tools. `build.rs` asks `xcode-select -p` and handles both.
- **The app database that records granted permissions needs Full Disk Access.**
  What an app *declares* is readable from its bundle with `plutil` and
  `codesign`.

## Lessons: Tauri and Rust

- **Rust puts source paths in the finished app.** A local build contained the
  builder's home folder, and so their username, hundreds of times.
  `scripts/tauri.mjs` adds `--remap-path-prefix` to every `tauri build`.
- **The content security policy only applies to built apps**, not `tauri dev`,
  and it doesn't cover WebRTC. It needs `ipc:` and `http://ipc.localhost`
  allowed so the page can reach Rust.
- **The web engine saves files even if the app doesn't.** WebKit kept small
  databases showing that the app was used and when. `"incognito": true` on the
  window in `tauri.conf.json` stops this: a test run on macOS left 13 files
  without it and none with it.
- **Plugin commands need permission in `capabilities/default.json`**; the app's
  own commands don't. Without a bundler, call them as
  `invoke("plugin:<name>|<command>")`.
- **Read a crate's source before relying on a summary of its API.** Several
  summaries had the wrong return types or names.
- **Some crates don't build for Android** (`corelocation-rs`,
  `starship-battery`). Limit them by target in `Cargo.toml`.
- **`sqlite3` with `immutable=1`** reads a database a running browser has open,
  without locking it.
- **Chromium stores expiry times in microseconds since 1601**, Firefox in
  seconds since 1970.

## Lessons: interface

- **Set a card's text and badge together** (`setCard()`). When they were set
  separately, cards said EXPOSED for results that were empty or had failed.
- **Badges need neutral states.** `exposed` is reachable, `safe` is blocked or
  protected, `none` is nothing there, `unknown` is couldn't tell.
- **Close a WebRTC connection on every path:** result, no more candidates,
  error, time limit and re-scan. Otherwise its sockets stay open.
- **Hover tooltips are unreliable in the web view.** Use a button that expands.
- **`[hidden]` loses to `display: flex`** unless the CSS says otherwise.

## Lessons: Android

- **A native plugin can live in the app module.** `ImePlugin.kt` sits beside
  `MainActivity.kt` and is registered by name from `lib.rs`, so no separate
  plugin crate is needed.
- **Seeing other keyboards needs a `<queries>` entry** in the manifest from
  Android 11 on. It adds visibility, not a permission.
- **The app ID is also a folder path and a Kotlin package.** Changing it means
  updating `tauri.conf.json`, `build.gradle.kts`, the source folders, the
  `package` lines and the plugin name in `lib.rs` together.
- **Use the SDK's own `avdmanager`**, not a package manager's copy, which can
  look in the wrong SDK folder.

## Lessons: licensing and privacy

- **Check a dataset's licence before bundling it.** A third-party dataset
  behind an early cookie feature allowed non-commercial use only, so the
  feature was removed. Without such data, cookie files alone can't tell
  first-party cookies from third-party ones.
- **Use made-up values in tests**, such as addresses reserved for
  documentation, never values copied from a real computer.

## Testing

`cargo test` covers the parsers, the local HTTP reader, missing Wi-Fi readings
and blocked cookie folders. The interface has no automated tests, so open the
packaged app and look at every card after changing it.
