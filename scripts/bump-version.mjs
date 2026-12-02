import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const rawArg = process.argv[2];
if (!rawArg) {
  console.error("Usage: pnpm bump <version> (example: pnpm bump 0.2.0)");
  process.exit(1);
}

const version = rawArg.replace(/^v/, "");
if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error(`Invalid semver version: ${rawArg}`);
  process.exit(1);
}

function updateJsonVersion(relativePath) {
  const fullPath = resolve(process.cwd(), relativePath);
  const content = readFileSync(fullPath, "utf8");
  const updated = content.replace(
    /("version"\s*:\s*")[^"]+(")/,
    `$1${version}$2`
  );
  if (updated === content) {
    console.log(`Unchanged ${relativePath} (already ${version})`);
    return;
  }
  writeFileSync(fullPath, updated, "utf8");
  console.log(`Updated ${relativePath} -> ${version}`);
}

function updateCargoVersion(relativePath) {
  const fullPath = resolve(process.cwd(), relativePath);
  const content = readFileSync(fullPath, "utf8");
  const updated = content.replace(
    /(\[package\][\s\S]*?^\s*version\s*=\s*")[^"]+(")/m,
    `$1${version}$2`
  );
  if (updated === content) {
    console.log(`Unchanged ${relativePath} (already ${version})`);
    return;
  }
  writeFileSync(fullPath, updated, "utf8");
  console.log(`Updated ${relativePath} -> ${version}`);
}

updateJsonVersion("package.json");
updateJsonVersion("src-tauri/tauri.conf.json");
updateCargoVersion("src-tauri/Cargo.toml");
