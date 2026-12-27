#!/usr/bin/env node
// Validate a Langception Translation Pack folder.
//   node validate_pack.mjs <pack-folder>
// Exit 1 when an error is found. Warnings never fail the build; they belong in the report.
import fs from "node:fs";
import path from "node:path";

const dir = process.argv[2];
if (!dir) {
  console.error("usage: node validate_pack.mjs <pack-folder>");
  process.exit(2);
}
const read = (p) => fs.readFileSync(p, "utf8");
const exists = (p) => fs.existsSync(p);
const errors = [];
const warnings = [];
const err = (m) => errors.push(m);
const warn = (m) => warnings.push(m);

// ---- pack.json ----
const manifestPath = path.join(dir, "pack.json");
let manifest = {};
if (!exists(manifestPath)) err("pack.json is missing");
else {
  try {
    manifest = JSON.parse(read(manifestPath));
  } catch (e) {
    err(`pack.json does not parse: ${e.message}`);
  }
  for (const k of ["id", "name", "source_lang", "target_lang", "style"]) if (!(k in manifest)) err(`pack.json lacks "${k}"`);
  if (manifest.id && path.basename(dir) !== manifest.id) err(`pack.json id "${manifest.id}" differs from folder name "${path.basename(dir)}"`);
  for (const stem of Object.keys(manifest.chapters || {})) if (!exists(path.join(dir, `${stem}.jsonl`))) warn(`pack.json describes chapter "${stem}" but ${stem}.jsonl is missing`);
}
const genderless = manifest.style && manifest.style.genderless === true;
const cast = manifest.cast || {};

// ---- glossary.json ----
const glossaryPath = path.join(dir, "glossary.json");
let glossary = {};
if (exists(glossaryPath)) {
  try {
    glossary = JSON.parse(read(glossaryPath));
  } catch (e) {
    err(`glossary.json does not parse: ${e.message}`);
  }
  for (const [k, v] of Object.entries(glossary)) if (typeof v !== "string" || !v.trim()) err(`glossary.json: "${k}" has no Thai`);
} else warn("glossary.json is missing: no name consistency was checked");

// ---- helpers ----
const hasThai = (s) => /[\u0E00-\u0E7F]/.test(s);
const HOMOGLYPH = /[\u0400-\u04FF\u0370-\u03FF\uFF21-\uFF3A\uFF41-\uFF5A]/;
// คะ counts only at the end of a clause; จ้า must not be part of เจ้า (you, lord)
const GENDERED = /ครับ|ค่ะ|นะครับ|นะคะ|(?<!เ)จ้า|จ้ะ|คะ(?=\s|$|[!?…,.])|ผม|หนู/g;
const MALE = /ครับ|ผม|นะครับ/g;
const FEMALE = /ค่ะ|ดิฉัน|นะคะ|คะ(?=\s|$|[!?…,.])/g;
const body = (s) => s.normalize("NFKC").toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();
const terminal = (s) => {
  const t = s.normalize("NFKC").trim().replace(/[^.!?…"')\]]{0,3}$/, "").replace(/["')\]]*$/, "").match(/([.!?…]+)$/);
  if (!t) return "n";
  if (t[1].includes("?")) return "q";
  if (t[1].includes("!")) return "x";
  if (t[1].includes("…") || t[1].includes("..")) return "e";
  return "d";
};
const wordIn = (name, text) => new RegExp(`(^|[^A-Za-z0-9])${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}($|[^A-Za-z0-9])`).test(text);
const latinWords = (s) => (s.match(/[A-Za-z]{3,}/g) || []);
const found = (re, s) => [...s.matchAll(re)].map((m) => m[0]);

// ---- lines ----
const files = exists(dir) ? fs.readdirSync(dir).filter((f) => f.endsWith(".jsonl")).sort() : [];
if (!files.length) err("no *.jsonl chapter files in the folder");
const byKey = new Map();
const summary = [];
const speakers = new Map();
let total = 0;
let genderHits = 0;
let homoglyphHits = 0;
let dotEnd = 0;
let tiny = 0;
const glossaryMiss = new Map();
const castMiss = new Map();
const leftover = [];
const untranslated = [];

for (const f of files) {
  const lines = read(path.join(dir, f)).split(/\r?\n/);
  let n = 0;
  lines.forEach((line, idx) => {
    const at = `${f}:${idx + 1}`;
    if (!line.trim()) return;
    let e;
    try {
      e = JSON.parse(line);
    } catch (x) {
      err(`${at} does not parse: ${x.message}`);
      return;
    }
    n++;
    total++;
    if (typeof e.en !== "string" || !e.en.trim() || typeof e.th !== "string" || !e.th.trim()) {
      err(`${at} needs non-empty string "en" and "th"`);
      return;
    }
    if (HOMOGLYPH.test(e.en)) {
      homoglyphHits++;
      if (homoglyphHits <= 5) err(`${at} homoglyph in en: ${JSON.stringify(e.en.slice(0, 60))}`);
    }
    if (/[A-Za-z]{2,}/.test(e.en) && !hasThai(e.th)) {
      if (e.th.trim() === e.en.trim()) {
        if (untranslated.length < 8) untranslated.push(`${at} left untranslated on purpose? ${JSON.stringify(e.th)}`);
      } else err(`${at} th has no Thai: ${JSON.stringify(e.th)}`);
    }
    if (genderless && GENDERED.test(e.th)) {
      GENDERED.lastIndex = 0;
      genderHits++;
      if (genderHits <= 5) err(`${at} gendered wording under style.genderless: ${JSON.stringify(e.th.slice(0, 60))}`);
    }
    if (/[.!?]$/.test(e.th.trim())) dotEnd++;
    if (e.en.replace(/[^A-Za-z]/g, "").length < 3) tiny++;
    for (const w of latinWords(e.th)) if (!latinWords(e.en).includes(w) && leftover.length < 8) leftover.push(`${at} Latin word "${w}" not in en`);
    for (const [name, thai] of Object.entries(glossary)) {
      if (!wordIn(name, e.en) || e.th.includes(thai)) continue;
      const k = `${name} -> ${thai}`;
      if (!glossaryMiss.has(k)) glossaryMiss.set(k, []);
      const arr = glossaryMiss.get(k);
      if (arr.length < 3) arr.push(at);
      else if (arr.length === 3) arr.push("…");
    }
    if (e.speaker) {
      const st = speakers.get(e.speaker) || { lines: 0, m: 0, f: 0 };
      st.lines++;
      if (MALE.test(e.th)) st.m++;
      if (FEMALE.test(e.th)) st.f++;
      speakers.set(e.speaker, st);
      const g = cast[e.speaker];
      const wrong = g === "m" ? found(FEMALE, e.th) : g === "f" ? found(MALE, e.th) : [];
      if (wrong.length) {
        if (!castMiss.has(e.speaker)) castMiss.set(e.speaker, []);
        const arr = castMiss.get(e.speaker);
        if (arr.length < 3) arr.push(`${at} [${g}] ${wrong.join(",")} | ${e.th.slice(0, 40)}`);
      }
    }
    const key = `${body(e.en)}\u0001${terminal(e.en)}`;
    if (!byKey.has(key)) byKey.set(key, new Map());
    const m = byKey.get(key);
    m.set(e.th, (m.get(e.th) || 0) + 1);
  });
  summary.push({ file: f, lines: n });
}

// repeated English with different Thai: the app shows the first occurrence in file order
const conflicts = [...byKey.entries()].filter(([, m]) => m.size > 1);
if (conflicts.length) {
  warn(`${conflicts.length} English lines have more than one Thai translation. The app shows the first one in file order.`);
  for (const [k, m] of conflicts.slice(0, 6)) warn(`    ${JSON.stringify(k.split("\u0001")[0].slice(0, 50))} -> ${[...m.keys()].map((t) => JSON.stringify(t.slice(0, 24))).join(" | ")}`);
}
// a line that ignores the pack glossary cannot be re-spelled and is inconsistent: review it
for (const [k, ats] of glossaryMiss) {
  warn(`glossary: lines with "${k.split(" -> ")[0]}" whose th lacks ${k.split(" -> ")[1]} (first: ${ats.join(", ")}). Fix the line, or drop a common-word name from glossary.json.`);
}
for (const [s, ats] of castMiss) warn(`cast: "${s}" is ${cast[s]} but has ${ats.length >= 4 ? "4+" : ats.length} lines with the other gender's wording, e.g. ${ats[0]}`);
const mixed = [...speakers].filter(([, s]) => s.m > 0 && s.f > 0);
for (const [s, st] of mixed) warn(`speaker "${s}" uses male wording in ${st.m} lines and female wording in ${st.f} lines`);
const uncast = [...speakers].filter(([s]) => !cast[s]).map(([s, st]) => `${s}(${st.lines})`);
if (uncast.length) warn(`speakers with no entry in pack.json cast: ${uncast.slice(0, 12).join(", ")}${uncast.length > 12 ? ` … +${uncast.length - 12}` : ""}`);
if (dotEnd) warn(`${dotEnd} Thai lines end with . ! or ?`);
if (tiny) warn(`${tiny} English lines are under 3 letters (exact match only in the app)`);
for (const l of leftover) warn(l);
for (const u of untranslated) warn(u);

// ---- report ----
console.log(`pack ${manifest.id ?? path.basename(dir)}: ${files.length} chapter file(s), ${total} lines, ${byKey.size} distinct lookup keys`);
for (const s of summary) console.log(`  ${s.file.padEnd(20)} ${s.lines} lines`);
console.log(`glossary: ${Object.keys(glossary).length} entries | cast: ${Object.keys(cast).length} speakers | genderless: ${genderless} | homoglyphs in en: ${homoglyphHits} | gendered lines: ${genderHits}`);
for (const w of warnings) console.log(`  warn  ${w}`);
for (const e of errors.slice(0, 40)) console.log(`  ERROR ${e}`);
if (errors.length > 40) console.log(`  … and ${errors.length - 40} more errors`);
console.log(errors.length ? `FAILED: ${errors.length} error(s), ${warnings.length} warning(s)` : `OK: 0 errors, ${warnings.length} warning(s)`);
process.exit(errors.length ? 1 : 0);
