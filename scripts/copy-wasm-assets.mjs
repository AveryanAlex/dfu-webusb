#!/usr/bin/env node

/**
 * Post-build script: copies wasm binary, JS glue, and generated .d.ts files
 * from packages/dfu-webusb/src/generated/ into packages/dfu-webusb/dist/generated/
 * so they are included in the published package tarball.
 */

import { fileURLToPath } from "node:url";
import { dirname, resolve, join } from "node:path";
import { mkdirSync, readdirSync, copyFileSync, existsSync } from "node:fs";

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);
const ROOT = resolve(__dirname, "..");

const SRC_GENERATED = resolve(ROOT, "packages/dfu-webusb/src/generated");
const DIST_GENERATED = resolve(ROOT, "packages/dfu-webusb/dist/generated");

// Extensions to copy (wasm binary + JS glue + TypeScript declarations)
const COPY_EXTENSIONS = [".wasm", ".js", ".d.ts"];

if (!existsSync(SRC_GENERATED)) {
  console.error(
    `ERROR: Source directory does not exist: ${SRC_GENERATED}`,
  );
  console.error("Run build:wasm first to generate wasm-bindgen output.");
  process.exit(1);
}

mkdirSync(DIST_GENERATED, { recursive: true });

const files = readdirSync(SRC_GENERATED);
let copied = 0;

for (const file of files) {
  if (COPY_EXTENSIONS.some((ext) => file.endsWith(ext))) {
    const src = join(SRC_GENERATED, file);
    const dest = join(DIST_GENERATED, file);
    copyFileSync(src, dest);
    console.log(`Copied: ${file}`);
    copied++;
  }
}

// Verify the wasm binary was copied
const wasmFiles = readdirSync(DIST_GENERATED).filter((f) =>
  f.endsWith(".wasm"),
);
if (wasmFiles.length === 0) {
  console.error(
    "ERROR: No .wasm file found in dist/generated/ after copy. Build may have failed.",
  );
  process.exit(1);
}

console.log(
  `\nCopied ${copied} file(s) to ${DIST_GENERATED}`,
);
