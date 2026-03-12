#!/usr/bin/env node

/**
 * Build script: compiles the Rust crate to wasm32 and runs wasm-bindgen
 * to generate JS/TS bindings in packages/dfu-webusb/src/generated/.
 *
 * Requirements:
 *   - wasm-bindgen CLI version must be exactly 0.2.114 (matching Cargo.lock)
 *   - Rust toolchain with wasm32-unknown-unknown target installed
 */

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { dirname, resolve, join } from "node:path";
import { mkdirSync, existsSync } from "node:fs";
import { homedir } from "node:os";

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);
const ROOT = resolve(__dirname, "..");

const REQUIRED_VERSION = "0.2.114";
const OUT_DIR = resolve(ROOT, "packages/dfu-webusb/src/generated");

// Resolve the cargo target directory via `cargo metadata` so the script
// works regardless of global or per-project target-dir overrides.
function getCargoTargetDir() {
  const meta = execFileSync("cargo", ["metadata", "--format-version", "1"], {
    cwd: ROOT,
    encoding: "utf-8",
    stdio: ["pipe", "pipe", "inherit"],
  });
  return JSON.parse(meta).target_directory;
}

const WASM_ARTIFACT = resolve(
  getCargoTargetDir(),
  "wasm32-unknown-unknown/release/dfu_webusb.wasm",
);

// Resolve wasm-bindgen binary: check PATH first, then ~/.cargo/bin
function findWasmBindgen() {
  // Try PATH first
  try {
    execFileSync("wasm-bindgen", ["--version"], { encoding: "utf-8" });
    return "wasm-bindgen";
  } catch {
    // Fall through
  }
  // Try ~/.cargo/bin
  const cargoBin = join(homedir(), ".cargo", "bin", "wasm-bindgen");
  if (existsSync(cargoBin)) {
    return cargoBin;
  }
  return null;
}

const WASM_BINDGEN = findWasmBindgen();

function run(cmd, args, opts = {}) {
  console.log(`> ${cmd} ${args.join(" ")}`);
  execFileSync(cmd, args, {
    cwd: ROOT,
    stdio: "inherit",
    ...opts,
  });
}

// 1. Verify wasm-bindgen CLI version
if (!WASM_BINDGEN) {
  console.error(
    "ERROR: wasm-bindgen CLI not found. Install with: cargo install wasm-bindgen-cli --version 0.2.114 --locked",
  );
  process.exit(1);
}

let versionOutput;
try {
  versionOutput = execFileSync(WASM_BINDGEN, ["--version"], {
    encoding: "utf-8",
  }).trim();
} catch {
  console.error(
    "ERROR: wasm-bindgen CLI not found. Install with: cargo install wasm-bindgen-cli --version 0.2.114 --locked",
  );
  process.exit(1);
}

// wasm-bindgen --version outputs "wasm-bindgen 0.2.114"
const installedVersion = versionOutput.replace("wasm-bindgen ", "").trim();
if (installedVersion !== REQUIRED_VERSION) {
  console.error(
    `ERROR: wasm-bindgen version mismatch. Expected ${REQUIRED_VERSION}, got ${installedVersion}.`,
  );
  console.error(
    `Install the correct version: cargo install wasm-bindgen-cli --version ${REQUIRED_VERSION} --locked`,
  );
  process.exit(1);
}
console.log(`wasm-bindgen CLI version: ${installedVersion}`);

// 2. Build the Rust crate for wasm32
run("cargo", [
  "build",
  "--release",
  "--target",
  "wasm32-unknown-unknown",
]);

// 3. Ensure output directory exists
mkdirSync(OUT_DIR, { recursive: true });

// 4. Run wasm-bindgen to generate JS/TS bindings
run(WASM_BINDGEN, [
  "--target",
  "web",
  "--out-dir",
  OUT_DIR,
  WASM_ARTIFACT,
]);

console.log(`\nwasm-bindgen output written to ${OUT_DIR}`);
