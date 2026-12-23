use serde::Serialize;

// `#[derive(Serialize)]` auto-generates the code that turns this struct into
// JSON when Tauri sends it to the frontend — so on the JS side, invoke() will
// resolve to a plain object: { username: "...", deviceName: "...", os: "..." }.
// Tauri does NOT rename fields for us on the way out (only incoming JS
// arguments get that treatment), so we add `serde(rename_all)` ourselves to
// get idiomatic camelCase on the JS side instead of Rust's snake_case.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemInfo {
    username: String,
    device_name: String,
    os: String,
}

// Username, device name, and OS version: three more things any app on the
// system can read without asking. The `?` operator here means "if this
// returns an Err, stop and return that Err immediately" — it's a shorthand
// for the same map_err-and-return pattern as get_timezone, just spread across
// several fallible calls in a row instead of one.
#[tauri::command]
fn get_system_info() -> Result<SystemInfo, String> {
    Ok(SystemInfo {
        username: whoami::username().map_err(|e| e.to_string())?,
        device_name: whoami::devicename().map_err(|e| e.to_string())?,
        os: whoami::platform().to_string(),
    })
}

// Desktop-only: `starship-battery` (see Cargo.toml) has no mobile backend, so
// the struct, command and its handler entry are all `#[cfg(desktop)]`. On
// Android/iOS the frontend's invoke just rejects and the row reads "couldn't
// read it", same as a Mac with no battery.
#[cfg(desktop)]
#[derive(Serialize)]
struct BatteryInfo {
    percent: f32,
    charging: bool,
}

// Not every Mac has a battery (a Mac mini or Mac Studio doesn't), so this
// returns `Option<BatteryInfo>` *inside* a `Result`: the outer Result is for
// "something went wrong asking the OS," the inner Option is for "the OS
// answered fine, there's just no battery to report on."
#[cfg(desktop)]
#[tauri::command]
fn get_battery_status() -> Result<Option<BatteryInfo>, String> {
    let manager = starship_battery::Manager::new().map_err(|e| e.to_string())?;
    let mut batteries = manager.batteries().map_err(|e| e.to_string())?;

    match batteries.next() {
        None => Ok(None),
        Some(battery) => {
            let battery = battery.map_err(|e| e.to_string())?;
            let percent = battery
                .state_of_charge()
                .get::<starship_battery::units::ratio::percent>();
            let charging = battery.state() == starship_battery::State::Charging;
            Ok(Some(BatteryInfo { percent, charging }))
        }
    }
}

// Our first real privacy signal: any app (or web page) can silently read the
// system timezone. `iana_time_zone::get_timezone()` is the same OS call they'd
// use to do it — we're just the ones telling the user about it.
//
// It returns a `Result` because the underlying OS call can fail (rare, but
// possible). Tauri requires the error type to implement `Serialize` so it can
// be sent to JS as JSON, so we convert whatever error we get into a plain
// `String` with `.map_err(...)`.
#[tauri::command]
fn get_timezone() -> Result<String, String> {
    iana_time_zone::get_timezone().map_err(|e| e.to_string())
}

// `std::thread::available_parallelism()` is part of Rust's standard library
// (no external crate needed) — it asks the OS how many CPU threads it thinks
// are usable, which is exactly what any app profiling/fingerprinting your
// hardware would call. It returns a `NonZeroUsize` (a usize that's guaranteed
// never to be 0), so `.get()` unwraps it into a plain `usize` to send as JSON.
#[tauri::command]
fn get_cpu_core_count() -> Result<usize, String> {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .map_err(|e| e.to_string())
}

// Free — no external crate, not even a function call. `std::env::consts::ARCH`
// is a compile-time constant baked into the standard library itself.
#[tauri::command]
fn get_cpu_architecture() -> String {
    std::env::consts::ARCH.to_string()
}

// Same idea, for the OS: "macos" | "windows" | "linux" | "android" | "ios".
// The frontend uses this to hide signals that can't work on the current
// platform (see `data-platforms` in index.html) instead of rendering an
// empty or error card.
#[tauri::command]
fn get_platform() -> String {
    std::env::consts::OS.to_string()
}

// sysinfo's `System::long_os_version()` and `System::uptime()` are
// "associated functions" (called on the type itself, `System::...`, no `::new()`
// needed) because the OS exposes this info globally — there's nothing to
// "refresh" first, unlike per-process data.
//
// `long_os_version()` returns `Option<String>` (None on the rare system where
// it truly can't be determined), so `.unwrap_or_else(...)` supplies a
// fallback instead of the command failing outright.
#[tauri::command]
fn get_os_version() -> String {
    sysinfo::System::long_os_version().unwrap_or_else(|| "unknown".to_string())
}

#[tauri::command]
fn get_uptime_seconds() -> u64 {
    sysinfo::System::uptime()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MemoryInfo {
    total_gb: f64,
    available_gb: f64,
}

fn bytes_to_gb(bytes: u64) -> f64 {
    bytes as f64 / 1024.0 / 1024.0 / 1024.0
}

// Unlike the associated functions above, memory usage changes constantly, so
// it's read through a `System` instance that we explicitly ask to refresh —
// that's sysinfo's way of saying "go query the OS right now."
#[tauri::command]
fn get_memory_info() -> MemoryInfo {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    MemoryInfo {
        total_gb: bytes_to_gb(sys.total_memory()),
        available_gb: bytes_to_gb(sys.available_memory()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiskInfo {
    total_gb: f64,
    available_gb: f64,
}

#[tauri::command]
fn get_disk_info() -> Option<DiskInfo> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks.list().first().map(|disk| DiskInfo {
        total_gb: bytes_to_gb(disk.total_space()),
        available_gb: bytes_to_gb(disk.available_space()),
    })
}

// Your local-network IP (e.g. 192.168.1.42) — separate from your public IP,
// this is what lets devices on the same Wi-Fi/router find each other, and
// it's also a vector web pages have historically been able to leak via
// WebRTC without any permission prompt.
#[tauri::command]
fn get_local_ip() -> Result<String, String> {
    local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcessSummary {
    count: usize,
    sample: Vec<String>,
}

// This is the "bigger lift" tier's first entry — bigger not because the code
// is hard, but because of what it demonstrates: any ordinary process on your
// Mac (no special permission needed) can enumerate every other process
// running, by name. We only show a count plus a handful of names rather than
// all 400-800+ of them, to keep the UI readable, but the underlying access is
// total.
#[tauri::command]
fn get_running_processes() -> ProcessSummary {
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();

    let mut names: Vec<String> = sys
        .processes()
        .values()
        .map(|process| process.name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names.dedup();

    ProcessSummary {
        count: sys.processes().len(),
        sample: names.into_iter().take(8).collect(),
    }
}

// Location uses corelocation-rs, which is a macOS-only dependency (see
// Cargo.toml) — so the whole feature, struct and both commands, is compiled
// only for macOS. On other targets the frontend's `invoke("get_location…")`
// simply rejects and the Permissions panel shows "not granted", which is the
// same graceful path as the user declining.
#[cfg(target_os = "macos")]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LocationPermissionInfo {
    status: String,
    services_enabled: bool,
}

// `LocationManager::global_authorization_status()` is a class-level query
// (like sysinfo's associated functions earlier) — it wraps CoreLocation's
// CLLocationManager.authorizationStatus() and just reads a value, with no
// CLLocationManager *instance*, no delegate, and no permission prompt
// triggered. `{status:?}` works because AuthorizationStatus derives Debug,
// giving readable names like "NotDetermined" or "AuthorizedAlways" for free.
#[cfg(target_os = "macos")]
#[tauri::command]
fn get_location_permission_status() -> LocationPermissionInfo {
    let status = corelocation::LocationManager::global_authorization_status();
    LocationPermissionInfo {
        status: format!("{status:?}"),
        services_enabled: corelocation::LocationManager::location_services_enabled(),
    }
}

// The counterpart to `get_location_permission_status`: the *request*. Every
// other signal in this app is deliberately read-only, but the Permissions
// panel lets the user opt in on purpose. Unlike the class-level status query
// above, this needs a real `LocationManager` *instance* — creating one and
// calling `request_when_in_use_authorization()` is what actually pops the
// macOS "Allow Narada to use your location?" dialog. macOS only shows that
// dialog for a properly bundled `.app` with an `NSLocationWhenInUseUsage-
// Description` string (we added one to Info.plist in #4); under `tauri dev`
// the raw binary may not qualify, in which case the status simply stays
// `NotDetermined` and the app's behaviour is unchanged — the same "revert"
// path as the user declining.
// CoreLocation shows its dialog a moment *after* the request is made, and only
// while the manager that made the request is still alive. The first version
// created the manager inside the command and dropped it as the command ended,
// so the dialog never appeared in the built app. Now the manager is created on
// the main thread and kept for the life of the app. It is not `Send`, so it
// lives in a thread-local that is only ever touched on the main thread.
#[cfg(target_os = "macos")]
thread_local! {
    static LOCATION_MANAGER: std::cell::RefCell<Option<corelocation::LocationManager>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(target_os = "macos")]
#[tauri::command]
async fn request_location_permission(app: tauri::AppHandle) -> Result<(), String> {
    app.run_on_main_thread(|| {
        LOCATION_MANAGER.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                *slot = corelocation::LocationManager::new().ok();
            }
            if let Some(manager) = slot.as_ref() {
                manager.request_when_in_use_authorization();
            }
        });
    })
    .map_err(|e| e.to_string())
}

// ---- Nearby Wi-Fi & Bluetooth -------------------------------------------
//
// These read the wireless environment the same way anyone can from a
// terminal: by running macOS's built-in `system_profiler` tool and parsing
// its JSON. No permission prompt is involved, and no new crate — `serde_json`
// is already a dependency.
//
// Note what macOS still withholds without Location permission: the *names*
// (SSIDs) of Wi-Fi networks come back as the literal string "<redacted>". We
// surface that redaction rather than hide it — the gap is the point.
//
// `system_profiler SPAirPortDataType` is slow (~4s), so both commands are
// `async fn`. Tauri runs async commands off the UI thread, so the window
// stays responsive while the frontend still shows "loading…".

// Run `system_profiler <data_type> -json` and parse stdout into a JSON tree.
fn system_profiler_json(data_type: &str) -> Result<serde_json::Value, String> {
    let output = std::process::Command::new("system_profiler")
        .args([data_type, "-json"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "system_profiler {data_type} exited with {}",
            output.status
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

// serde_json's `pointer()` walks a path like "/a/0/b" through the tree and
// returns None if any step is missing — much tidier than a tower of nested
// `match` arms for system_profiler's deep, awkward key names. This helper
// runs a pointer and hands back the leaf as an owned String if it's a string.
fn str_at(value: &serde_json::Value, pointer: &str) -> Option<String> {
    value.pointer(pointer)?.as_str().map(|s| s.to_string())
}

// "spairport_security_mode_wpa2_personal" -> "wpa2 personal"
fn tidy_security(raw: &str) -> String {
    raw.strip_prefix("spairport_security_mode_")
        .unwrap_or(raw)
        .replace('_', " ")
}

// macOS reports "signal / noise", e.g. "-52 dBm / -90 dBm". Real readings are
// always negative; newer macOS versions send "0 dBm" when they have no reading
// to give (or won't give it). Zero would look like an impossibly perfect
// signal, so drop it. Noise on its own means little, so no signal = no row.
fn tidy_signal_noise(raw: &str) -> Option<String> {
    let real = |part: &str| {
        let dbm: i64 = part.split_whitespace().next()?.parse().ok()?;
        (dbm < 0).then(|| format!("{dbm} dBm"))
    };
    let mut parts = raw.split('/');
    let signal = real(parts.next()?)?;
    Some(match parts.next().and_then(real) {
        Some(noise) => format!("signal {signal}, noise {noise}"),
        None => format!("signal {signal}"),
    })
}

// These two addresses are placeholders an OS hands out instead of the real
// one, so showing them as "your MAC address" would be wrong.
fn real_mac(mac: String) -> Option<String> {
    (mac != "00:00:00:00:00:00" && mac != "02:00:00:00:00:00").then_some(mac)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WifiInfo {
    // None when macOS redacts the name (Narada has no Location permission).
    ssid: Option<String>,
    channel: Option<String>,
    security: Option<String>,
    signal_noise: Option<String>,
    tx_rate_mbps: Option<i64>,
    card_mac: Option<String>,
    nearby_count: usize,
    nearby_channels: Vec<String>,
}

#[tauri::command]
async fn get_wifi_info() -> Result<Option<WifiInfo>, String> {
    let root = system_profiler_json("SPAirPortDataType")?;

    let interfaces = match root
        .pointer("/SPAirPortDataType/0/spairport_airport_interfaces")
        .and_then(|v| v.as_array())
    {
        Some(list) if !list.is_empty() => list,
        _ => return Ok(None), // no Wi-Fi hardware on this machine
    };

    // Pick the real Wi-Fi interface: the one that either lists nearby networks
    // or is currently associated (has a channel). Macs also list `awdl0`, the
    // AirDrop/AirPlay interface, which has neither.
    let iface = interfaces
        .iter()
        .find(|i| {
            i.get("spairport_airport_other_local_wireless_networks").is_some()
                || i.pointer(
                    "/spairport_current_network_information/spairport_network_channel",
                )
                .is_some()
        })
        .or_else(|| interfaces.first())
        .expect("interfaces is non-empty (checked above)");

    let ssid = str_at(iface, "/spairport_current_network_information/_name")
        .filter(|name| name != "<redacted>");

    let security =
        str_at(iface, "/spairport_current_network_information/spairport_security_mode")
            .map(|s| tidy_security(&s));

    let nearby = iface
        .get("spairport_airport_other_local_wireless_networks")
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let nearby_channels = nearby
        .iter()
        .filter_map(|n| str_at(n, "/spairport_network_channel"))
        .take(6)
        .collect();

    Ok(Some(WifiInfo {
        ssid,
        channel: str_at(
            iface,
            "/spairport_current_network_information/spairport_network_channel",
        ),
        security,
        signal_noise: str_at(
            iface,
            "/spairport_current_network_information/spairport_signal_noise",
        )
        .and_then(|raw| tidy_signal_noise(&raw)),
        tx_rate_mbps: iface
            .pointer("/spairport_current_network_information/spairport_network_rate")
            .and_then(|v| v.as_i64())
            .filter(|mbps| *mbps > 0), // 0 = no reading, same as the signal
        card_mac: str_at(iface, "/spairport_wireless_mac_address").and_then(real_mac),
        nearby_count: nearby.len(),
        nearby_channels,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BluetoothInfo {
    powered_on: bool,
    controller_address: Option<String>,
    device_count: usize,
    device_names: Vec<String>,
}

#[tauri::command]
async fn get_bluetooth_info() -> Result<BluetoothInfo, String> {
    let root = system_profiler_json("SPBluetoothDataType")?;
    let bt = root.pointer("/SPBluetoothDataType/0");

    let powered_on = bt
        .and_then(|b| str_at(b, "/controller_properties/controller_state"))
        .map(|state| state == "attrib_on")
        .unwrap_or(false);
    let controller_address =
        bt.and_then(|b| str_at(b, "/controller_properties/controller_address"))
            .and_then(real_mac);

    // Each of these keys (any may be absent) holds an array of one-key objects
    // like { "AirPods Pro": { ...props... } } — so the device name IS the key.
    let mut device_names = Vec::new();
    for key in ["device_connected", "device_paired", "device_not_connected"] {
        let Some(list) = bt.and_then(|b| b.get(key)).and_then(|v| v.as_array()) else {
            continue;
        };
        for entry in list {
            if let Some(obj) = entry.as_object() {
                device_names.extend(obj.keys().cloned());
            }
        }
    }
    let device_count = device_names.len();
    device_names.truncate(6);

    Ok(BluetoothInfo {
        powered_on,
        controller_address,
        device_count,
        device_names,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FontSummary {
    count: usize,
    sample: Vec<String>,
}

// Bigger Lift #6. Any app can walk these directories — they're world-readable,
// no permission involved — and read off every installed font. The exact set of
// fonts on a machine is a long-standing fingerprinting signal: browsers now
// deliberately limit which fonts a web page can see, but a native app has no
// such limit. We list a count plus a sample, same shape as the process list.
#[tauri::command]
fn get_installed_fonts() -> FontSummary {
    // "Helvetica.ttc" -> true; "readme.txt" -> false.
    fn is_font_file(path: &std::path::Path) -> bool {
        matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("ttf" | "ttc" | "otf" | "dfont")
        )
    }

    fn push_stem(path: &std::path::Path, out: &mut Vec<String>) {
        if is_font_file(path) {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                out.push(stem.to_string());
            }
        }
    }

    // Read one directory and, one level down, each of its subdirectories —
    // macOS keeps extra fonts in `/System/Library/Fonts/Supplemental`. A
    // missing or unreadable directory is just skipped.
    fn collect_from(dir: &std::path::Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Ok(sub_entries) = std::fs::read_dir(&path) {
                    for sub_entry in sub_entries.flatten() {
                        push_stem(&sub_entry.path(), out);
                    }
                }
            } else {
                push_stem(&path, out);
            }
        }
    }

    let home = std::env::var("HOME").unwrap_or_default();
    let dirs = [
        "/System/Library/Fonts".to_string(),
        "/Library/Fonts".to_string(),
        format!("{home}/Library/Fonts"),
    ];

    let mut names = Vec::new();
    for dir in &dirs {
        collect_from(std::path::Path::new(dir), &mut names);
    }
    names.sort();
    names.dedup();

    FontSummary {
        count: names.len(),
        sample: names.into_iter().take(8).collect(),
    }
}

// ---- Cookie metadata (Bigger Lift #7, final) --------------------------
//
// SCOPE — READ THIS BEFORE CHANGING ANYTHING HERE. This command reads only
// cookie *metadata*: which site set the cookie, the cookie's name, and when
// it expires. It must NEVER read a cookie's value. Chromium keeps values in
// the `value` / `encrypted_value` columns, encrypted with a key held in the
// macOS Keychain — decrypting another app's stored session cookies is
// exactly the move a credential stealer makes. Every SELECT below is
// hard-coded to metadata columns; there is no code path here that reads a
// value, and there must never be one.
//
// The signal: wherever macOS allows it, an app running as you can open these
// SQLite files (in ~/Library/Application Support) and enumerate every site
// you hold a session with. Newer macOS versions refuse ("Operation not
// permitted"). We report that refusal as "blocked", never as "none found",
// and don't try to get around it.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CookieRecord {
    browser: String,
    domain: String,
    name: String,
    expires: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CookieSummary {
    total: usize,
    stores: Vec<String>,
    sample: Vec<CookieRecord>,
    // Browsers whose data exists but which macOS wouldn't let us open.
    blocked: Vec<String>,
    // Every browser we look for, so "none found" can say what that covers.
    looked_for: Vec<&'static str>,
}

// Run one query against a SQLite file through the `sqlite3` CLI (same
// shell-out style as system_profiler in #5). `immutable=1` opens it
// read-only and skips locking — safe because we only ever read, and it
// means an open browser holding the file doesn't block us. `sqlite3 -json`
// prints nothing for an empty result set, so treat that as `[]`.
fn sqlite_query_json(db: &std::path::Path, query: &str) -> Result<serde_json::Value, String> {
    let uri = format!("file:{}?immutable=1", db.display());
    let output = std::process::Command::new("sqlite3")
        .args(["-json", &uri, query])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(serde_json::Value::Array(Vec::new()));
    }
    serde_json::from_str(trimmed).map_err(|e| e.to_string())
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// A short "how far from now" label instead of a formatted date — no calendar
// crate needed, and "in 412d" tells the tracking story better than a date.
fn expiry_label(expiry_unix: i64, now: i64) -> String {
    if expiry_unix <= 0 {
        return "session".to_string();
    }
    let days = (expiry_unix - now) / 86_400;
    if days < 0 {
        "expired".to_string()
    } else if days == 0 {
        "<1d".to_string()
    } else {
        format!("in {days}d")
    }
}

// First row's `n` column as a count, or 0 if the query failed / was empty.
fn count_from(value: &serde_json::Value) -> usize {
    value
        .get(0)
        .and_then(|row| row.get("n"))
        .and_then(|n| n.as_i64())
        .unwrap_or(0)
        .max(0) as usize
}

fn str_field(row: &serde_json::Value, key: &str) -> String {
    row.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("?")
        .to_string()
}

#[derive(Clone, Copy, PartialEq)]
enum CookieSchema {
    Chromium,
    Firefox,
}

struct CookieStore {
    label: String, // e.g. "Microsoft Edge / Default"
    db: std::path::PathBuf,
    schema: CookieSchema,
}

// (name, data folder under ~/Library/Application Support, app bundle, schema)
const COOKIE_BROWSERS: [(&str, &str, &str, CookieSchema); 6] = [
    ("Google Chrome", "Google/Chrome", "Google Chrome.app", CookieSchema::Chromium),
    ("Microsoft Edge", "Microsoft Edge", "Microsoft Edge.app", CookieSchema::Chromium),
    ("Brave", "BraveSoftware/Brave-Browser", "Brave Browser.app", CookieSchema::Chromium),
    ("Chromium", "Chromium", "Chromium.app", CookieSchema::Chromium),
    ("Vivaldi", "Vivaldi", "Vivaldi.app", CookieSchema::Chromium),
    ("Firefox", "Firefox/Profiles", "Firefox.app", CookieSchema::Firefox),
];

#[derive(Default)]
struct CookieDiscovery {
    stores: Vec<CookieStore>,
    blocked: Vec<String>,
}

// Find every cookie database on the machine, and note the browsers macOS
// wouldn't let us look into.
fn discover_cookie_stores() -> CookieDiscovery {
    let home = std::env::var("HOME").unwrap_or_default();
    let home = std::path::Path::new(&home);
    discover_cookie_stores_in(home, |app| {
        std::path::Path::new("/Applications").join(app).exists()
            || home.join("Applications").join(app).exists()
    })
}

// The testable half: `home` and the "is this app installed?" check are passed
// in, so a test can point it at a temporary folder.
fn discover_cookie_stores_in(
    home: &std::path::Path,
    app_installed: impl Fn(&str) -> bool,
) -> CookieDiscovery {
    // "You may not open this" is a different answer from "it isn't there".
    let denied = |e: &std::io::Error| e.kind() == std::io::ErrorKind::PermissionDenied;
    let mut found = CookieDiscovery::default();

    for (browser, folder, app, schema) in COOKIE_BROWSERS {
        let root = home.join("Library/Application Support").join(folder);
        let mut blocked = false;

        match std::fs::read_dir(&root) {
            Err(e) => blocked = denied(&e),
            Ok(entries) => {
                for entry in entries.flatten() {
                    let profile = entry.file_name().to_string_lossy().into_owned();
                    // Chromium profile folders are "Default", "Profile 1"…
                    // Firefox gives each profile a random name, so take all.
                    let file = match schema {
                        CookieSchema::Chromium
                            if profile == "Default" || profile.starts_with("Profile ") =>
                        {
                            "Cookies"
                        }
                        CookieSchema::Chromium => continue,
                        CookieSchema::Firefox => "cookies.sqlite",
                    };
                    let db = entry.path().join(file);
                    // Opening (and at once closing) the file is the only way
                    // to learn whether macOS will let us read it.
                    match std::fs::File::open(&db) {
                        Ok(_) => found.stores.push(CookieStore {
                            label: format!("{browser} / {profile}"),
                            db,
                            schema,
                        }),
                        Err(e) => blocked |= denied(&e),
                    }
                }
            }
        }

        if blocked {
            // Other apps create empty folders for browsers you don't have, and
            // we can't look inside to tell — so say when the app isn't here.
            found.blocked.push(if app_installed(app) {
                browser.to_string()
            } else {
                format!("{browser} (leftover folder, app not installed)")
            });
        }
    }

    found
}

// Normalise a raw expiry value from a cookie DB to unix seconds (0 = session).
fn expiry_to_unix(raw: i64, schema: CookieSchema) -> i64 {
    match schema {
        // Chromium stores microseconds since 1601-01-01.
        CookieSchema::Chromium if raw != 0 => raw / 1_000_000 - 11_644_473_600,
        // Firefox already stores unix seconds.
        CookieSchema::Firefox => raw,
        _ => 0,
    }
}

#[tauri::command]
async fn get_cookie_metadata() -> Result<CookieSummary, String> {
    let now = now_unix();
    let mut total = 0usize;
    let mut stores: Vec<String> = Vec::new();
    let mut sample: Vec<CookieRecord> = Vec::new();
    let found = discover_cookie_stores();
    let mut blocked = found.blocked;

    for store in found.stores {
        // METADATA ONLY — domain, name, expiry. The `value` / `encrypted_value`
        // columns are never named in any query here, by design.
        let (count_q, sample_q) = match store.schema {
            CookieSchema::Chromium => (
                "SELECT count(*) AS n FROM cookies",
                "SELECT host_key AS domain, name, expires_utc AS exp \
                 FROM cookies ORDER BY expires_utc DESC LIMIT 4",
            ),
            CookieSchema::Firefox => (
                "SELECT count(*) AS n FROM moz_cookies",
                "SELECT host AS domain, name, expiry AS exp \
                 FROM moz_cookies ORDER BY expiry DESC LIMIT 4",
            ),
        };

        let count = match sqlite_query_json(&store.db, count_q) {
            Ok(v) => count_from(&v),
            Err(_) => {
                // It's there but unreadable: say so instead of skipping it.
                blocked.push(format!("{} (couldn't be read)", store.label));
                continue;
            }
        };
        if count == 0 {
            continue;
        }
        total += count;
        let noun = if count == 1 { "cookie" } else { "cookies" };
        stores.push(format!("{} — {count} {noun}", store.label));

        let browser = store.label.split(" / ").next().unwrap_or("?").to_string();
        let rows = sqlite_query_json(&store.db, sample_q)
            .unwrap_or_else(|_| serde_json::Value::Array(Vec::new()));
        for row in rows.as_array().into_iter().flatten() {
            let raw = row.get("exp").and_then(|v| v.as_i64()).unwrap_or(0);
            sample.push(CookieRecord {
                browser: browser.clone(),
                domain: str_field(row, "domain"),
                name: str_field(row, "name"),
                expires: expiry_label(expiry_to_unix(raw, store.schema), now),
            });
        }
    }

    sample.truncate(10);
    Ok(CookieSummary {
        total,
        stores,
        sample,
        blocked,
        looked_for: COOKIE_BROWSERS.iter().map(|b| b.0).collect(),
    })
}

// ---- Local AI models --------------------------------------------------
//
// Local LLM runtimes (Ollama, LM Studio, llama.cpp, Jan, GPT4All) each run
// an HTTP server on a well-known localhost port with NO authentication — any
// process running as you can list the models you've pulled and send them
// prompts. Some also bind every network interface, so other devices on your
// Wi-Fi can reach them too. This probes those ports (read-only "list models"
// / "what's loaded" endpoints — never a prompt) and, on macOS, notes whether
// the OS's own on-device model framework is present.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AiModel {
    name: String,
    size_gb: Option<f64>,
    detail: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AiServer {
    name: String,
    address: String,
    lan_reachable: bool,
    installed_count: usize,
    installed_sample: Vec<AiModel>,
    loaded: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalAiSummary {
    servers: Vec<AiServer>,
    runner_processes: Vec<String>,
    os_model: Option<String>,
}

// A minimal HTTP/1.1 GET over a raw TCP socket — no HTTP crate. Returns the
// response body on a 2xx status, else None. Short timeouts so a refused port
// or a non-HTTP service on that port doesn't stall the scan.
fn http_get(host: &str, port: u16, path: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;

    let sock = format!("{host}:{port}").to_socket_addrs().ok()?.next()?;
    let mut stream = TcpStream::connect_timeout(&sock, Duration::from_millis(150)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(1200)))
        .ok()?;
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));

    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).ok()?;

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).ok()?;
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text.split_once("\r\n\r\n")?;

    // status line: "HTTP/1.1 200 OK" — want a 2xx
    if !head
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .starts_with('2')
    {
        return None;
    }

    let trimmed = body.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        Some(trimmed.to_string())
    } else {
        // Looks chunked (`<hex-len>\r\n<json>\r\n0\r\n\r\n`) — for these small
        // single-chunk responses, dropping the size line and the trailing `0`
        // line is enough.
        Some(
            body.split("\r\n")
                .skip(1)
                .take_while(|line| *line != "0")
                .collect::<String>(),
        )
    }
}

// Ollama's `/api/tags` shape: { "models": [ { "name", "size": <bytes>,
// "details": { "family", "parameter_size", "quantization_level" } } ] }
fn parse_ollama_tags(json: &serde_json::Value) -> Option<Vec<AiModel>> {
    let arr = json.get("models")?.as_array()?;
    Some(
        arr.iter()
            .map(|m| {
                let detail = m.get("details").map(|d| {
                    ["family", "parameter_size", "quantization_level"]
                        .iter()
                        .filter_map(|k| d.get(*k).and_then(|v| v.as_str()))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ")
                });
                AiModel {
                    name: m
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?")
                        .to_string(),
                    size_gb: m.get("size").and_then(|v| v.as_f64()).map(|b| b / 1e9),
                    detail: detail.filter(|s| !s.is_empty()),
                }
            })
            .collect(),
    )
}

// OpenAI-compatible `/v1/models`: { "data": [ { "id": "..." } ] }
fn parse_openai_models(json: &serde_json::Value) -> Option<Vec<AiModel>> {
    let arr = json.get("data")?.as_array()?;
    Some(
        arr.iter()
            .filter_map(|m| m.get("id").and_then(|v| v.as_str()))
            .map(|id| AiModel {
                name: id.to_string(),
                size_gb: None,
                detail: None,
            })
            .collect(),
    )
}

#[tauri::command]
async fn get_local_ai() -> Result<LocalAiSummary, String> {
    let lan_ip = local_ip_address::local_ip().map(|ip| ip.to_string()).ok();

    // (display name, port, is OpenAI-style /v1/models)
    let candidates = [
        ("Ollama", 11434u16, false),
        ("LM Studio", 1234, true),
        ("llama.cpp server", 8080, true),
        ("Jan", 1337, true),
        ("GPT4All", 4891, true),
    ];

    let mut servers = Vec::new();
    for (name, port, openai) in candidates {
        let path = if openai { "/v1/models" } else { "/api/tags" };
        let Some(body) = http_get("127.0.0.1", port, path) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) else {
            continue;
        };

        // Wrong shape => something other than the expected server is on this port.
        let Some(mut installed) = (if openai {
            parse_openai_models(&json)
        } else {
            parse_ollama_tags(&json)
        }) else {
            continue;
        };

        // Currently loaded in memory (Ollama exposes /api/ps).
        let mut loaded = Vec::new();
        if !openai {
            if let Some(ps) = http_get("127.0.0.1", port, "/api/ps") {
                if let Ok(j) = serde_json::from_str::<serde_json::Value>(&ps) {
                    if let Some(arr) = j.get("models").and_then(|v| v.as_array()) {
                        loaded = arr
                            .iter()
                            .filter_map(|m| m.get("name").and_then(|v| v.as_str()))
                            .map(String::from)
                            .collect();
                    }
                }
            }
        }

        // LAN exposure: does the same endpoint answer on the machine's LAN IP?
        let lan_reachable = lan_ip
            .as_deref()
            .map(|ip| http_get(ip, port, path).is_some())
            .unwrap_or(false);

        let installed_count = installed.len();
        installed.truncate(8);
        servers.push(AiServer {
            name: name.to_string(),
            address: format!("127.0.0.1:{port}"),
            lan_reachable,
            installed_count,
            installed_sample: installed,
            loaded,
        });
    }

    // Running processes whose name looks like an LLM runtime.
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();
    let needles = [
        "ollama",
        "llama-server",
        "llama.cpp",
        "lm-studio",
        "lm studio",
        "mlx_lm",
        "vllm",
        "koboldcpp",
        "gpt4all",
        "text-generation",
    ];
    let mut runner_processes: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .filter(|n| needles.iter().any(|k| n.contains(k)))
        .collect();
    runner_processes.sort();
    runner_processes.dedup();
    runner_processes.truncate(8);

    let os_model = os_on_device_model();

    Ok(LocalAiSummary {
        servers,
        runner_processes,
        os_model,
    })
}

#[cfg(target_os = "macos")]
fn os_on_device_model() -> Option<String> {
    std::path::Path::new("/System/Library/Frameworks/FoundationModels.framework")
        .exists()
        .then(|| "Apple Foundation Models (on-device) framework present".to_string())
}

#[cfg(not(target_os = "macos"))]
fn os_on_device_model() -> Option<String> {
    None
}

// ---- AI clients that phone home --------------------------------------
//
// The counterpart to the local-model probe above: apps that run NO model
// locally, they just ship your prompts (and often your open files or
// selection) over the network to a vendor's servers. Detected by their
// presence on disk — an installed .app, a CLI on PATH, a marker dir, or an
// editor extension folder — plus whether the app is currently running.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AiClient {
    name: String,
    vendor: String,
    kind: String, // "app" | "CLI" | "editor extension"
    running: bool,
}

// Is `exe` an executable file in any directory on $PATH?
fn on_path(exe: &str) -> bool {
    std::env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .any(|dir| std::path::Path::new(dir).join(exe).is_file())
}

#[tauri::command]
async fn get_ai_clients() -> Vec<AiClient> {
    let home = std::env::var("HOME").unwrap_or_default();
    let app_dirs = ["/Applications".to_string(), format!("{home}/Applications")];

    let app_installed = |file: &str| {
        app_dirs
            .iter()
            .any(|d| std::path::Path::new(d).join(file).exists())
    };

    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();
    let procs: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect();
    let running = |needle: &str| procs.iter().any(|n| n.contains(needle));

    let mut clients = Vec::new();

    // Desktop apps: (name, vendor, .app filename, running-process needle)
    let apps = [
        ("Claude Desktop", "Anthropic", "Claude.app", "claude"),
        ("ChatGPT", "OpenAI", "ChatGPT.app", "chatgpt"),
        ("Cursor", "Anysphere (routes to OpenAI / Anthropic)", "Cursor.app", "cursor"),
        ("Perplexity", "Perplexity", "Perplexity.app", "perplexity"),
        ("Windsurf", "Codeium", "Windsurf.app", "windsurf"),
        ("Raycast", "Raycast (AI features route to OpenAI / Anthropic)", "Raycast.app", "raycast"),
    ];
    for (name, vendor, file, needle) in apps {
        if app_installed(file) {
            clients.push(AiClient {
                name: name.to_string(),
                vendor: vendor.to_string(),
                kind: "app".to_string(),
                running: running(needle),
            });
        }
    }

    // CLI tools: (name, vendor, detected-if any of these paths exist, PATH exe)
    let clis: [(&str, &str, &[&str], &str); 3] = [
        ("Claude Code", "Anthropic", &[".claude", ".claude.json"], "claude"),
        ("Aider", "routes to OpenAI / Anthropic", &[".aider.conf.yml"], "aider"),
        ("Codeium CLI", "Codeium", &[".codeium"], "codeium"),
    ];
    for (name, vendor, markers, exe) in clis {
        let found = markers
            .iter()
            .any(|m| std::path::Path::new(&home).join(m).exists())
            || on_path(exe);
        if found {
            clients.push(AiClient {
                name: name.to_string(),
                vendor: vendor.to_string(),
                kind: "CLI".to_string(),
                running: running(exe),
            });
        }
    }

    // Editor extensions: scan VS Code / Cursor extension dirs for known IDs.
    let ext_dirs = [
        format!("{home}/.vscode/extensions"),
        format!("{home}/.vscode-insiders/extensions"),
        format!("{home}/.cursor/extensions"),
    ];
    let ext_ids = [
        ("GitHub Copilot", "GitHub / OpenAI", "github.copilot"),
        ("Continue", "routes to your chosen provider", "continue.continue"),
        ("Sourcegraph Cody", "Sourcegraph / Anthropic", "sourcegraph.cody-ai"),
        ("Codeium", "Codeium", "codeium.codeium"),
        ("Tabnine", "Tabnine", "tabnine.tabnine-vscode"),
        ("Supermaven", "Supermaven", "supermaven.supermaven"),
    ];
    let mut seen_ext = std::collections::HashSet::new();
    for dir in &ext_dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_lowercase();
            for (name, vendor, id) in ext_ids {
                if fname.starts_with(id) && seen_ext.insert(id) {
                    clients.push(AiClient {
                        name: name.to_string(),
                        vendor: vendor.to_string(),
                        kind: "editor extension".to_string(),
                        running: false,
                    });
                }
            }
        }
    }

    clients
}

// ---- VPN & proxy reality-check --------------------------------------
//
// A VPN hides your IP and traffic from websites and your ISP. It does NOT
// stop local apps reading your real device identity, local IP, fonts,
// cookies (all elsewhere on this page, tunnel up or not), fingerprinting,
// or the VPN provider itself seeing your traffic. This reports what's
// actually tunnelled right now; the rest of the page shows what it didn't
// touch. macOS-shaped (scutil / route / ifconfig) — returns empty
// elsewhere.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VpnProxyStatus {
    vpn_active: bool,
    vpn_detail: String,
    tunnel_interfaces: Vec<String>,
    vpn_apps: Vec<String>,
    proxy: String,
    dns_servers: Vec<String>,
    dns_via_tunnel: bool,
}

fn run_cmd(cmd: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(cmd).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn is_tunnel_iface(name: &str) -> bool {
    ["utun", "ppp", "ipsec", "tun", "tap", "wg"]
        .iter()
        .any(|p| name.starts_with(p))
}

// "<dictionary> { HTTPEnable : 1  HTTPProxy : 10.0.0.1  HTTPPort : 8080 }"
fn parse_scutil_proxy(s: &str) -> String {
    let val = |key: &str| {
        s.lines().find_map(|l| {
            let (k, v) = l.split_once(" : ")?;
            (k.trim() == key).then(|| v.trim().to_string())
        })
    };
    let on = |key: &str| val(key).as_deref() == Some("1");

    if on("ProxyAutoConfigEnable") {
        return match val("ProxyAutoConfigURLString") {
            Some(url) => format!("auto-config (PAC): {url}"),
            None => "auto-config (PAC) enabled".to_string(),
        };
    }
    let mut parts = Vec::new();
    for (flag, host, port, label) in [
        ("HTTPEnable", "HTTPProxy", "HTTPPort", "HTTP"),
        ("HTTPSEnable", "HTTPSProxy", "HTTPSPort", "HTTPS"),
        ("SOCKSEnable", "SOCKSProxy", "SOCKSPort", "SOCKS"),
    ] {
        if on(flag) {
            parts.push(format!(
                "{label} {}:{}",
                val(host).unwrap_or_default(),
                val(port).unwrap_or_default()
            ));
        }
    }
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(", ")
    }
}

// From `scutil --dns`, the primary resolver's nameservers + its interface.
fn parse_scutil_dns(s: &str) -> (Vec<String>, bool) {
    let mut servers = Vec::new();
    let mut iface = String::new();
    let mut in_first = false;
    for line in s.lines() {
        let t = line.trim();
        if t.starts_with("resolver #1") {
            in_first = true;
            continue;
        }
        if in_first && t.starts_with("resolver #") {
            break; // reached resolver #2
        }
        if !in_first {
            continue;
        }
        if let Some((k, v)) = t.split_once(" : ") {
            if k.trim().starts_with("nameserver") {
                servers.push(v.trim().to_string());
            } else if k.trim() == "if_index" {
                // "22 (utun4)" -> "utun4"
                if let Some(name) = v.split('(').nth(1) {
                    iface = name.trim_end_matches(')').to_string();
                }
            }
        }
    }
    let via_tunnel = is_tunnel_iface(&iface);
    let labelled = servers
        .into_iter()
        .map(|dns| {
            if iface.is_empty() {
                dns
            } else {
                format!("{dns} (via {iface})")
            }
        })
        .collect();
    (labelled, via_tunnel)
}

#[tauri::command]
async fn get_vpn_proxy() -> VpnProxyStatus {
    // Which interface carries the default route?
    let default_iface = run_cmd("route", &["-n", "get", "default"])
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.trim().strip_prefix("interface: ").map(str::to_string))
        })
        .unwrap_or_default();
    let route_tunnelled = is_tunnel_iface(&default_iface);

    // A macOS "network connection service" of type VPN that is Connected.
    let nc_name = run_cmd("scutil", &["--nc", "list"]).and_then(|s| {
        s.lines()
            .find(|l| l.contains("(Connected)") && l.contains("VPN"))
            .and_then(|l| {
                let rest = &l[l.find('"')? + 1..];
                Some(rest[..rest.find('"')?].to_string())
            })
    });

    // Tunnel interfaces carrying an IPv4 address (macOS's own utun0-2
    // normally carry none, so an inet-bearing tunnel is very likely a VPN).
    let mut tunnel_interfaces = Vec::new();
    if let Some(ifc) = run_cmd("ifconfig", &[]) {
        let mut current = String::new();
        for line in ifc.lines() {
            if !line.starts_with(char::is_whitespace) {
                current = line.split(':').next().unwrap_or("").to_string();
            } else if line.trim_start().starts_with("inet ") && is_tunnel_iface(&current) {
                let ip = line.trim_start().split_whitespace().nth(1).unwrap_or("");
                tunnel_interfaces.push(format!("{current} ({ip})"));
            }
        }
    }

    // VPN client processes.
    let vpn_needles = [
        "nordvpn",
        "nordlynx",
        "openvpn",
        "wireguard",
        "tunnelblick",
        "mullvad",
        "protonvpn",
        "expressvpn",
        "surfshark",
        "warp",
        "tailscale",
        "globalprotect",
        "anyconnect",
        "viscosity",
    ];
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();
    let mut vpn_apps: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().into_owned())
        .filter(|n| {
            let l = n.to_lowercase();
            vpn_needles.iter().any(|k| l.contains(k))
        })
        .collect();
    vpn_apps.sort();
    vpn_apps.dedup();
    vpn_apps.truncate(6);

    let proxy = run_cmd("scutil", &["--proxy"])
        .map(|s| parse_scutil_proxy(&s))
        .unwrap_or_else(|| "unknown".to_string());

    let (dns_servers, dns_via_tunnel) = run_cmd("scutil", &["--dns"])
        .map(|s| parse_scutil_dns(&s))
        .unwrap_or_default();

    let vpn_active = route_tunnelled
        || nc_name.is_some()
        || (!tunnel_interfaces.is_empty() && !vpn_apps.is_empty());

    let vpn_detail = if vpn_active {
        let who = nc_name
            .clone()
            .or_else(|| vpn_apps.first().cloned())
            .unwrap_or_else(|| "a VPN".to_string());
        if route_tunnelled {
            format!("{who} — all traffic routed through {default_iface}")
        } else {
            format!("{who} — tunnel up, but the default route isn't through it (split tunnelling?)")
        }
    } else {
        "no VPN interface or connected VPN service found".to_string()
    };

    VpnProxyStatus {
        vpn_active,
        vpn_detail,
        tunnel_interfaces,
        vpn_apps,
        proxy,
        dns_servers,
        dns_via_tunnel,
    }
}

// ---- Remote access + cloud sync + telemetry -------------------------
//
// Two "what else can see this machine / what leaves it" signals. Both are
// detection-plus-context: Narada can tell you a Citrix client or a
// OneDrive folder is here and active, but not the remote server's exact
// redirection policy or what a cloud provider does with your files — that
// is their documentation, not a runtime fact.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DetectedApp {
    name: String,
    detail: String,
    running: bool,
}

fn app_installed(file: &str) -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    ["/Applications".to_string(), format!("{home}/Applications")]
        .iter()
        .any(|d| std::path::Path::new(d).join(file).exists())
}

fn process_running(procs: &[String], needle: &str) -> bool {
    procs.iter().any(|n| n.contains(needle))
}

fn lowercased_process_names() -> Vec<String> {
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

#[tauri::command]
async fn get_remote_access() -> Vec<DetectedApp> {
    let procs = lowercased_process_names();
    // (name, .app filename, running-process needle, what it is)
    let apps = [
        ("Citrix Workspace", "Citrix Workspace.app", "citrix", "remote-desktop client"),
        ("Microsoft Remote Desktop", "Microsoft Remote Desktop.app", "remote desktop", "remote-desktop client"),
        ("Parallels Desktop", "Parallels Desktop.app", "prl_client", "virtual machine"),
        ("VMware Fusion", "VMware Fusion.app", "vmware", "virtual machine"),
        ("UTM", "UTM.app", "utm", "virtual machine"),
        ("TeamViewer", "TeamViewer.app", "teamviewer", "remote-control client/host"),
        ("AnyDesk", "AnyDesk.app", "anydesk", "remote-control client/host"),
        ("RustDesk", "RustDesk.app", "rustdesk", "remote-control client/host"),
        ("Jump Desktop", "Jump Desktop.app", "jump desktop", "remote-desktop client"),
        ("Splashtop", "Splashtop Business.app", "splashtop", "remote-desktop client"),
        ("Screens", "Screens 5.app", "screens", "remote-desktop client"),
    ];
    let mut found: Vec<DetectedApp> = apps
        .iter()
        .filter(|(_, file, _, _)| app_installed(file))
        .map(|(name, _, needle, kind)| DetectedApp {
            name: name.to_string(),
            detail: kind.to_string(),
            running: process_running(&procs, needle),
        })
        .collect();

    // macOS built-in Screen Sharing / Remote Management host.
    if process_running(&procs, "screensharingd") || process_running(&procs, "ardagent") {
        found.push(DetectedApp {
            name: "macOS Screen Sharing".to_string(),
            detail: "screen-sharing host — others can view/control this Mac".to_string(),
            running: true,
        });
    }

    // Chrome Remote Desktop leaves a host dir even when not running.
    let home = std::env::var("HOME").unwrap_or_default();
    if std::path::Path::new(&home)
        .join("Library/Application Support/Google/Chrome Remote Desktop")
        .exists()
    {
        found.push(DetectedApp {
            name: "Chrome Remote Desktop".to_string(),
            detail: "remote-desktop host (Google)".to_string(),
            running: process_running(&procs, "remoting_host"),
        });
    }

    found
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CloudSyncStatus {
    clients: Vec<DetectedApp>,
    apple_analytics: Option<bool>,
    apple_dev_analytics: Option<bool>,
}

#[tauri::command]
async fn get_cloud_sync() -> CloudSyncStatus {
    let home = std::env::var("HOME").unwrap_or_default();
    let procs = lowercased_process_names();
    let mut clients = Vec::new();

    // The modern location for third-party sync folders.
    let cloud_storage = format!("{home}/Library/CloudStorage");
    let cs_entries: Vec<String> = std::fs::read_dir(&cloud_storage)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let cs_match = |prefix: &str| cs_entries.iter().find(|e| e.starts_with(prefix)).cloned();

    // (name, vendor, CloudStorage prefix, legacy home folder, process needle)
    let providers = [
        ("Dropbox", "Dropbox", "Dropbox", "Dropbox", "dropbox"),
        ("Google Drive", "Google", "GoogleDrive-", "Google Drive", "google drive"),
        ("OneDrive", "Microsoft", "OneDrive-", "OneDrive", "onedrive"),
        ("Box", "Box", "Box-", "Box", "box"),
        ("Proton Drive", "Proton", "ProtonDrive-", "Proton Drive", "proton"),
    ];
    for (name, vendor, prefix, legacy, needle) in providers {
        let path = cs_match(prefix)
            .map(|e| format!("{cloud_storage}/{e}"))
            .or_else(|| {
                let p = format!("{home}/{legacy}");
                std::path::Path::new(&p).exists().then_some(p)
            });
        if let Some(path) = path {
            clients.push(DetectedApp {
                name: name.to_string(),
                detail: format!("syncs to {vendor} · {path}"),
                running: process_running(&procs, needle),
            });
        }
    }

    // iCloud Drive is built in — its mobile-documents dir existing means it's on.
    if std::path::Path::new(&home)
        .join("Library/Mobile Documents/com~apple~CloudDocs")
        .exists()
    {
        clients.push(DetectedApp {
            name: "iCloud Drive".to_string(),
            detail: "syncs to Apple".to_string(),
            running: true,
        });
    }

    // "Share Mac Analytics with Apple" / "Share with App Developers".
    let read_flag = |key: &str| {
        run_cmd(
            "defaults",
            &[
                "read",
                "/Library/Application Support/CrashReporter/DiagnosticMessagesHistory",
                key,
            ],
        )
        .map(|s| s.trim() == "1")
    };

    CloudSyncStatus {
        clients,
        apple_analytics: read_flag("AutoSubmit"),
        apple_dev_analytics: read_flag("ThirdPartyDataSubmit"),
    }
}

// ---- Managed & monitored (corporate device controls) ---------------
//
// On a company-owned Mac, IT usually runs some mix of: an MDM enrolment
// (pushes settings, can wipe/lock), an EDR agent (CrowdStrike, SentinelOne,
// Defender — watches process/file/network activity at the kernel level via a
// system extension), a network proxy with TLS inspection (Zscaler, Netskope
// — can read the contents of your HTTPS traffic), and DLP tooling. This
// signal reports which of those are present and, for the system extensions,
// which vendors hold kernel-level observation rights. It reports presence
// and class only — not what any tool is currently capturing, and it does
// not help disable anything. All read-only, no admin. macOS-shaped.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SysExt {
    vendor: String,
    bundle_id: String,
    category: String, // "endpoint security" | "network" | "driver" | ...
    active: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManagedStatus {
    mdm_enrolled: bool,
    mdm_detail: String,
    managed_pref_domains: usize,
    system_extensions: Vec<SysExt>,
    agents: Vec<DetectedApp>,
    ssl_inspection_vendor: Option<String>,
}

fn friendly_vendor(bundle_id: &str) -> Option<&'static str> {
    let map = [
        ("com.crowdstrike", "CrowdStrike"),
        ("com.sentinelone", "SentinelOne"),
        ("com.tanium", "Tanium"),
        ("com.microsoft.wdav", "Microsoft Defender"),
        ("com.vmware.carbonblack", "Carbon Black"),
        ("com.paloaltonetworks", "Palo Alto"),
        ("com.cisco", "Cisco"),
        ("com.zscaler", "Zscaler"),
        ("com.netskope", "Netskope"),
        ("com.jamf", "Jamf"),
        ("com.code42", "Code42"),
        ("com.trellix", "Trellix"),
        ("com.mcafee", "McAfee"),
    ];
    map.iter()
        .find(|(prefix, _)| bundle_id.starts_with(prefix))
        .map(|(_, name)| *name)
}

// Parse `systemextensionsctl list`: sections headed
// `--- com.apple.system_extension.<category>`, then tab-separated rows
// `<enabled> <active> <teamID> <bundleID (version)> <name> [state]`.
fn parse_system_extensions(out: &str) -> Vec<SysExt> {
    let mut result = Vec::new();
    let mut category = String::from("other");
    for line in out.lines() {
        if let Some(rest) = line.trim().strip_prefix("--- com.apple.system_extension.") {
            category = match rest.trim() {
                "endpoint_security" => "endpoint security".to_string(),
                "network_extension" => "network".to_string(),
                "driver_extension" => "driver".to_string(),
                other => other.replace('_', " "),
            };
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() >= 4 && matches!(cols[0].trim(), "*" | "-") {
            let bundle_ver = cols[3].trim();
            let bundle_id = bundle_ver
                .split(" (")
                .next()
                .unwrap_or(bundle_ver)
                .to_string();
            result.push(SysExt {
                vendor: friendly_vendor(&bundle_id)
                    .map(String::from)
                    .unwrap_or_else(|| format!("team {}", cols[2].trim())),
                bundle_id,
                category: category.clone(),
                active: cols[1].trim() == "*",
            });
        }
    }
    result
}

#[tauri::command]
async fn get_managed_monitored() -> ManagedStatus {
    let procs = lowercased_process_names();

    // --- MDM enrolment ---
    let prof = run_cmd("profiles", &["status", "-type", "enrollment"]).unwrap_or_default();
    let mdm_enrolled = prof.contains("MDM enrollment: Yes");
    let mdm_detail = if !mdm_enrolled {
        "not MDM-enrolled".to_string()
    } else {
        let mut d = if prof.contains("Enrolled via DEP: Yes") {
            "enrolled via Automated Device Enrollment — your employer set this Mac up".to_string()
        } else {
            "MDM-enrolled".to_string()
        };
        if prof.contains("(User Approved)") {
            d.push_str(" · user-approved");
        }
        d
    };

    // --- managed preference domains pushed by MDM ---
    let user = std::env::var("USER").unwrap_or_default();
    let managed_pref_domains = std::fs::read_dir(format!("/Library/Managed Preferences/{user}"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "plist"))
                .count()
        })
        .unwrap_or(0);

    // --- system extensions (kernel-level observation rights) ---
    let system_extensions = run_cmd("systemextensionsctl", &["list"])
        .map(|s| parse_system_extensions(&s))
        .unwrap_or_default();

    // --- known agents by process name or on-disk footprint ---
    // (name, class, process needles, path markers)
    let catalog: &[(&str, &str, &[&str], &[&str])] = &[
        ("CrowdStrike Falcon", "EDR", &["falcond", "falcon"], &["/Applications/Falcon.app", "/Library/CS"]),
        ("SentinelOne", "EDR", &["sentinelagent", "sentineld"], &["/Library/Sentinel", "/Applications/SentinelOne Extensions.app"]),
        ("Tanium Client", "endpoint management & live query", &["taniumclient"], &["/Library/Tanium"]),
        ("Microsoft Defender for Endpoint", "EDR", &["wdavdaemon"], &["/Applications/Microsoft Defender.app"]),
        ("VMware Carbon Black", "EDR", &["cbosxsensorservice", "repmgr"], &["/Applications/Confer.app", "/var/lib/cb"]),
        ("Palo Alto Cortex XDR", "EDR", &["cortex-xdr", "traps"], &["/Library/Application Support/PaloAltoNetworks/Traps"]),
        ("Cisco Secure Endpoint", "EDR", &["ampdaemon"], &["/opt/cisco/amp"]),
        ("Trellix / McAfee", "AV & DLP", &["masvc"], &["/Library/McAfee"]),
        ("Zscaler", "network proxy · can inspect HTTPS", &["zscaler"], &["/Applications/Zscaler/Zscaler.app", "/Library/Application Support/Zscaler"]),
        ("Netskope", "network proxy & DLP · can inspect HTTPS", &["stagentsvc", "netskope"], &["/Library/Application Support/Netskope", "/Applications/Netskope Client.app"]),
        ("Cisco Umbrella", "DNS filtering", &["acumbrellaagent", "umbrella"], &["/opt/cisco/anyconnect/bin"]),
        ("Palo Alto GlobalProtect", "VPN & filtering", &["pangps", "pangpa"], &["/Applications/GlobalProtect.app"]),
        ("Code42 / CrashPlan", "DLP · file activity monitoring", &["code42", "crashplan"], &["/Applications/Code42.app", "/Library/Application Support/CrashPlan"]),
        ("Digital Guardian", "DLP", &["dgagent"], &["/Library/Digital Guardian"]),
        ("Jamf", "MDM agent", &["jamf"], &["/usr/local/jamf", "/Library/Application Support/JAMF"]),
        ("Kandji", "MDM agent", &["kandji"], &["/Library/Kandji", "/Applications/Kandji Self Service.app"]),
    ];
    let mut agents = Vec::new();
    for (name, class, needles, markers) in catalog {
        let running = needles.iter().any(|n| process_running(&procs, n));
        let on_disk = markers.iter().any(|m| std::path::Path::new(m).exists());
        if running || on_disk {
            agents.push(DetectedApp {
                name: name.to_string(),
                detail: if running {
                    class.to_string()
                } else {
                    format!("{class} · installed, not running")
                },
                running,
            });
        }
    }

    // --- a known SSL-inspection root CA in the System keychain ---
    let ssl_inspection_vendor = [
        "Zscaler",
        "Netskope",
        "Palo Alto",
        "Forcepoint",
        "Blue Coat",
        "McAfee Web Gateway",
        "Cisco Umbrella",
    ]
    .iter()
    .find(|v| {
        run_cmd(
            "security",
            &[
                "find-certificate",
                "-a",
                "-c",
                v,
                "/Library/Keychains/System.keychain",
            ],
        )
        .is_some_and(|s| s.contains("keychain:"))
    })
    .map(|v| v.to_string());

    ManagedStatus {
        mdm_enrolled,
        mdm_detail,
        managed_pref_domains,
        system_extensions,
        agents,
        ssl_inspection_vendor,
    }
}

// ---- App Access Inspector (macOS) ----------------------------------
//
// Pick an installed app; see what data it can reach. Two layers:
//   • DECLARED — the `NS*UsageDescription` strings + security entitlements
//     in the app's bundle. Always readable (every .app is world-readable).
//     This is what the app is *built* to ask for.
//   • GRANTED — the actual entries in macOS's TCC database for that app.
//     Only readable if Narada itself holds Full Disk Access (TCC.db is
//     TCC-protected) — which is why the Full Disk Access toggle above
//     unlocks this.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeclaredAccess {
    kind: String,
    reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppAccessReport {
    name: String,
    bundle_id: String,
    version: String,
    sandboxed: bool,
    declared: Vec<DeclaredAccess>,
    entitlements: Vec<String>,
    tcc_readable: bool,
    tcc_grants: Vec<String>,
}

fn app_search_dirs() -> Vec<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    vec![
        "/Applications".to_string(),
        "/System/Applications".to_string(),
        format!("{home}/Applications"),
    ]
}

#[tauri::command]
async fn get_installed_apps() -> Vec<String> {
    let mut names = Vec::new();
    for dir in app_search_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let n = entry.file_name().to_string_lossy().into_owned();
            if let Some(stem) = n.strip_suffix(".app") {
                names.push(stem.to_string());
            }
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

// `NSCameraUsageDescription` -> "Camera"
fn usage_key_to_kind(key: &str) -> Option<&'static str> {
    Some(match key {
        "NSCameraUsageDescription" => "Camera",
        "NSMicrophoneUsageDescription" | "NSAudioCaptureUsageDescription" => "Microphone / audio",
        "NSAppleEventsUsageDescription" => "Control other apps (Automation)",
        "NSContactsUsageDescription" => "Contacts",
        "NSCalendarsUsageDescription" => "Calendars",
        "NSRemindersUsageDescription" => "Reminders",
        "NSPhotoLibraryUsageDescription" | "NSPhotoLibraryAddUsageDescription" => "Photos",
        "NSAppleMusicUsageDescription" => "Media library",
        "NSLocationWhenInUseUsageDescription"
        | "NSLocationAlwaysUsageDescription"
        | "NSLocationAlwaysAndWhenInUseUsageDescription" => "Location",
        "NSLocalNetworkUsageDescription" => "Local network",
        "NSBluetoothAlwaysUsageDescription" | "NSBluetoothPeripheralUsageDescription" => "Bluetooth",
        "NSSpeechRecognitionUsageDescription" => "Speech recognition",
        "NSMotionUsageDescription" => "Motion & fitness",
        "NSDesktopFolderUsageDescription" => "Desktop folder",
        "NSDocumentsFolderUsageDescription" => "Documents folder",
        "NSDownloadsFolderUsageDescription" => "Downloads folder",
        "NSNetworkVolumesUsageDescription" => "Network volumes",
        "NSRemovableVolumesUsageDescription" => "Removable volumes",
        "NSSystemAdministrationUsageDescription" => "System administration",
        "NSHealthShareUsageDescription" | "NSHealthUpdateUsageDescription" => "Health data",
        _ => return None,
    })
}

fn entitlement_to_friendly(key: &str) -> Option<&'static str> {
    Some(match key {
        "com.apple.security.network.client" => "Outbound network",
        "com.apple.security.network.server" => "Listens for inbound connections",
        "com.apple.security.device.camera" => "Camera (entitled)",
        "com.apple.security.device.audio-input" | "com.apple.security.device.microphone" => {
            "Microphone (entitled)"
        }
        "com.apple.security.automation.apple-events" => "Automate other apps",
        "com.apple.security.personal-information.location" => "Location (entitled)",
        "com.apple.security.personal-information.addressbook" => "Contacts (entitled)",
        "com.apple.security.personal-information.calendars" => "Calendars (entitled)",
        "com.apple.security.personal-information.photos-library" => "Photos (entitled)",
        "com.apple.security.files.user-selected.read-write" => "Files you pick",
        "com.apple.security.files.downloads.read-write" => "Downloads folder",
        "com.apple.security.files.all" => "All files (unsandboxed file access)",
        "com.apple.security.cs.allow-jit"
        | "com.apple.security.cs.allow-unsigned-executable-memory" => {
            "Runs dynamically-generated code"
        }
        "com.apple.security.cs.disable-library-validation" => "Loads unsigned libraries",
        "com.apple.security.get-task-allow" => "Debuggable (task port exposed)",
        "com.apple.security.device.usb" => "USB devices",
        _ => return None,
    })
}

fn tcc_service_to_friendly(service: &str) -> String {
    match service {
        "kTCCServiceCamera" => "Camera",
        "kTCCServiceMicrophone" => "Microphone",
        "kTCCServiceScreenCapture" => "Screen Recording",
        "kTCCServiceAccessibility" => "Accessibility",
        "kTCCServiceListenEvent" => "Input Monitoring",
        "kTCCServiceSystemPolicyAllFiles" => "Full Disk Access",
        "kTCCServiceAppleEvents" => "Automation (control other apps)",
        "kTCCServiceAddressBook" => "Contacts",
        "kTCCServiceCalendar" => "Calendars",
        "kTCCServiceReminders" => "Reminders",
        "kTCCServicePhotos" => "Photos",
        "kTCCServiceMediaLibrary" => "Media library",
        "kTCCServiceSystemPolicyDesktopFolder" => "Desktop folder",
        "kTCCServiceSystemPolicyDocumentsFolder" => "Documents folder",
        "kTCCServiceSystemPolicyDownloadsFolder" => "Downloads folder",
        "kTCCServiceSystemPolicyNetworkVolumes" => "Network volumes",
        "kTCCServiceSystemPolicyRemovableVolumes" => "Removable volumes",
        "kTCCServiceLocation" => "Location",
        "kTCCServicePostEvent" => "Send synthetic keystrokes/clicks",
        other => return other.trim_start_matches("kTCCService").to_string(),
    }
    .to_string()
}

fn tcc_auth_to_word(auth: i64) -> &'static str {
    match auth {
        0 => "denied",
        2 => "allowed",
        3 => "limited",
        _ => "set",
    }
}

fn plist_to_json(path: &std::path::Path) -> Option<serde_json::Value> {
    let out = std::process::Command::new("plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(path)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| serde_json::from_slice(&out.stdout).ok())
        .flatten()
}

// `codesign -d --entitlements - --xml <app>` prints an XML plist; pipe it
// through `plutil` to get JSON.
fn entitlements_json(app: &std::path::Path) -> Option<serde_json::Value> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let cs = Command::new("codesign")
        .args(["-d", "--entitlements", "-", "--xml"])
        .arg(app)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let xml = String::from_utf8_lossy(&cs.stdout);
    let start = xml.find("<?xml").or_else(|| xml.find("<plist"))?;

    let mut child = Command::new("plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child.stdin.take()?.write_all(xml[start..].as_bytes()).ok()?;
    let out = child.wait_with_output().ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

#[tauri::command]
async fn inspect_app(name: String) -> Result<AppAccessReport, String> {
    let app_path = app_search_dirs()
        .iter()
        .map(|d| std::path::Path::new(d).join(format!("{name}.app")))
        .find(|p| p.exists())
        .ok_or_else(|| format!("{name}.app not found"))?;

    let info = plist_to_json(&app_path.join("Contents/Info.plist"))
        .ok_or_else(|| "couldn't read the app's Info.plist".to_string())?;

    let bundle_id = info
        .get("CFBundleIdentifier")
        .and_then(|v| v.as_str())
        .unwrap_or("?")
        .to_string();
    let version = info
        .get("CFBundleShortVersionString")
        .and_then(|v| v.as_str())
        .unwrap_or("?")
        .to_string();

    let mut declared: Vec<DeclaredAccess> = info
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| k.ends_with("UsageDescription"))
        .filter_map(|(k, v)| {
            usage_key_to_kind(k).map(|kind| DeclaredAccess {
                kind: kind.to_string(),
                reason: v.as_str().unwrap_or("").to_string(),
            })
        })
        .collect();
    declared.sort_by(|a, b| a.kind.cmp(&b.kind));
    declared.dedup_by(|a, b| a.kind == b.kind);

    let ent = entitlements_json(&app_path).unwrap_or(serde_json::Value::Null);
    let sandboxed = ent
        .get("com.apple.security.app-sandbox")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mut entitlements: Vec<String> = ent
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| v.as_bool() != Some(false))
        .filter_map(|(k, _)| entitlement_to_friendly(k).map(String::from))
        .collect();
    entitlements.sort();
    entitlements.dedup();

    // TCC — needs Narada to hold Full Disk Access.
    let home = std::env::var("HOME").unwrap_or_default();
    let tcc_dbs = [
        format!("{home}/Library/Application Support/com.apple.TCC/TCC.db"),
        "/Library/Application Support/com.apple.TCC/TCC.db".to_string(),
    ];
    let mut tcc_readable = false;
    let mut tcc_grants = Vec::new();
    for db in &tcc_dbs {
        let q = format!(
            "SELECT service, auth_value FROM access WHERE client = '{}'",
            bundle_id.replace('\'', "''")
        );
        if let Ok(rows) = sqlite_query_json(std::path::Path::new(db), &q) {
            tcc_readable = true;
            for row in rows.as_array().into_iter().flatten() {
                let svc = row
                    .get("service")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let auth = row.get("auth_value").and_then(|v| v.as_i64()).unwrap_or(-1);
                tcc_grants.push(format!(
                    "{}: {}",
                    tcc_service_to_friendly(&svc),
                    tcc_auth_to_word(auth)
                ));
            }
        }
    }
    tcc_grants.sort();
    tcc_grants.dedup();

    Ok(AppAccessReport {
        name,
        bundle_id,
        version,
        sandboxed,
        declared,
        entitlements,
        tcc_readable,
        tcc_grants,
    })
}

// ---- Keyboard / IME inspection (Android only) --------------------------
//
// The one place Narada runs native Android code. `ime::init()` registers a
// tiny Kotlin plugin (ImePlugin.kt, in the app module) and stashes its
// handle in app state; `get_keyboards` forwards to its `getKeyboards`
// command. It reads only *metadata* — the installed input-method list and
// each keyboard package's declared permissions — never a keystroke. On
// desktop the command exists but just reports "Android-only".
#[cfg(target_os = "android")]
mod ime {
    use tauri::plugin::{Builder, PluginApi, PluginHandle, TauriPlugin};
    use tauri::{Manager, Runtime};

    pub struct Ime<R: Runtime>(pub PluginHandle<R>);

    pub fn init<R: Runtime>() -> TauriPlugin<R> {
        Builder::new("ime")
            .setup(|app, api: PluginApi<R, ()>| {
                let handle =
                    api.register_android_plugin("com.theindiantribe.narada", "ImePlugin")?;
                app.manage(Ime(handle));
                Ok(())
            })
            .build()
    }
}

#[tauri::command]
async fn get_keyboards(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        app.state::<ime::Ime<tauri::Wry>>()
            .0
            .run_mobile_plugin::<serde_json::Value>("getKeyboards", ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("Keyboard / IME inspection is Android-only".to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_macos_permissions::init());

    #[cfg(target_os = "android")]
    let builder = builder.plugin(ime::init());

    builder
        .invoke_handler(tauri::generate_handler![
            get_timezone,
            get_system_info,
            #[cfg(desktop)]
            get_battery_status,
            get_cpu_core_count,
            get_local_ip,
            get_cpu_architecture,
            get_platform,
            get_os_version,
            get_uptime_seconds,
            get_memory_info,
            get_disk_info,
            get_running_processes,
            #[cfg(target_os = "macos")]
            get_location_permission_status,
            #[cfg(target_os = "macos")]
            request_location_permission,
            get_wifi_info,
            get_bluetooth_info,
            get_installed_fonts,
            get_cookie_metadata,
            get_keyboards,
            get_local_ai,
            get_ai_clients,
            get_vpn_proxy,
            get_remote_access,
            get_cloud_sync,
            get_managed_monitored,
            get_installed_apps,
            inspect_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// ---------------------------------------------------------------------------
// Tests. The Local AI probe is the one signal we can't check against a real
// service on the dev machine (no local LLM server installed), so its fiddly
// parts — raw HTTP reading and the JSON extraction — get unit coverage here.
// Run with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    // Spin up a one-shot TCP server that returns `response` to one request,
    // then call http_get against it.
    fn probe_with_canned_response(response: &'static [u8]) -> Option<String> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf); // consume the request line/headers
            sock.write_all(response).unwrap();
        });
        let out = http_get("127.0.0.1", port, "/api/tags");
        handle.join().unwrap();
        out
    }

    #[test]
    fn http_get_reads_a_content_length_body() {
        let body = probe_with_canned_response(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 13\r\nConnection: close\r\n\r\n{\"models\":[]}",
        )
        .expect("should get a body");
        assert_eq!(body.trim(), "{\"models\":[]}");
    }

    #[test]
    fn http_get_de_chunks_a_chunked_body() {
        // one chunk: "1a\r\n{...}\r\n0\r\n\r\n"
        let body = probe_with_canned_response(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n11\r\n{\"models\":[\"ok\"]}\r\n0\r\n\r\n",
        )
        .expect("should get a body");
        assert_eq!(body, "{\"models\":[\"ok\"]}");
    }

    #[test]
    fn http_get_rejects_non_2xx() {
        let out = probe_with_canned_response(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        assert!(out.is_none());
    }

    #[test]
    fn parse_ollama_tags_extracts_name_size_and_detail() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"models":[
                {"name":"llama3.1:8b","size":4661211808,
                 "details":{"family":"llama","parameter_size":"8.0B","quantization_level":"Q4_K_M"}},
                {"name":"qwen2:0.5b","size":352000000,"details":{"family":"qwen2"}}
            ]}"#,
        )
        .unwrap();
        let models = parse_ollama_tags(&json).unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].name, "llama3.1:8b");
        assert!((models[0].size_gb.unwrap() - 4.66).abs() < 0.01);
        assert_eq!(models[0].detail.as_deref(), Some("llama · 8.0B · Q4_K_M"));
        assert_eq!(models[1].detail.as_deref(), Some("qwen2"));
    }

    #[test]
    fn parse_openai_models_reads_the_data_array() {
        let json: serde_json::Value =
            serde_json::from_str(r#"{"object":"list","data":[{"id":"mistral-7b"},{"id":"phi-3"}]}"#)
                .unwrap();
        let models = parse_openai_models(&json).unwrap();
        assert_eq!(models.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["mistral-7b", "phi-3"]);
    }

    #[test]
    fn parsers_return_none_on_the_wrong_shape() {
        let junk: serde_json::Value = serde_json::from_str(r#"{"hello":"world"}"#).unwrap();
        assert!(parse_ollama_tags(&junk).is_none());
        assert!(parse_openai_models(&junk).is_none());
    }

    #[test]
    fn scutil_proxy_none_when_nothing_enabled() {
        assert_eq!(parse_scutil_proxy("<dictionary> {\n  FTPPassive : 1\n}\n"), "none");
    }

    #[test]
    fn scutil_proxy_reads_http_and_pac() {
        let http = "<dictionary> {\n  HTTPEnable : 1\n  HTTPProxy : 10.0.0.1\n  HTTPPort : 8080\n  FTPPassive : 1\n}";
        assert_eq!(parse_scutil_proxy(http), "HTTP 10.0.0.1:8080");
        let pac = "<dictionary> {\n  ProxyAutoConfigEnable : 1\n  ProxyAutoConfigURLString : http://wpad/wpad.dat\n}";
        assert_eq!(parse_scutil_proxy(pac), "auto-config (PAC): http://wpad/wpad.dat");
    }

    #[test]
    fn scutil_dns_reads_primary_resolver_and_flags_tunnel() {
        // the shape of `scutil --dns` output while a VPN is active
        let s = "\
DNS configuration

resolver #1
  nameserver[0] : 10.8.0.1
  if_index : 22 (utun4)
  flags    : Supplemental, Request A records

resolver #2
  nameserver[0] : 192.168.0.1
  if_index : 14 (en0)
";
        let (servers, via_tunnel) = parse_scutil_dns(s);
        assert_eq!(servers, ["10.8.0.1 (via utun4)"]);
        assert!(via_tunnel);
    }

    #[test]
    fn tunnel_iface_recognises_the_usual_names() {
        assert!(is_tunnel_iface("utun4"));
        assert!(is_tunnel_iface("ipsec0"));
        assert!(is_tunnel_iface("wg0"));
        assert!(!is_tunnel_iface("en0"));
        assert!(!is_tunnel_iface("lo0"));
    }

    #[test]
    fn system_extensions_parse_categories_and_vendors() {
        // shape of a populated `systemextensionsctl list` on a managed Mac
        let out = "2 extension(s)\n\
--- com.apple.system_extension.network_extension\n\
enabled\tactive\tteamID\tbundleID (version)\tname\t[state]\n\
*\t*\tBJ4HAAB9B3\tcom.microsoft.wdav.epsext (101.24)\tDefender\t[activated enabled]\n\
--- com.apple.system_extension.endpoint_security\n\
enabled\tactive\tteamID\tbundleID (version)\tname\t[state]\n\
*\t-\tX9E956P446\tcom.crowdstrike.falcon.Agent (7.16)\tFalcon\t[activated waiting]\n";
        let x = parse_system_extensions(out);
        assert_eq!(x.len(), 2);
        assert_eq!(x[0].vendor, "Microsoft Defender");
        assert_eq!(x[0].category, "network");
        assert!(x[0].active);
        assert_eq!(x[1].vendor, "CrowdStrike");
        assert_eq!(x[1].category, "endpoint security");
        assert!(!x[1].active); // active column was "-"
    }

    #[test]
    fn system_extensions_empty_when_none() {
        assert!(parse_system_extensions("0 extension(s)\n").is_empty());
    }

    #[test]
    fn usage_keys_and_entitlements_map_to_friendly_names() {
        assert_eq!(usage_key_to_kind("NSCameraUsageDescription"), Some("Camera"));
        assert_eq!(
            usage_key_to_kind("NSAppleEventsUsageDescription"),
            Some("Control other apps (Automation)")
        );
        assert_eq!(usage_key_to_kind("CFBundleName"), None); // not a usage key
        assert_eq!(
            entitlement_to_friendly("com.apple.security.network.client"),
            Some("Outbound network")
        );
        assert_eq!(entitlement_to_friendly("com.apple.security.app-sandbox"), None);
    }

    #[test]
    fn tcc_service_and_auth_translate() {
        assert_eq!(tcc_service_to_friendly("kTCCServiceScreenCapture"), "Screen Recording");
        assert_eq!(
            tcc_service_to_friendly("kTCCServiceSystemPolicyAllFiles"),
            "Full Disk Access"
        );
        assert_eq!(tcc_service_to_friendly("kTCCServiceFoo"), "Foo"); // unknown -> stripped
        assert_eq!(tcc_auth_to_word(2), "allowed");
        assert_eq!(tcc_auth_to_word(0), "denied");
    }

    #[test]
    fn wifi_signal_drops_missing_readings() {
        // The shape macOS 27 can return: 0 means "no reading".
        assert_eq!(tidy_signal_noise("0 dBm / -84 dBm"), None);
        assert_eq!(tidy_signal_noise("0 dBm / 0 dBm"), None);
        assert_eq!(tidy_signal_noise(""), None);
        assert_eq!(
            tidy_signal_noise("-52 dBm / -90 dBm").as_deref(),
            Some("signal -52 dBm, noise -90 dBm")
        );
        assert_eq!(
            tidy_signal_noise("-52 dBm / 0 dBm").as_deref(),
            Some("signal -52 dBm")
        );
    }

    #[test]
    fn placeholder_mac_addresses_are_dropped() {
        assert_eq!(real_mac("02:00:00:00:00:00".into()), None);
        assert!(real_mac("00:00:5e:00:53:01".into()).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn blocked_cookies_are_reported_as_blocked_not_missing() {
        use std::os::unix::fs::PermissionsExt;
        let chmod = |p: &std::path::Path, mode| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap()
        };
        let home = std::env::temp_dir().join(format!("narada-cookies-{}", std::process::id()));
        let support = home.join("Library/Application Support");
        let edge = support.join("Microsoft Edge");
        let brave = support.join("BraveSoftware/Brave-Browser");
        let vivaldi_db = support.join("Vivaldi/Default/Cookies");
        let firefox_db = support.join("Firefox/Profiles/abc.default/cookies.sqlite");
        for dir in [&edge, &brave] {
            std::fs::create_dir_all(dir).unwrap();
        }
        for db in [&vivaldi_db, &firefox_db] {
            std::fs::create_dir_all(db.parent().unwrap()).unwrap();
            std::fs::write(db, b"").unwrap();
        }
        chmod(&edge, 0o000); // whole folder refused
        chmod(&brave, 0o000);
        chmod(&vivaldi_db, 0o000); // folder fine, cookie file refused

        let found = discover_cookie_stores_in(&home, |app| app != "Brave Browser.app");

        chmod(&edge, 0o700);
        chmod(&brave, 0o700);
        std::fs::remove_dir_all(&home).unwrap();

        // Chrome and Chromium have no folder at all, so they aren't mentioned.
        assert_eq!(
            found.blocked,
            [
                "Microsoft Edge",
                "Brave (leftover folder, app not installed)",
                "Vivaldi"
            ]
        );
        let labels: Vec<_> = found.stores.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["Firefox / abc.default"]);
    }
}
