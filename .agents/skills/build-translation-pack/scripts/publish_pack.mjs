#!/usr/bin/env node
// Publish a Langception Translation Pack: one zip and one catalog entry under
// translation-pack-releases/ in the repository that holds the pack folder
// (a clone of intception-app/translation-packs).
//   node publish_pack.mjs <pack-folder> [--dry-run]
// Exit 1 when nothing was published. --dry-run prints the report and writes nothing.
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import crypto from "node:crypto";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const dryRun = args.includes("--dry-run");
const [folder, ...extra] = args.filter((a) => a !== "--dry-run");
if (!folder || extra.length || folder.startsWith("-")) {
  console.error("usage: node publish_pack.mjs <pack-folder> [--dry-run]");
  process.exit(2);
}
const dir = path.resolve(folder);
const fail = (m) => {
  console.error(`FAILED: ${m}. Nothing was published.`);
  process.exit(1);
};

// ---- 1. validate ----
const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const check = spawnSync(process.execPath, [path.join(scriptDir, "validate_pack.mjs"), dir], { stdio: "inherit" });
if (check.status !== 0) fail(`validate_pack.mjs did not pass (exit ${check.status ?? check.error?.code})`);

// ---- the repo root, from the pack folder: a pack publishes into the repository that holds it ----
let root = dir;
while (!fs.existsSync(path.join(root, ".git"))) {
  if (path.dirname(root) === root) fail(`${dir} is not inside a git repository. A pack publishes into a clone of intception-app/translation-packs that holds its folder.`);
  root = path.dirname(root);
}
// The working folders live in the app repository, but a pack published there
// lands in a catalog the app never reads; its catalog moved to its own repo.
if (fs.existsSync(path.join(root, "src-tauri", "tauri.conf.json"))) {
  fail(`${root} is the Langception app repository. Put the pack folder in a clone of intception-app/translation-packs and publish from there.`);
}
const releases = path.join(root, "translation-pack-releases");
const catalogPath = path.join(releases, "catalog.json");

// ---- 2. pack.json: the fields the catalog copies ----
const ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const WINDOWS_RESERVED_ID = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/;
const VERSION = /^(\d+)\.(\d+)\.(\d+)$/;
const errors = [];
const err = (m) => errors.push(m);
const isText = (v) => typeof v === "string" && v.trim() !== "";
const manifest = JSON.parse(fs.readFileSync(path.join(dir, "pack.json"), "utf8"));
const { id, name, version } = manifest;
if (!isText(id)) err('pack.json "id" must be non-empty text');
else if (!ID.test(id)) err(`pack.json id "${id}" is not lowercase letters and digits joined by "-"`);
else if (WINDOWS_RESERVED_ID.test(id)) err(`pack.json id "${id}" is a folder name Windows reserves. Use another name.`);
else if (id !== path.basename(dir)) err(`pack.json id "${id}" differs from folder name "${path.basename(dir)}"`);
if (!isText(name)) err('pack.json "name" must be non-empty text');
if (!isText(version)) err('pack.json "version" must be non-empty text');
else if (!VERSION.test(version)) err(`pack.json version "${version}" is not X.Y.Z`);
for (const k of ["exe", "source_lang"]) if (manifest[k] != null && typeof manifest[k] !== "string") err(`pack.json "${k}" is not text`);

// ---- 3. the zip ----
const files = fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
for (const f of files) {
  // the installer writes each pinned name into one directory and refuses the rest
  if (!f.isFile()) err(`"${f.name}" is not a file. A pack folder is flat.`);
  else if (f.name.startsWith(".") || /[\\/:]/.test(f.name)) err(`"${f.name}" cannot be installed: no leading "." and no "/", "\\" or ":" in a file name`);
}
if (!files.some((f) => f.name === "pack.json")) err("pack.json is missing under that exact name");
for (const e of errors) console.error(`  ERROR ${e}`);
if (errors.length) fail(`${errors.length} error(s)`);
const contents = files.map((f) => ({ name: f.name, data: fs.readFileSync(path.join(dir, f.name)) }));

// The plain PKWARE APPNOTE 4.3 layout, which the app's `zip` crate reads: per file
// a local header and its deflated data, then the central directory, then the end record.
// No file mtime goes in, so the same pack on the same zlib publishes as the same bytes.
const DOS_TIME = 0;
const DOS_DATE = 0x21; // 1980-01-01, the first date the field can hold
const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
const crc32 = (data) => {
  let c = 0xffffffff;
  for (const b of data) c = CRC_TABLE[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
};
const u16 = (n) => {
  const b = Buffer.alloc(2);
  b.writeUInt16LE(n);
  return b;
};
const u32 = (n) => {
  const b = Buffer.alloc(4);
  b.writeUInt32LE(n);
  return b;
};
const zip = (entries) => {
  const locals = [];
  const centrals = [];
  let offset = 0;
  for (const { name: entryName, data } of entries) {
    const nameBytes = Buffer.from(entryName, "utf8");
    const deflated = zlib.deflateRawSync(data, { level: 9 });
    const crc = crc32(data);
    // Bit 11 says the name is UTF-8. A reader that goes by the book decodes a
    // name without it as CP437, so a file named outside ASCII needs the bit.
    const flags = /^[\x00-\x7f]*$/.test(entryName) ? 0 : 0x0800;
    // both headers carry these fields in this order
    const shared = [u16(flags), u16(8), u16(DOS_TIME), u16(DOS_DATE), u32(crc), u32(deflated.length), u32(data.length), u16(nameBytes.length)];
    const local = Buffer.concat([u32(0x04034b50), u16(20), ...shared, u16(0)]);
    const central = Buffer.concat([
      u32(0x02014b50), u16(20), u16(20), ...shared,
      u16(0), u16(0), u16(0), u16(0), u32(0), // no extra field, no comment, disk 0, no attributes
      u32(offset),
    ]);
    locals.push(local, nameBytes, deflated);
    centrals.push(central, nameBytes);
    offset += local.length + nameBytes.length + deflated.length;
  }
  const directory = Buffer.concat(centrals);
  const end = Buffer.concat([u32(0x06054b50), u16(0), u16(0), u16(entries.length), u16(entries.length), u32(directory.length), u32(offset), u16(0)]);
  return Buffer.concat([...locals, directory, end]);
};
const zipBytes = zip(contents);
const zipName = `${id}-${version}.zip`;
const zipPath = path.join(releases, zipName);

// ---- 4. one pin per file: the app verifies each before anything lands ----
const sha256 = (data) => crypto.createHash("sha256").update(data).digest("hex");
const pins = contents.map((f) => ({ name: f.name, sha256: sha256(f.data), size: f.data.length }));

// ---- 5. the catalog ----
const entry = {
  id,
  name,
  version,
  ...(typeof manifest.exe === "string" ? { exe: manifest.exe } : {}),
  ...(typeof manifest.source_lang === "string" ? { source_lang: manifest.source_lang } : {}),
  url: `https://raw.githubusercontent.com/intception-app/translation-packs/main/translation-pack-releases/${zipName}`,
  size_bytes: zipBytes.length,
  files: pins,
};
let catalog = { schema: 1, packs: [] };
if (fs.existsSync(catalogPath)) {
  try {
    catalog = JSON.parse(fs.readFileSync(catalogPath, "utf8"));
  } catch (e) {
    fail(`translation-pack-releases/catalog.json does not parse: ${e.message}`);
  }
  if (catalog?.schema !== 1 || !Array.isArray(catalog.packs) || catalog.packs.some((p) => typeof p?.id !== "string")) {
    fail("translation-pack-releases/catalog.json is not a schema 1 catalog");
  }
}

// ---- 6. against the entry already in the catalog ----
const triple = (v) => VERSION.exec(v)?.slice(1).map(Number) ?? null;
const compare = (a, b) => {
  for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] - b[i];
  return 0;
};
const pin = (f) => `${f.name}\u0000${f.sha256}\u0000${f.size}`;
const samePins = (a, b) => Array.isArray(b) && a.length === b.length && a.every((f) => b.some((g) => pin(g) === pin(f)));
const old = catalog.packs.find((p) => p.id === id);
if (old) {
  const before = triple(old.version);
  if (!before) fail(`catalog.json has "${id}" at version "${old.version}", which is not X.Y.Z`);
  const order = compare(triple(version), before);
  if (order < 0) fail(`version ${version} is lower than ${old.version}, already in catalog.json. Set it back or higher.`);
  // A version names one set of files. An app holding the previous catalog
  // downloads this zip and checks it against the old pins, and fails.
  if (order === 0 && !samePins(pins, old.files)) fail(`version ${version} is already in catalog.json with other files. Bump the version in pack.json.`);
}
catalog.packs = catalog.packs.filter((p) => p.id !== id).concat(entry).sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
const catalogText = `${JSON.stringify(catalog, null, 2)}\n`;

// ---- 7. the pack's older zips ----
// The one version before stays: the raw CDN caches the catalog for a few
// minutes, and an app reading the old one still names that zip.
const mine = triple(version);
const older = [];
for (const f of fs.existsSync(releases) ? fs.readdirSync(releases) : []) {
  const m = /^(.+)-(\d+\.\d+\.\d+)\.zip$/.exec(f);
  if (!m || m[1] !== id || f === zipName) continue;
  const v = triple(m[2]);
  if (compare(mine, v) > 0) older.push({ f, v });
}
older.sort((a, b) => compare(b.v, a.v));
const toDelete = older.slice(1).map((o) => path.join(releases, o.f));

// ---- write, once every check has passed ----
// Each file lands by rename, so a run that stops midway leaves the previous
// whole file in place, never a half-written one under a real name.
const write = (p, bytes) => {
  fs.writeFileSync(`${p}.tmp`, bytes);
  fs.renameSync(`${p}.tmp`, p);
};
if (!dryRun) {
  fs.mkdirSync(releases, { recursive: true });
  write(zipPath, zipBytes);
  write(catalogPath, catalogText);
  for (const p of toDelete) fs.unlinkSync(p);
}

// ---- 8. report ----
const rel = (p) => path.relative(root, p).split(path.sep).join("/");
const count = (n, noun) => `${n} ${noun}${n === 1 ? "" : "s"}`;
console.log(`pack ${id} ${version} "${name}": ${count(pins.length, "file")}, ${pins.reduce((n, f) => n + f.size, 0)} bytes`);
for (const f of pins) console.log(`  ${f.name.padEnd(20)} ${String(f.size).padStart(9)} bytes  ${f.sha256}`);
console.log(`zip ${rel(zipPath)}: ${zipBytes.length} bytes`);
console.log(`sha256 ${sha256(zipBytes)}`);
console.log(`catalog ${rel(catalogPath)}: ${count(catalog.packs.length, "pack")}`);
for (const p of toDelete) console.log(`${dryRun ? "would delete" : "deleted"} ${rel(p)}`);
if (dryRun) console.log("dry run: nothing written");
else {
  console.log(`repo ${root.split(path.sep).join("/")}`);
  console.log(`git -C "${root}" add translation-pack-releases && git -C "${root}" commit -m "translation-pack-releases: ${id} ${version}"`);
  console.log(`git -C "${root}" push`);
}
