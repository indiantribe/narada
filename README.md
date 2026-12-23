# Narada

**See what your apps can quietly access.**

Narada is a desktop app that shows you what any ordinary app on your computer
can read about you, mostly without asking. It reads those signals on your own
machine, shows them to you, and marks each one *exposed* or *safe*.

It is an awareness tool. It doesn't block, clean or change anything.

## Status

Version 1.0.0. **macOS comes first.**

| Platform | State |
|---|---|
| macOS | Main target. All the signals below except Keyboard / IME. |
| Android | Early. Runs on an emulator with a smaller set of signals. |
| Windows, Linux | Not supported yet. Built only if people ask on theindiantribe.com, and several signals are still macOS-only. |
| iOS | Not started. |

**Download.** The signed and notarised Mac app is on the
[latest release](https://github.com/indiantribe/narada/releases/latest). It
runs on Apple Silicon and Intel Macs. You can also build it yourself, as
described below.

## What it shows

| Section | Signals |
|---|---|
| Permissions | Whether Narada itself holds Location, Camera, Microphone, Accessibility, Screen Recording, Full Disk Access and Input Monitoring. Each is optional and off by default. |
| Time & Locale | Time zone, language |
| Identity & System | Username, device name, OS version, CPU type and core count |
| Hardware Resources | Memory, disk space, uptime, battery |
| Network | Local IP address, and whether a web page could learn it through WebRTC |
| VPN & Proxy | VPN state, tunnel interfaces, system proxy, DNS servers |
| Nearby Wireless | Current Wi-Fi network, nearby networks, Wi-Fi MAC address, Bluetooth state and known devices |
| Browser Fingerprinting | Screen size, user agent, display preferences, canvas/WebGL fingerprint, Battery Status API |
| Running Processes | How many processes are running, with a sample of names |
| Local AI Models | Local model servers (Ollama, LM Studio, llama.cpp, Jan, GPT4All) and installed AI apps that send prompts to a vendor |
| Remote Access | Remote-desktop and virtual-machine apps, installed or running |
| Cloud Sync & Telemetry | Active sync folders, and whether Mac analytics are shared |
| Managed & Monitored | Device management, IT-pushed settings, security agents, HTTPS-inspection certificates |
| App Access Inspector | What a chosen app asks for, and what macOS has granted it (the second part needs Full Disk Access) |
| Clipboard | Current clipboard text |
| Installed Fonts | Font count and a sample |
| Browser Cookies | Cookie counts per browser, and a sample of site, name and expiry |
| Keyboard / IME | Android only: installed keyboards and the permissions they declare |

## Privacy

**Narada has no server, account, analytics, crash reporting or auto-updater.
It contains no code that sends your results anywhere.** Its interface loads no
fonts, scripts or images from the internet, and the built app has a content
security policy that blocks the page from loading any.

Read the full [privacy policy](PRIVACY.md) for what Narada reads, what it
never does and how that was checked.

Two features do use networking, and you should know about them:

- **Local AI Models** asks five fixed ports on your own computer whether a
  model server is running. If one answers, Narada asks again using your
  computer's own local network address, to see if other devices could reach it.
  macOS keeps both requests inside the machine. Narada never sends a prompt.
- **The WebRTC check** briefly opens network sockets to find out whether your
  local IP leaks. It uses no STUN or TURN server. The macOS web engine may
  announce a temporary random name on your local network as part of this.

Other limits Narada keeps to:

- **Cookies:** it reads the site, name and expiry only. It never reads or
  decrypts a cookie's value. It looks for Chrome, Edge, Brave, Chromium, Vivaldi
  and Firefox, not Safari. Recent macOS versions may block those files unless
  you grant Full Disk Access; Narada then says "blocked" and leaves it there.
- **Keyboards:** it reads declared permissions only, never keystrokes.
- **Camera, microphone and location:** it can ask macOS for the permission, but
  never records anything or requests your position.
- **Storage:** it doesn't save your results. They are gone when you close it.
  Its window runs in private mode, so on macOS the web engine leaves no files
  behind either. macOS does remember any permission you grant.

macOS itself has its own network activity, which Narada doesn't control.

## Run it

You need:

- [Rust](https://rustup.rs)
- [Node.js](https://nodejs.org) 20 or newer
- Apple's Command Line Tools: `xcode-select --install`

Then, from the project folder:

```sh
npm ci                # install the Tauri command-line tool (first time only)
npm run tauri dev     # build and open the app
```

The first build takes several minutes. In this mode the Permissions section
shows what your *terminal app* has been granted, not Narada, and the Location
prompt may not appear. Use a packaged build to test permissions.

## Build it

```sh
npm run tauri -- build --no-sign --bundles app
```

The app lands in `src-tauri/target/release/bundle/macos/Narada.app`. Build it
this way rather than with `cargo build`: the npm script also keeps your home
folder path, and so your username, out of the finished app. This build
is not signed or notarized by Apple, so macOS will warn about it if you send it
to another Mac.

Run the tests:

```sh
cd src-tauri && cargo test
```

## How it's put together

| Path | What it is |
|---|---|
| `src/` | The interface: plain HTML, CSS and JavaScript |
| `src-tauri/src/lib.rs` | The Rust code that reads each signal |
| `src-tauri/gen/android/` | The Android project |
| `scripts/tauri.mjs` | Runs Tauri, and removes personal paths from builds |
| `PROGRESS.md` | Design decisions and technical lessons |

Built with [Tauri](https://tauri.app).

## License

Narada is under the [MIT License](LICENSE), © 2026 Indian Tribe AB. It bundles
no third-party datasets. The open-source libraries it is built with keep their
own licenses.
