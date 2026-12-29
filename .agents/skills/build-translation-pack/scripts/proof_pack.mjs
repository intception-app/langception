#!/usr/bin/env node
// Proofread a Langception Translation Pack: one self-contained offline HTML with
// every JSONL line as side-by-side EN | TH, grouped pack > chapter > part.
//   node proof_pack.mjs <pack-folder> [--out <file>]
// Writes only the output file (default <tmp>/<pack-id>-proof.html), never the pack folder.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const usage = () => {
  console.error("usage: node proof_pack.mjs <pack-folder> [--out <file>]");
  process.exit(2);
};

// ---- args ----
const argv = process.argv.slice(2);
const dir = argv[0];
let outArg = null;
for (let i = 1; i < argv.length; i++) if (argv[i] === "--out") outArg = argv[++i];
if (!dir || (argv.includes("--out") && !outArg)) usage();
if (!fs.existsSync(dir) || !fs.statSync(dir).isDirectory()) {
  console.error(`not a folder: ${path.resolve(dir)}`);
  process.exit(1);
}

// ---- pack.json ----
const manifestPath = path.join(dir, "pack.json");
if (!fs.existsSync(manifestPath)) {
  console.error(`pack.json is missing in ${path.resolve(dir)}`);
  process.exit(1);
}
let manifest;
try {
  manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
} catch (e) {
  console.error(`pack.json does not parse: ${e.message}`);
  process.exit(1);
}

// ---- output path (never inside the pack folder) ----
const out = path.resolve(outArg || path.join(os.tmpdir(), `${manifest.id || path.basename(path.resolve(dir))}-proof.html`));
const dirAbs = path.resolve(dir);
if (out === dirAbs || out.startsWith(dirAbs + path.sep)) {
  console.error(`refusing to write into the pack folder: ${out}`);
  process.exit(1);
}

// ---- chapters ----
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
const files = fs.readdirSync(dir).filter((f) => f.endsWith(".jsonl")).sort((a, b) => collator.compare(a, b));
if (!files.length) {
  console.error(`no *.jsonl chapter files in ${path.resolve(dir)}`);
  process.exit(1);
}
const read = (p) => fs.readFileSync(p, "utf8");
const chapters = [];
let total = 0;
for (const f of files) {
  const stem = f.replace(/\.jsonl$/, "");
  const meta = (manifest.chapters && manifest.chapters[stem]) || {};
  const lines = [];
  read(path.join(dir, f)).split(/\r?\n/).forEach((line, idx) => {
    if (!line.trim()) return;
    let e;
    try {
      e = JSON.parse(line);
    } catch (x) {
      console.error(`${f}:${idx + 1} does not parse: ${x.message}`);
      process.exit(1);
    }
    lines.push(e);
    total++;
  });
  chapters.push({ stem, title_en: meta.title_en, title_th: meta.title_th, subtitle_en: meta.subtitle_en, subtitle_th: meta.subtitle_th, game_version: meta.game_version, lines });
}
const counted = chapters.reduce((n, c) => n + c.lines.length, 0);
if (counted !== total) {
  console.error(`internal count mismatch: read ${total} lines but embedded ${counted}`);
  process.exit(1);
}

// ---- html ----
const escHtml = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const blob = {
  pack: { id: manifest.id, name: manifest.name, version: manifest.version, source_lang: manifest.source_lang, target_lang: manifest.target_lang },
  cast: manifest.cast || {},
  total,
  generated: new Date().toISOString(),
  chapters,
};
// every "<" becomes \u003C, so "</script>" inside translated text cannot break out of the tag
const blobJson = JSON.stringify(blob).replace(/</g, "\\u003C");
const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escHtml((manifest.name || manifest.id || "pack") + " — proof")}</title>
<style>
* { box-sizing: border-box; }
[hidden] { display: none !important; }
html { scroll-behavior: smooth; }
body { margin: 0; font: 14px/1.5 system-ui, "Segoe UI", Tahoma, sans-serif; color: #2b2b2b; background: #fff; }
header { padding: 1.2em 1.5em .4em; }
h1 { margin: 0; font-size: 1.4em; }
.sub { color: #888; margin: .2em 0 0; font-size: .85em; }
nav { position: sticky; top: 0; z-index: 5; background: #fff; border-bottom: 1px solid #e2e2e2; padding: .5em 1.5em .6em; display: flex; flex-wrap: wrap; gap: .45em; align-items: center; }
nav .c { border: 1px solid #ddd; background: #fafafa; border-radius: 6px; padding: .22em .55em; font: inherit; font-size: .8em; cursor: pointer; color: #444; }
nav .c:hover { background: #efefef; }
nav .c .t { color: #888; max-width: 15em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; display: inline-block; vertical-align: bottom; }
nav .c i { font-style: normal; color: #aaa; margin-left: .3em; font-size: .92em; }
#q { font: inherit; flex: 1 1 15em; max-width: 22em; padding: .28em .6em; border: 1px solid #ddd; border-radius: 6px; }
#count { color: #888; font-size: .8em; white-space: nowrap; }
main { padding: 0 1.5em 4em; }
.ch { border-top: 1px solid #e2e2e2; margin-top: 1.6em; padding-top: .7em; scroll-margin-top: 4.5em; }
.ch > h2 { margin: 0; font-size: 1.12em; }
.ch > h2 .stem { color: #999; font-weight: 400; font-size: .78em; margin-right: .5em; }
.ct { color: #555; margin: .12em 0 0; }
.cv { color: #999; margin: .12em 0 .4em; font-size: .82em; }
.grp h3 { margin: 1.1em 0 .3em; font-size: .82em; color: #777; text-transform: uppercase; letter-spacing: .06em; border-bottom: 1px solid #eee; padding-bottom: .2em; }
.row { display: grid; grid-template-columns: 3.2em 10.5em 1fr 1fr; gap: 0 1.1em; padding: .3em .2em; border-bottom: 1px solid #f2f2f2; }
.grp .row:nth-child(even) { background: #fafafa; }
.idx { color: #bbb; font-size: .75em; text-align: right; padding-top: .3em; font-variant-numeric: tabular-nums; }
.meta { display: flex; flex-direction: column; align-items: flex-start; gap: .28em; padding-top: .18em; min-width: 0; }
.spk { background: #f0f0f0; border-radius: 4px; padding: .08em .45em; font-size: .76em; color: #444; max-width: 100%; overflow-wrap: anywhere; }
.g { display: inline-block; min-width: 1.1em; text-align: center; border-radius: 999px; color: #fff; font-size: .8em; padding: .02em .3em; margin-left: .3em; font-weight: 600; }
.g-m { background: #6e8fb0; }
.g-f { background: #b07f9d; }
.ty { font-size: .64em; text-transform: uppercase; letter-spacing: .07em; color: #999; border: 1px solid #e3e3e3; border-radius: 3px; padding: .06em .4em; }
.en, .th { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; min-width: 0; }
</style>
</head>
<body>
<div id="app"></div>
<script type="application/json" id="data">${blobJson}</script>
<script>
const DATA = JSON.parse(document.getElementById("data").textContent);
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const rowsHtml = (lines) => lines.map(rowHtml).join("");
function rowHtml(l) {
  let meta = "";
  if (l.speaker) {
    const g = DATA.cast[l.speaker];
    meta += '<span class="spk">' + esc(l.speaker) + (g === "m" || g === "f" ? '<b class="g g-' + g + '">' + g + '</b>' : "") + '</span>';
  }
  if (l.type && l.type !== "dialog") meta += '<span class="ty">' + esc(l.type) + '</span>';
  const s = ((l.en || "") + "\\n" + (l.th || "") + "\\n" + (l.speaker || "")).toLowerCase();
  return '<div class="row" data-s="' + esc(s) + '"><span class="idx">' + l.i + '</span><span class="meta">' + meta + '</span><p class="en">' + esc(l.en) + '</p><p class="th">' + esc(l.th) + '</p></div>';
}
const h = [];
h.push('<header><h1>' + esc(DATA.pack.name || DATA.pack.id) + '</h1><p class="sub">pack ' + esc(DATA.pack.id || "?") + ' · version ' + esc(DATA.pack.version || "?") + ' · ' + DATA.total + ' lines · ' + esc(DATA.pack.source_lang || "en") + ' → ' + esc(DATA.pack.target_lang || "th") + ' · generated ' + esc(DATA.generated) + '</p></header>');
h.push('<nav><input id="q" type="search" placeholder="Search EN / TH / speaker" autocomplete="off"><span id="count"></span>');
for (const ch of DATA.chapters) h.push('<button class="c" data-t="' + esc(ch.stem) + '"><b>' + esc(ch.stem) + '</b> <span class="t">' + esc(ch.title_en || "") + '</span><i>' + ch.lines.length + '</i></button>');
h.push('</nav><main>');
for (const ch of DATA.chapters) {
  h.push('<section class="ch" id="' + esc(ch.stem) + '"><h2><span class="stem">' + esc(ch.stem) + '</span>' + esc(ch.title_en || ch.stem) + '</h2>');
  if (ch.title_th) h.push('<p class="ct">' + esc(ch.title_th) + '</p>');
  const cv = [];
  if (ch.game_version) cv.push('v' + esc(ch.game_version));
  if (ch.subtitle_en) cv.push(esc(ch.subtitle_en));
  if (ch.subtitle_th) cv.push(esc(ch.subtitle_th));
  if (cv.length) h.push('<p class="cv">' + cv.join(' · ') + '</p>');
  const open = [];
  const parts = new Map();
  ch.lines.forEach((l, i) => {
    l.i = i + 1;
    if (l.part === undefined) open.push(l);
    else {
      if (!parts.has(l.part)) parts.set(l.part, []);
      parts.get(l.part).push(l);
    }
  });
  if (parts.size) {
    if (open.length) h.push('<div class="grp"><h3>Opening</h3>' + rowsHtml(open) + '</div>');
    for (const p of [...parts.keys()].sort((a, b) => a - b)) h.push('<div class="grp"><h3>Part ' + esc(p) + '</h3>' + rowsHtml(parts.get(p)) + '</div>');
  } else {
    h.push('<div class="grp">' + rowsHtml(open) + '</div>');
  }
  h.push('</section>');
}
h.push('</main>');
document.getElementById("app").innerHTML = h.join("");
const q = document.getElementById("q");
const count = document.getElementById("count");
const chEls = [...document.querySelectorAll("main section.ch")];
const btns = [...document.querySelectorAll("nav button.c")];
const allRows = [...document.querySelectorAll("main .row")];
function runSearch() {
  const s = q.value.trim().toLowerCase();
  let hits = 0;
  chEls.forEach((ch, ci) => {
    let c = 0;
    for (const r of ch.querySelectorAll(".row")) {
      const m = !s || r.dataset.s.indexOf(s) >= 0;
      r.hidden = !m;
      if (m) c++;
    }
    hits += c;
    if (btns[ci]) btns[ci].querySelector("i").textContent = c;
    for (const grp of ch.querySelectorAll(".grp")) grp.hidden = !grp.querySelector(".row:not([hidden])");
    ch.hidden = c === 0;
  });
  count.textContent = s ? hits + " / " + allRows.length + " lines" : allRows.length + " lines";
}
q.addEventListener("input", runSearch);
for (const b of btns) b.addEventListener("click", () => {
  const t = document.getElementById(b.getAttribute("data-t"));
  if (t) t.scrollIntoView();
});
runSearch();
</script>
</body>
</html>
`;

// ---- write ----
fs.writeFileSync(out, html, "utf8");
console.log(`pack ${manifest.id ?? path.basename(dir)}: ${files.length} chapter file(s), ${total} lines`);
for (const c of chapters) console.log(`  ${c.stem.padEnd(20)} ${c.lines.length} lines`);
console.log(out);
