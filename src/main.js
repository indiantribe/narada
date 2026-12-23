const { invoke } = window.__TAURI__.core;

// A crisp inline info glyph for the (i) buttons — inherits `color`.
const INFO_SVG =
  '<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" focusable="false">' +
  '<circle cx="8" cy="8" r="7" fill="none" stroke="currentColor" stroke-width="1.4"/>' +
  '<circle cx="8" cy="4.7" r="1" fill="currentColor"/>' +
  '<path d="M8 7.2v5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>';

// ---- Card helpers ---------------------------------------------------------
// The static cards live in index.html. These build the same structure in JS
// for the rows we only know at runtime (AI models, keyboards), and
// let a loader flip a card's badge based on what it actually found.

// Returns one <div class="signal-card"> node, matching the HTML structure.
// Optional `infoText` adds an (i) button that expands an explanation below.
function makeSignalCard(labelText, valueText, badgeKind, labelTitle, infoText) {
  const card = document.createElement("div");
  card.className = "signal-card";

  const body = document.createElement("div");
  body.className = "signal-card__body";

  const label = document.createElement("div");
  label.className = "signal-card__label";
  label.textContent = labelText;
  if (labelTitle) label.title = labelTitle;

  const value = document.createElement("div");
  value.className = "signal-card__value";
  value.textContent = valueText;

  body.append(label, value);

  const badge = document.createElement("span");
  badge.className = `badge badge--${badgeKind}`;
  badge.textContent = badgeKind;

  card.append(body);

  if (infoText) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "info-btn";
    btn.innerHTML = INFO_SVG;
    btn.setAttribute("aria-expanded", "false");
    btn.setAttribute("aria-label", `About ${labelText}`);
    const panel = document.createElement("p");
    panel.className = "card-info";
    panel.textContent = infoText;
    panel.hidden = true;
    btn.addEventListener("click", () => {
      const open = btn.getAttribute("aria-expanded") === "true";
      btn.setAttribute("aria-expanded", String(!open));
      panel.hidden = open;
    });
    card.append(btn, badge, panel);
  } else {
    card.append(badge);
  }
  return card;
}

// "1 cookie", "2 cookies". Pass `many` when adding an "s" isn't enough.
function plural(n, one, many = `${one}s`) {
  return `${n} ${n === 1 ? one : many}`;
}

// Swap the badge on whichever static card contains `valueEl`.
function setCardBadge(valueEl, badgeKind) {
  const badge = valueEl.closest(".signal-card")?.querySelector(".badge");
  if (badge) {
    badge.className = `badge badge--${badgeKind}`;
    badge.textContent = badgeKind;
  }
}

// Set a card's text and badge together, so the two can't disagree. Kinds:
//   exposed   there is something here and an app can reach it
//   safe      something is actively blocking or protecting it
//   none      looked, and there is nothing here — neither good nor bad
//   unknown   couldn't find out
//   checking  still loading
function setCard(valueEl, text, badgeKind) {
  valueEl.textContent = text;
  setCardBadge(valueEl, badgeKind);
}

// A read failed: explain on the first card, and leave none of its sibling
// cards stuck on "loading…" or claiming a result we don't have.
function setCardsFailed(err, firstEl, ...otherEls) {
  setCard(firstEl, `couldn't read it: ${err}`, "unknown");
  for (const el of otherEls) setCard(el, "—", "unknown");
}

// A Rust command that returns Result<String, String> shows up here as a
// promise that resolves on Ok(...) and rejects on Err(...) — so a failed
// timezone read becomes a normal JS try/catch, not a crash.
async function loadTimezone() {
  const timezoneEl = document.querySelector("#timezone-value");
  try {
    setCard(timezoneEl, await invoke("get_timezone"), "exposed");
  } catch (err) {
    setCardsFailed(err, timezoneEl);
  }
}

async function loadSystemInfo() {
  const el = document.querySelector("#system-info-value");
  try {
    const info = await invoke("get_system_info");
    setCard(el, `${info.username} on "${info.deviceName}" (${info.os})`, "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

// Rust's `None` arrives here as `null`, and `Some(BatteryInfo { ... })`
// arrives as the plain object — that's just how serde serializes Option<T>.
async function loadBatteryStatus() {
  const el = document.querySelector("#battery-value");
  try {
    const battery = await invoke("get_battery_status");
    if (!battery) return setCard(el, "no battery on this machine", "none");
    const charging = battery.charging ? " (charging)" : "";
    setCard(el, `${battery.percent.toFixed(0)}%${charging}`, "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

async function loadCpuCoreCount() {
  const el = document.querySelector("#cpu-cores-value");
  try {
    setCard(el, await invoke("get_cpu_core_count"), "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

async function loadLocalIp() {
  const el = document.querySelector("#local-ip-value");
  try {
    setCard(el, await invoke("get_local_ip"), "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

// These two don't call invoke() at all — no Rust command, no OS permission
// dialog, nothing. Any ordinary web page can read window.screen and
// navigator.language today, in your regular browser, with zero warning.
function showScreenInfo() {
  setCard(
    document.querySelector("#screen-value"),
    `${window.screen.width}x${window.screen.height} (pixel ratio ${window.devicePixelRatio})`,
    "exposed"
  );
}

function showLocaleInfo() {
  setCard(
    document.querySelector("#locale-value"),
    `${navigator.language} (all: ${navigator.languages.join(", ")})`,
    "exposed"
  );
}

async function loadOsVersion() {
  const el = document.querySelector("#os-version-value");
  try {
    setCard(el, await invoke("get_os_version"), "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

async function loadUptime() {
  const el = document.querySelector("#uptime-value");
  try {
    const seconds = await invoke("get_uptime_seconds");
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    setCard(el, `${hours}h ${minutes}m`, "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

async function loadMemoryInfo() {
  const el = document.querySelector("#memory-value");
  try {
    const mem = await invoke("get_memory_info");
    setCard(el, `${mem.availableGb.toFixed(1)} GB free of ${mem.totalGb.toFixed(1)} GB`, "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

async function loadDiskInfo() {
  const el = document.querySelector("#disk-value");
  try {
    const disk = await invoke("get_disk_info");
    if (!disk) return setCard(el, "no disk info available", "unknown");
    setCard(el, `${disk.availableGb.toFixed(1)} GB free of ${disk.totalGb.toFixed(1)} GB`, "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

async function loadCpuArchitecture() {
  const el = document.querySelector("#cpu-arch-value");
  try {
    setCard(el, await invoke("get_cpu_architecture"), "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

function showUserAgent() {
  setCard(document.querySelector("#user-agent-value"), navigator.userAgent, "exposed");
}

function showMediaPreferences() {
  const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  setCard(
    document.querySelector("#media-prefs-value"),
    `color scheme: ${dark ? "dark" : "light"}, reduced motion: ${reducedMotion ? "on" : "off"}`,
    "exposed"
  );
}

// A live demo of canvas/WebGL fingerprinting: we draw the exact same shapes
// and text every time, but the actual pixels that come out depend on your
// OS's font rendering and your GPU — different machines produce different
// pixels from identical instructions, and sites hash those pixels into a
// near-unique ID without ever needing a permission prompt.
async function showFingerprint() {
  const el = document.querySelector("#fingerprint-value");

  const canvas = document.createElement("canvas");
  canvas.width = 200;
  canvas.height = 50;
  const ctx = canvas.getContext("2d");
  ctx.textBaseline = "top";
  ctx.font = "14px Arial";
  ctx.fillStyle = "#f60";
  ctx.fillRect(0, 0, 200, 50);
  ctx.fillStyle = "#069";
  ctx.fillText("Narada fingerprint", 2, 2);
  const dataUrl = canvas.toDataURL();

  const hashBuffer = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(dataUrl));
  const hashHex = Array.from(new Uint8Array(hashBuffer))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("")
    .slice(0, 16);

  const gl = document.createElement("canvas").getContext("webgl");
  const debugInfo = gl && gl.getExtension("WEBGL_debug_renderer_info");
  const renderer = debugInfo ? gl.getParameter(debugInfo.UNMASKED_RENDERER_WEBGL) : "unavailable";

  setCard(el, `canvas hash ${hashHex}… · GPU: ${renderer}`, "exposed");
}

// RTCPeerConnection normally exists to set up peer-to-peer calls, but as a
// side effect of gathering "ICE candidates" (possible network routes), it
// reveals your local network IP to any page that asks — no camera/mic
// permission needed, because it's not asking for camera/mic access at all.
//
// The connection holds network sockets open until it is closed, so every way
// this can end — an IP leaks, the browser runs out of candidates, an error,
// the 2s limit, or a Re-scan starting a new check — goes through finish().
let stopWebrtcCheck = () => {};

function showWebrtcLocalIp() {
  const el = document.querySelector("#webrtc-ip-value");
  stopWebrtcCheck(); // a Re-scan may arrive while the last check is running
  setCard(el, "loading…", "checking");

  let pc;
  try {
    pc = new RTCPeerConnection({ iceServers: [] });
  } catch (err) {
    setCardsFailed(err, el);
    return;
  }

  let finished = false;
  const finish = (showResult) => {
    if (finished) return;
    finished = true;
    clearTimeout(timer);
    pc.onicecandidate = null;
    pc.close();
    showResult();
  };
  const notExposed = () =>
    setCard(el, "not exposed here (the browser engine didn't reveal a local IP)", "safe");
  const timer = setTimeout(() => finish(notExposed), 2000);
  stopWebrtcCheck = () => finish(() => {});

  pc.onicecandidate = (event) => {
    // A null candidate is the browser saying "that's all of them".
    if (!event.candidate) return finish(notExposed);
    const match = event.candidate.candidate.match(/(\d{1,3}\.){3}\d{1,3}/);
    if (match) {
      finish(() =>
        setCard(el, `${match[0]} (leaked via WebRTC — no permission prompt)`, "exposed")
      );
    }
  };
  pc.createDataChannel("");
  pc.createOffer()
    .then((offer) => pc.setLocalDescription(offer))
    .catch((err) => finish(() => setCardsFailed(err, el)));
}

// Contrast with our Rust get_battery_status command above: browsers used to
// expose a Battery Status API to any web page. Most engines (including
// Safari/WebKit, which is what Tauri uses on macOS) removed it once it
// became clear it was mainly used for fingerprinting, not battery UI.
async function showBatteryApiAvailability() {
  const el = document.querySelector("#battery-api-value");
  if (navigator.getBattery) {
    const battery = await navigator.getBattery();
    setCard(el, `exposed to any web page: ${(battery.level * 100).toFixed(0)}%`, "exposed");
  } else {
    setCard(el, "not exposed by this browser engine — yet our Rust command above reads it fine", "safe");
  }
}

async function loadRunningProcesses() {
  const el = document.querySelector("#process-value");
  try {
    const summary = await invoke("get_running_processes");
    setCard(el, `${plural(summary.count, "process", "processes")}, e.g. ${summary.sample.join(", ")}...`, "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

// Unlike our own commands (get_timezone, get_battery_status, ...), this one
// isn't a function we wrote — it belongs to the clipboard-manager *plugin*,
// so its invoke() name is namespaced "plugin:<plugin-name>|<command>" instead
// of a plain function name. This is also the first command that only works
// because we explicitly allowed it in src-tauri/capabilities/default.json —
// our own commands don't need that, but plugin commands do.
async function loadClipboard() {
  const el = document.querySelector("#clipboard-value");
  try {
    const text = await invoke("plugin:clipboard-manager|read_text");
    if (!text) {
      setCard(el, "no text on the clipboard", "none");
    } else if (text.length > 120) {
      setCard(el, `${text.slice(0, 120)}… (${plural(text.length, "character")})`, "exposed");
    } else {
      setCard(el, text, "exposed");
    }
  } catch (err) {
    // The plugin reports an empty (or image-only) clipboard as an error.
    if (/clipboard is empty/i.test(`${err}`)) {
      setCard(el, "no text on the clipboard", "none");
    } else {
      setCardsFailed(err, el);
    }
  }
}

// ---- Permissions panel --------------------------------------------------
//
// Every other signal in this app is read-only. This panel is the one place
// Narada *asks* for something — on purpose, driven by the user flipping a
// switch. Three moving parts to keep straight:
//
//   1. The OS grant. Whether macOS has granted Narada this permission.
//      Only the user can change it (in the system prompt, or System
//      Settings). Narada can never revoke it.
//   2. The session opt-in — `permSession[key]`. Whether Narada should
//      *act on* a granted permission right now. This is what the switch
//      really controls; it lives only in memory and starts false every
//      launch, so closing the app resets everything to "not in use".
//   3. Derived behaviour. e.g. Wi-Fi SSIDs below are only un-hidden when
//      Location is BOTH os-granted AND session-opted-in. If either is
//      missing, the page looks exactly as it does with nothing granted.
//
// `kind: "prompt"` permissions (camera, mic, location) show a real system
// dialog. `kind: "settings"` ones (the rest) can't — macOS just opens the
// relevant System Settings pane and the user toggles it there, so those
// only update here once Narada regains focus (see the "focus" listener).

const PERMISSIONS = [
  { key: "location", kind: "prompt" },
  { key: "camera", kind: "prompt" },
  { key: "microphone", kind: "prompt" },
  { key: "accessibility", kind: "settings" },
  { key: "screen-recording", kind: "settings" },
  { key: "full-disk-access", kind: "settings" },
  { key: "input-monitoring", kind: "settings" },
];

// In-memory only — no localStorage, no file. Every key starts false, and a
// fresh object like this is all it takes for "resets when the app closes".
const permSession = Object.fromEntries(PERMISSIONS.map((p) => [p.key, false]));

let goodToKnowShown = false;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// Turn "screen-recording" into the plugin command stem "screen_recording".
const cmdStem = (key) => key.replace(/-/g, "_");

// Ask macOS whether the permission is granted right now. Location has its
// own richer status enum; "Authorized*" is the granted case.
async function isGrantedByOs(key) {
  if (key === "location") {
    const info = await invoke("get_location_permission_status");
    return info.status.startsWith("Authorized");
  }
  return invoke(`plugin:macos-permissions|check_${cmdStem(key)}_permission`);
}

async function safeIsGranted(key) {
  try {
    return await isGrantedByOs(key);
  } catch {
    return false;
  }
}

// Fire the actual request. For "prompt" kinds this shows the system dialog
// and resolves once the user answers; for "settings" kinds it just opens
// System Settings and returns immediately.
function requestFromOs(perm) {
  if (perm.key === "location") return invoke("request_location_permission");
  return invoke(`plugin:macos-permissions|request_${cmdStem(perm.key)}_permission`);
}

// Always a pill, whatever the answer, so every permission row looks the same.
// "granted" used to be plain text, which made one granted row (Camera, say)
// look like a different kind of card.
function renderStatus(perm, statusEl, osGranted, sessionOn) {
  const pill = document.createElement("span");
  pill.className = `badge badge--${osGranted ? "exposed" : "pending"}`;
  pill.textContent = !osGranted
    ? "not granted"
    : sessionOn
      ? "granted · in use"
      : "granted · not in use";
  statusEl.replaceChildren(pill);
}

// Anything whose display changes with a permission gets re-run here.
function applyDependentSignals(key) {
  if (key === "location") {
    loadWifiInfo();
  }
  if (key === "full-disk-access") {
    // macOS may block browser folders without this, so look again.
    loadCookieMetadata();
  }
}

function revealGoodToKnowOnce() {
  if (goodToKnowShown) return;
  goodToKnowShown = true;
  document.querySelector("#good-to-know").hidden = false;
}

async function onPermissionToggle(perm, checkbox, statusEl) {
  revealGoodToKnowOnce();

  if (checkbox.checked) {
    // --- user is opting IN ---
    checkbox.disabled = true;
    let osGranted = await safeIsGranted(perm.key);

    if (!osGranted) {
      statusEl.textContent =
        perm.kind === "settings" ? "opening System Settings…" : "requesting…";
      try {
        await requestFromOs(perm);
      } catch {
        // request_* rejecting (e.g. Result::Err) just means "not granted".
      }
      if (perm.key === "location") {
        // macOS answers the Location dialog after the request returns, so wait
        // (up to a minute) for the user's choice before checking again.
        for (let i = 0; i < 120; i++) {
          const info = await invoke("get_location_permission_status").catch(() => null);
          if (info && info.status !== "NotDetermined") break;
          await sleep(500);
        }
      }
      if (perm.kind === "settings") {
        // The grant happens in another app; give it a beat, then re-check.
        // The "focus" listener is the real catch-up when the user returns.
        await sleep(1500);
      }
      osGranted = await safeIsGranted(perm.key);
    }

    permSession[perm.key] = osGranted;
    checkbox.checked = osGranted; // snaps back off if they skipped/denied
    checkbox.disabled = false;
    renderStatus(perm, statusEl, osGranted, osGranted);
    applyDependentSignals(perm.key);
  } else {
    // --- user is opting OUT --- the OS grant (if any) stays; Narada just
    // stops acting on it, and every derived signal reverts.
    permSession[perm.key] = false;
    const osGranted = await safeIsGranted(perm.key);
    renderStatus(perm, statusEl, osGranted, false);
    applyDependentSignals(perm.key);
  }
}

async function refreshPermissionStatus(perm) {
  const checkbox = document.querySelector(`#perm-${perm.key}`);
  const statusEl = document.querySelector(`#perm-status-${perm.key}`);
  const osGranted = await safeIsGranted(perm.key);
  if (!osGranted) permSession[perm.key] = false; // can't use what we don't have
  checkbox.checked = permSession[perm.key];
  renderStatus(perm, statusEl, osGranted, permSession[perm.key]);
}

function refreshAllPermissionStatuses() {
  PERMISSIONS.forEach(refreshPermissionStatus);
}

// Plain-language "what does granting this actually let an app do" — shown
// under each toggle when the (i) button is clicked. Keyed by perm.key.
const PERMISSION_INFO = {
  location:
    "Lets an app read your location — often precise to a few metres, repeatedly, and in the background. Fine for maps and weather; misused, it builds a movement history. In Narada it also un-hides nearby Wi-Fi network names.",
  camera:
    "Lets an app capture photo and video from any camera whenever it's running. The green light is the only cue. Fine for video calls; the risk is silent capture.",
  microphone:
    "Lets an app record audio from any microphone whenever it's running. The orange dot is the only cue. Fine for calls and dictation; misused, it's ambient listening.",
  accessibility:
    "One of the most powerful grants: lets an app read the contents of any window and send synthetic keystrokes and clicks — i.e. see everything on screen and control your Mac. Needed by automation and assistive tools; a lot of trust.",
  "screen-recording":
    "Lets an app capture your screen — every window, including other apps' — as a live stream or stills. Needed for screen-share and screenshot tools; misused, it sees whatever you're looking at.",
  "full-disk-access":
    "The broadest file grant on macOS: read files everywhere, including other apps' private data — Mail, Messages, Safari history, the TCC privacy database, Time Machine backups. In Narada, granting it lets the App Access Inspector below show each app's actual granted permissions, not just what it declares, and should let the Browser Cookies cards read browsers that macOS otherwise blocks.",
  "input-monitoring":
    "Lets an app observe your keystrokes and pointer events system-wide, even in the background — the capability a keylogger needs. Fine for text expanders and shortcut tools; verify you trust anything holding it.",
};

// Add an (i) toggle + a hidden explanation paragraph to one permission row.
function addInfoControl(perm, checkbox) {
  const row = checkbox.closest(".perm-row");
  const main = row.querySelector(".perm-main");

  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "info-btn";
  btn.innerHTML = INFO_SVG;
  btn.setAttribute("aria-expanded", "false");
  btn.setAttribute("aria-label", `About ${perm.key} access`);

  const panel = document.createElement("p");
  panel.className = "perm-info";
  panel.textContent = PERMISSION_INFO[perm.key] ?? "";
  panel.hidden = true;

  btn.addEventListener("click", () => {
    const open = btn.getAttribute("aria-expanded") === "true";
    btn.setAttribute("aria-expanded", String(!open));
    panel.hidden = open;
  });

  main.append(btn);
  row.append(panel);
}

function initPermissions() {
  for (const perm of PERMISSIONS) {
    const checkbox = document.querySelector(`#perm-${perm.key}`);
    const statusEl = document.querySelector(`#perm-status-${perm.key}`);
    checkbox.addEventListener("change", () =>
      onPermissionToggle(perm, checkbox, statusEl)
    );
    addInfoControl(perm, checkbox);
    refreshPermissionStatus(perm);
  }
  // When the user comes back from granting something in System Settings,
  // pull fresh status for every row.
  window.addEventListener("focus", refreshAllPermissionStatuses);
}

// Both of these call `system_profiler` on the Rust side, which is slow for
// Wi-Fi (~4s) — hence the Rust commands are async and the rows sit on
// "loading…" until they resolve. macOS returns the nearby-network *count* and
// each network's channel/security freely; it blanks out the SSIDs unless the
// app holds Location permission, so `wifi.ssid` comes back null there.
//
// Even when macOS *does* hand us a name (Location granted at the OS level),
// we only show it if the user has also opted in via the Permissions panel —
// `permSession.location`. Toggle that off and this reverts to "name hidden",
// which is why loadWifiInfo() is re-run from applyDependentSignals().
async function loadWifiInfo() {
  const current = document.querySelector("#wifi-current-value");
  const nearby = document.querySelector("#wifi-nearby-value");
  const mac = document.querySelector("#wifi-mac-value");
  try {
    const wifi = await invoke("get_wifi_info");
    if (!wifi) {
      setCard(current, "no Wi-Fi interface found", "none");
      setCard(nearby, "—", "none");
      setCard(mac, "—", "none");
      return;
    }

    if (wifi.channel) {
      const name =
        permSession.location && wifi.ssid
          ? wifi.ssid
          : "name hidden — grant Location above to reveal";
      // Rust sends null for readings macOS didn't really give (like a signal
      // of 0 dBm); filter(Boolean) then leaves them out of the line.
      const details = [
        wifi.channel,
        wifi.security,
        wifi.signalNoise,
        wifi.txRateMbps ? `${wifi.txRateMbps} Mbps` : null,
      ].filter(Boolean);
      setCard(current, `${name} — ${details.join(" · ")}`, "exposed");
    } else {
      setCard(current, "not connected to a network", "none");
    }

    if (wifi.nearbyCount) {
      const channels = wifi.nearbyChannels.length
        ? ` · ${wifi.nearbyChannels.length === 1 ? "channel" : "channels"}: ${wifi.nearbyChannels.join(", ")}`
        : "";
      setCard(nearby, `${plural(wifi.nearbyCount, "network")} (${wifi.nearbyCount === 1 ? "name" : "names"} hidden)${channels}`, "exposed");
    } else {
      setCard(nearby, "none reported", "none");
    }

    if (wifi.cardMac) setCard(mac, wifi.cardMac, "exposed");
    else setCard(mac, "not provided by the system", "unknown");
  } catch (err) {
    setCardsFailed(err, current, nearby, mac);
  }
}

// Android-only: forwards to the Kotlin ImePlugin. On desktop the Rust
// command rejects with "Android-only" and we just show that. Reads the
// installed-keyboard list + each one's declared permissions — never keys.
async function loadKeyboards() {
  const summary = document.querySelector("#ime-summary-value");
  const list = document.querySelector("#ime-list");
  try {
    const res = await invoke("get_keyboards");
    const kbs = res.keyboards || [];
    setCard(summary, `${kbs.length} installed`, kbs.length ? "exposed" : "none");
    list.replaceChildren();
    for (const kb of kbs) {
      const tags = [];
      if (kb.isCurrent) tags.push("active");
      if (!kb.isEnabled) tags.push("disabled");
      if (!kb.isSystem) tags.push("3rd-party");
      const labelText = kb.label + (tags.length ? ` (${tags.join(", ")})` : "");

      const bits = [kb.hasInternet ? "network access" : "no network"];
      if (kb.notablePermissions?.length) bits.push(kb.notablePermissions.join(", "));
      bits.push(plural(kb.permissionCount, "permission"));

      list.append(makeSignalCard(labelText, bits.join(" · "), "exposed"));
    }
  } catch (err) {
    setCard(summary, `${err}`, "unknown");
  }
}

// Metadata only. The Rust command never reads a cookie's value, so there's
// nothing sensitive to guard against here on the JS side — `r.name` is a
// cookie name (visible in any browser devtools), never its contents.
async function loadCookieMetadata() {
  const storesEl = document.querySelector("#cookie-stores-value");
  const totalEl = document.querySelector("#cookie-total-value");
  const sampleEl = document.querySelector("#cookie-sample-value");
  try {
    const c = await invoke("get_cookie_metadata");
    const blocked = c.blocked.join(", ");
    if (!c.stores.length) {
      if (blocked) {
        // Not the same as "none": the data is there, macOS won't open it.
        setCard(storesEl, `blocked by macOS: ${blocked}`, "safe");
        setCard(totalEl, "can't count them without access", "unknown");
        setCard(sampleEl, "can't list them without access", "unknown");
      } else {
        setCard(storesEl, `none found (looked for ${c.lookedFor.join(", ")})`, "none");
        setCard(totalEl, "none", "none");
        setCard(sampleEl, "none", "none");
      }
      return;
    }
    const alsoBlocked = blocked ? `;  blocked by macOS: ${blocked}` : "";
    setCard(storesEl, c.stores.join(";  ") + alsoBlocked, "exposed");
    setCard(totalEl, `${c.total}`, "exposed");
    setCard(
      sampleEl,
      c.sample.map((r) => `${r.domain} · ${r.name} · ${r.expires}`).join("   |   "),
      "exposed"
    );
  } catch (err) {
    setCardsFailed(err, storesEl, totalEl, sampleEl);
  }
}

// Same count-plus-sample shape as loadRunningProcesses — and the same point:
// a native app faces no limit on reading this, unlike a web page.
async function loadInstalledFonts() {
  const el = document.querySelector("#fonts-value");
  try {
    const fonts = await invoke("get_installed_fonts");
    if (!fonts.count) return setCard(el, "none found", "none");
    setCard(el, `${plural(fonts.count, "font")}, e.g. ${fonts.sample.join(", ")}…`, "exposed");
  } catch (err) {
    setCardsFailed(err, el);
  }
}

// Probes localhost for local LLM servers (Ollama, LM Studio, …). The point:
// those servers take no auth, so any process — this app included — can list
// your models. Narada only lists them. `lanReachable` means the server also
// answered on the machine's LAN IP, i.e. other devices can reach it too.
async function loadLocalAi() {
  const serversEl = document.querySelector("#ai-servers-value");
  const procsEl = document.querySelector("#ai-procs-value");
  const osEl = document.querySelector("#ai-os-value");
  const list = document.querySelector("#ai-models-list");
  try {
    const ai = await invoke("get_local_ai");
    list.replaceChildren();

    if (!ai.servers.length) {
      setCard(serversEl, "none reachable", "none");
    } else {
      serversEl.textContent = ai.servers
        .map((s) => {
          const bits = [`${s.name} (${s.address})`, plural(s.installedCount, "model")];
          if (s.loaded.length) bits.push(`${s.loaded.length} loaded`);
          if (s.lanReachable) bits.push("⚠ reachable from your LAN");
          return bits.join(" · ");
        })
        .join(";  ");
      setCardBadge(serversEl, "exposed");

      for (const s of ai.servers) {
        for (const m of s.installedSample) {
          const detail = [
            m.sizeGb ? `${m.sizeGb.toFixed(1)} GB` : null,
            m.detail,
          ]
            .filter(Boolean)
            .join(" · ");
          list.append(makeSignalCard(`${s.name}: ${m.name}`, detail || "—", "exposed"));
        }
      }
    }

    procsEl.textContent = ai.runnerProcesses.length
      ? ai.runnerProcesses.join(", ")
      : "none";
    setCardBadge(procsEl, ai.runnerProcesses.length ? "exposed" : "none");

    osEl.textContent = ai.osModel ?? "none detected";
    setCardBadge(osEl, ai.osModel ? "exposed" : "none");
  } catch (err) {
    setCardsFailed(err, serversEl, procsEl, osEl);
  }
}

// The sibling to loadLocalAi(): AI apps that run no local model and instead
// send your prompts to a vendor's API. Detection is on-disk presence
// (installed app / CLI / editor extension) plus whether the app is running.
async function loadAiClients() {
  const summary = document.querySelector("#ai-clients-value");
  const list = document.querySelector("#ai-clients-list");
  try {
    const clients = await invoke("get_ai_clients");
    list.replaceChildren();
    if (!clients.length) {
      setCard(summary, "none detected", "none");
      return;
    }
    summary.textContent = `${clients.length}: ${clients.map((c) => c.name).join(", ")}`;
    setCardBadge(summary, "exposed");
    for (const c of clients) {
      const label = c.name + (c.running ? " (running)" : "");
      list.append(
        makeSignalCard(label, `prompts go to ${c.vendor} · ${c.kind}`, "exposed")
      );
    }
  } catch (err) {
    setCardsFailed(err, summary);
  }
}

// What's actually tunnelled right now. "safe" = something is protecting this
// layer. Having no VPN, tunnel or proxy is the normal state of most machines,
// not a leak, so those read "none". DNS is the exception: there is always a
// DNS server in use, so it is either inside the tunnel or in the clear.
async function loadVpnProxy() {
  const vEl = document.querySelector("#vpn-status-value");
  const iEl = document.querySelector("#vpn-ifaces-value");
  const pEl = document.querySelector("#proxy-value");
  const dEl = document.querySelector("#dns-value");
  try {
    const s = await invoke("get_vpn_proxy");

    vEl.textContent =
      s.vpnActive && s.vpnApps.length
        ? `${s.vpnDetail} · ${s.vpnApps.join(", ")}`
        : s.vpnDetail;
    setCardBadge(vEl, s.vpnActive ? "safe" : "none");

    iEl.textContent = s.tunnelInterfaces.length ? s.tunnelInterfaces.join(", ") : "none";
    setCardBadge(iEl, s.tunnelInterfaces.length ? "safe" : "none");

    pEl.textContent = s.proxy;
    setCardBadge(pEl, ["none", "unknown"].includes(s.proxy) ? s.proxy : "exposed");

    if (s.dnsServers.length) {
      setCard(dEl, s.dnsServers.join(", "), s.dnsViaTunnel ? "safe" : "exposed");
    } else {
      setCard(dEl, "couldn't find any", "unknown");
    }
  } catch (err) {
    setCardsFailed(err, vEl, iEl, pEl, dEl);
  }
}

// Detection + context: which remote-access / VM clients are here and running.
async function loadRemoteAccess() {
  const summary = document.querySelector("#remote-access-value");
  const list = document.querySelector("#remote-access-list");
  try {
    const apps = await invoke("get_remote_access");
    list.replaceChildren();
    if (!apps.length) {
      setCard(summary, "none detected", "none");
      return;
    }
    summary.textContent = `${apps.length}: ${apps.map((a) => a.name).join(", ")}`;
    setCardBadge(summary, "exposed");
    for (const a of apps) {
      list.append(
        makeSignalCard(a.name + (a.running ? " (running)" : ""), a.detail, "exposed")
      );
    }
  } catch (err) {
    setCardsFailed(err, summary);
  }
}

async function loadCloudSync() {
  const summary = document.querySelector("#cloud-sync-value");
  const list = document.querySelector("#cloud-sync-list");
  const anEl = document.querySelector("#apple-analytics-value");
  const devEl = document.querySelector("#apple-dev-value");
  try {
    const c = await invoke("get_cloud_sync");
    list.replaceChildren();
    if (!c.clients.length) {
      setCard(summary, "none detected", "none");
    } else {
      summary.textContent = `${c.clients.length}: ${c.clients.map((x) => x.name).join(", ")}`;
      setCardBadge(summary, "exposed");
      for (const x of c.clients) {
        list.append(
          makeSignalCard(x.name + (x.running ? " (running)" : ""), x.detail, "exposed")
        );
      }
    }

    const flag = (el, v) => {
      if (v === null) setCard(el, "couldn't read it", "unknown");
      else setCard(el, v ? "ON — sending" : "off", v ? "exposed" : "safe");
    };
    flag(anEl, c.appleAnalytics);
    flag(devEl, c.appleDevAnalytics);
  } catch (err) {
    setCardsFailed(err, summary, anEl, devEl);
  }
}

// Corporate device controls. Presence + class only — never what a tool is
// capturing, and nothing here helps disable anything. Badge "exposed" =
// this control is present and can observe you; "none" = absent.
// Plain-language glossary for the data types the App Access Inspector shows.
// Reused as the (i) text on inspector cards.
const DATA_TYPE_INFO = {
  Camera: "Photo and video from any camera while the app is running. The green light is the only signal.",
  "Microphone / audio": "Records audio from any microphone (and, with audio-capture, other apps' sound) while running. Orange dot is the only signal.",
  "Control other apps (Automation)": "Sends commands to other apps — can drive Mail, Finder, Safari, Terminal, etc. on your behalf.",
  Contacts: "Your whole address book: names, numbers, emails, addresses, notes.",
  Calendars: "Every event, invitee and note in your calendars.",
  Reminders: "All your reminder lists and their contents.",
  Photos: "Your photo library — images, and the location + time metadata in them.",
  "Media library": "Your Apple Music / iTunes library and playlists.",
  Location: "Your device location, often precise and repeated. Builds a movement history over time.",
  "Local network": "Can discover and talk to other devices on your Wi-Fi/LAN — printers, TVs, other computers.",
  Bluetooth: "Can scan for and connect to nearby Bluetooth devices, which are also a location signal.",
  "Speech recognition": "Sends audio to be transcribed (on-device or to Apple, depending on the app).",
  "Motion & fitness": "Step count, movement and orientation from the motion sensors.",
  "Desktop folder": "Read/write everything on your Desktop.",
  "Documents folder": "Read/write everything in your Documents folder.",
  "Downloads folder": "Read/write everything in Downloads.",
  "Full Disk Access": "Files everywhere, including other apps' private data — Mail, Messages, Safari history, backups, the privacy database.",
  "Screen Recording": "Captures your whole screen, every window, as a stream or stills.",
  Accessibility: "Reads any window's contents and sends synthetic keystrokes/clicks — full view and control of the Mac.",
  "Input Monitoring": "Observes keystrokes and pointer events system-wide, even in the background.",
  "Outbound network": "Can open connections to the internet.",
  "Listens for inbound connections": "Runs a server other machines can connect to.",
  "All files (unsandboxed file access)": "Not sandboxed for files — can read/write anywhere your user can.",
  "Runs dynamically-generated code": "Can execute code it writes at runtime (JIT). Normal for browsers/Electron; broadens the attack surface.",
  "Loads unsigned libraries": "Can load code that Apple didn't sign — plugin systems use this; so does some malware.",
  "Debuggable (task port exposed)": "Another process can attach to and inspect this app's memory.",
  "USB devices": "Can talk directly to attached USB hardware.",
};

async function loadAppPicker() {
  const picker = document.querySelector("#app-picker");
  try {
    const apps = await invoke("get_installed_apps");
    picker.replaceChildren(new Option("Pick an app…", ""));
    for (const a of apps) picker.append(new Option(a, a));
    picker.onchange = () => {
      if (picker.value) inspectApp(picker.value);
    };
  } catch (err) {
    picker.replaceChildren(new Option(`couldn't list apps: ${err}`, ""));
  }
}

async function inspectApp(name) {
  const out = document.querySelector("#app-report");
  out.replaceChildren(makeSignalCard("Inspecting…", name, "checking"));
  try {
    const r = await invoke("inspect_app", { name });
    out.replaceChildren();

    out.append(
      makeSignalCard(
        `${r.name} · ${r.bundleId} · ${r.version}`,
        r.sandboxed
          ? "sandboxed — declares exactly what it needs"
          : "NOT sandboxed — can act with your full user rights",
        r.sandboxed ? "safe" : "exposed"
      )
    );

    const heading = (text) => {
      const p = document.createElement("p");
      p.className = "category-note";
      p.style.margin = "12px 0 0";
      p.textContent = text;
      out.append(p);
    };

    heading("Declared — what it's built to ask for");
    if (!r.declared.length && !r.entitlements.length) {
      out.append(makeSignalCard("Declared access", "nothing notable in the bundle", "none"));
    }
    for (const d of r.declared) {
      out.append(
        makeSignalCard(d.kind, d.reason || "(no reason given)", "exposed", null, DATA_TYPE_INFO[d.kind])
      );
    }
    for (const e of r.entitlements) {
      out.append(makeSignalCard("Entitlement", e, "exposed", null, DATA_TYPE_INFO[e]));
    }

    heading("Granted — what macOS has actually allowed");
    if (!r.tccReadable) {
      out.append(
        makeSignalCard(
          "Actual grants",
          "grant Narada Full Disk Access above to reveal this",
          "unknown"
        )
      );
    } else if (!r.tccGrants.length) {
      out.append(makeSignalCard("Actual grants", "no privacy grants recorded for this app", "none"));
    } else {
      for (const g of r.tccGrants) {
        out.append(makeSignalCard("Granted", g, g.endsWith("allowed") ? "exposed" : "safe"));
      }
    }
  } catch (err) {
    out.replaceChildren(makeSignalCard("Inspect failed", `${err}`, "unknown"));
  }
}

async function loadManagedMonitored() {
  const mdm = document.querySelector("#mdm-value");
  const prefs = document.querySelector("#managed-prefs-value");
  const sx = document.querySelector("#sysext-value");
  const sxList = document.querySelector("#sysext-list");
  const ag = document.querySelector("#mm-agents-value");
  const agList = document.querySelector("#mm-agents-list");
  const ssl = document.querySelector("#ssl-inspect-value");
  try {
    const m = await invoke("get_managed_monitored");

    mdm.textContent = m.mdmDetail;
    setCardBadge(mdm, m.mdmEnrolled ? "exposed" : "none");

    prefs.textContent = m.managedPrefDomains
      ? `${plural(m.managedPrefDomains, "setting domain")} enforced`
      : "none";
    setCardBadge(prefs, m.managedPrefDomains ? "exposed" : "none");

    sxList.replaceChildren();
    if (!m.systemExtensions.length) {
      setCard(sx, "none", "none");
    } else {
      sx.textContent = `${m.systemExtensions.length}: ${m.systemExtensions
        .map((e) => e.vendor)
        .join(", ")}`;
      setCardBadge(sx, "exposed");
      for (const e of m.systemExtensions) {
        sxList.append(
          makeSignalCard(
            e.vendor + (e.active ? "" : " (inactive)"),
            `${e.category} · ${e.bundleId}`,
            "exposed"
          )
        );
      }
    }

    agList.replaceChildren();
    if (!m.agents.length) {
      setCard(ag, "none detected", "none");
    } else {
      ag.textContent = `${m.agents.length}: ${m.agents.map((a) => a.name).join(", ")}`;
      setCardBadge(ag, "exposed");
      for (const a of m.agents) {
        agList.append(
          makeSignalCard(a.name + (a.running ? " (running)" : ""), a.detail, "exposed")
        );
      }
    }

    ssl.textContent = m.sslInspectionVendor
      ? `${m.sslInspectionVendor} root CA in the System keychain — HTTPS you send can be decrypted mid-path`
      : "no known inspection CA found";
    setCardBadge(ssl, m.sslInspectionVendor ? "exposed" : "none");
  } catch (err) {
    setCardsFailed(err, mdm, prefs, sx, ag, ssl);
  }
}

async function loadBluetoothInfo() {
  const radio = document.querySelector("#bluetooth-value");
  const devices = document.querySelector("#bluetooth-devices-value");
  try {
    const bt = await invoke("get_bluetooth_info");
    setCard(
      radio,
      (bt.poweredOn ? "on" : "off") +
        (bt.controllerAddress ? ` · ${bt.controllerAddress}` : ""),
      bt.poweredOn || bt.controllerAddress ? "exposed" : "none"
    );
    if (!bt.deviceCount) {
      setCard(devices, "none", "none");
    } else {
      const more = bt.deviceCount > bt.deviceNames.length ? ", …" : "";
      setCard(devices, `${bt.deviceCount}: ${bt.deviceNames.join(", ")}${more}`, "exposed");
    }
  } catch (err) {
    setCardsFailed(err, radio, devices);
  }
}

// Hide any [data-platforms] element whose list doesn't include the current
// OS — so an iOS build doesn't render an empty "Nearby Wireless" section,
// and a desktop build doesn't show the Android-only Keyboard/IME card. Runs
// once, before the signals load. Also swaps the couple of labels whose
// wording is platform-specific.
async function applyPlatformVisibility() {
  let os = "macos";
  try {
    os = await invoke("get_platform");
  } catch {
    // command missing (shouldn't happen) — leave everything visible
  }
  document.body.dataset.os = os;

  for (const el of document.querySelectorAll("[data-platforms]")) {
    el.hidden = !el.dataset.platforms.split(/\s+/).includes(os);
  }

  if (os === "android") {
    const label = document.querySelector("#process-label");
    if (label) {
      label.textContent =
        "Your app's own processes (since Android 7, apps can't see the rest)";
    }
  }
}

// Every data signal, re-runnable. The "Re-scan" button in the header calls
// this; so does the initial load. Permission *toggles* are wired once in
// initPermissions() and not re-wired here — we only refresh their status.
function runSignals() {
  loadTimezone();
  loadSystemInfo();
  loadBatteryStatus();
  loadCpuCoreCount();
  loadLocalIp();
  loadVpnProxy();
  showScreenInfo();
  showLocaleInfo();
  loadOsVersion();
  loadUptime();
  loadMemoryInfo();
  loadDiskInfo();
  loadCpuArchitecture();
  showUserAgent();
  showMediaPreferences();
  showFingerprint().catch((err) =>
    setCardsFailed(err, document.querySelector("#fingerprint-value"))
  );
  showWebrtcLocalIp();
  showBatteryApiAvailability();
  loadRunningProcesses();
  loadLocalAi();
  loadAiClients();
  loadRemoteAccess();
  loadCloudSync();
  loadManagedMonitored();
  loadAppPicker();
  loadClipboard();
  loadWifiInfo();
  loadBluetoothInfo();
  loadInstalledFonts();
  loadCookieMetadata();
  loadKeyboards();
  refreshAllPermissionStatuses();
}

window.addEventListener("DOMContentLoaded", async () => {
  document.querySelector("#rescan-btn").addEventListener("click", runSignals);
  await applyPlatformVisibility(); // hide non-applicable sections first
  if (!document.querySelector(".permissions").hidden) initPermissions();
  runSignals();
});
