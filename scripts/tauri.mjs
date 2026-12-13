// Runs the Tauri command-line tool. `npm run tauri -- <args>` comes through
// here, and every argument is passed on unchanged.
//
// Why it exists: Rust writes source file paths into the finished app, for its
// crash messages. On a personal computer those paths contain the home folder,
// and so the username, of whoever built it. For `build` commands we ask the
// compiler to swap those folders for neutral names. (Cargo's own setting for
// this, `trim-paths`, isn't available in stable Rust yet.)
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const env = { ...process.env };

if (args.includes("build")) {
  const home = homedir();
  const project = dirname(dirname(fileURLToPath(import.meta.url)));
  // When several folders match a path, rustc uses the last one listed, so
  // these go from the broadest to the most specific.
  const remap = [
    [home, "/home"],
    [env.CARGO_HOME ?? join(home, ".cargo"), "/cargo"],
    [project, "/narada"],
  ].map(([from, to]) => `--remap-path-prefix=${from}=${to}`);

  // CARGO_ENCODED_RUSTFLAGS separates flags with \x1f, not spaces, so folders
  // with spaces in their names work. Keep any flags that were already set.
  const existing = env.CARGO_ENCODED_RUSTFLAGS
    ? env.CARGO_ENCODED_RUSTFLAGS.split("\x1f")
    : (env.RUSTFLAGS ?? "").split(/\s+/).filter(Boolean);
  env.CARGO_ENCODED_RUSTFLAGS = [...existing, ...remap].join("\x1f");
}

const cli = createRequire(import.meta.url).resolve("@tauri-apps/cli/tauri.js");
const result = spawnSync(process.execPath, [cli, ...args], { stdio: "inherit", env });
if (result.error) console.error(result.error.message);
process.exit(result.status ?? 1);
