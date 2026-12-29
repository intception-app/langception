#!/usr/bin/env node
// verify-langception harness — drive the REAL ui/<page>.html in a browser
// with a stubbed __TAURI__. The page is served unmodified, transformed in
// memory, and regenerated on every request so it cannot drift from the
// repo. Same shape as the per-ticket QA harnesses
// (.scratch/deferred-model-packs/qa/server.js, .scratch/autoscroll-diag/
// server.js) — this one is page-generic and self-contained, so a
// verification run never depends on a ticket's scratch dir.
//
// Run:  node tools/harness.js <settings|index|picker|overlay> [port]
// Open: http://localhost:<port>/__qa/harness.html
//
// Routes:
//   /__qa/harness.html -> ui/<page>.html transformed (stub injected before
//                         the first <script>; hrefs rewritten)
//   /__qa/<rest>       -> ui/<rest>   (page scripts + i18n/<lang>.json)
//   /ui/<rest>         -> ui/<rest>
"use strict";
const http = require("http");
const fs = require("fs");
const path = require("path");

// tools -> verify-langception -> skills -> .zcode -> repo root
const ROOT = path.resolve(__dirname, "..", "..", "..", "..");
const UI = path.join(ROOT, "ui");
const PAGE = process.argv[2] || "settings";
const PORT = Number(process.argv[3] || 8645);

if (!fs.existsSync(path.join(UI, PAGE + ".html"))) {
  console.error(`unknown page: ui/${PAGE}.html (have: settings index picker overlay)`);
  process.exit(1);
}

// The get_status shape core returns (mirrors core's StatusSnapshot; the
// settings harness proven shape). Both settings.js and main.js read this.
const STATUS = {
  running: false, paused: false, adjustMode: false, configError: null,
  warnings: [], language: "en", mode: "zones", fullscreenMonitor: null,
  monitors: [], zones: [], excludedBlocks: [], cadenceMs: 900, stabilityMs: 500,
  contextTranslations: 0, genderless: false, reading: "ocr", glossaryTerms: 0,
  hotkeys: { toggle: "F10", newZone: "F9", pause: "F8", adjust: "F7", oneShot: "F6" },
  textStyle: { fontFamily: "Inter", fontSize: 30, autoColors: false, color: "#ffffff",
    outlineWidth: 2, outlineColor: "#000000", background: true, backgroundOpacity: 70,
    coverSource: false, textAlignment: "left", textVAlignment: "center", placement: "over" },
  targetLanguage: "th", configPath: "C:/fake/config.toml", privacyEngine: null,
  firstRun: false, startWithWindows: false, settingsOnTop: false, resultsOnTop: false,
  captureVisible: false, updateCheckOnLaunch: false, lastUpdateCheck: null,
  uiLanguage: "en", profiles: [], activeProfileId: null,
  ocrEngine: "pp-ocrv6-tiny", appVersion: "0.0.0-verify", overlayVisible: false,
};

// The get_engines shape (settings.js Engines tab).
const ENGINES = {
  defaultEngine: "google", ocrEngine: "pp-ocrv6-tiny", reading: "ocr",
  rateLimitFallback: "none",
  azure: { key: "", region: "" },
  openai: { baseUrl: "", apiKey: "", model: "", temperature: 0 },
  lmstudio: { baseUrl: "", model: "", temperature: 0 },
  gemini: { apiKey: "", model: "", temperature: 0 },
  translationPrompt: "", screenReadingPrompt: "", promptPreset: "general",
};

const SETTINGS_RESPOND = {
  get_engines: ENGINES,
  get_pack_states: { managed: false, packs: [] },
  get_ocr_pack_status: [],
  list_prompt_presets: [],
  list_translation_packs: [],
  // The Translation Packs tab's two commands (translation-pack-catalog
  // tickets 02 and 03). An empty catalog and no error let the tab boot;
  // a drive seeds functions to hold a read or reject a download.
  get_translation_pack_catalog: { catalogError: null, packs: [] },
  download_translation_pack: { catalogError: null, packs: [] },
  default_prompt_texts: null,
};

const STUB = `<script>
window.__QA = {
  config: { ocrEngine: "pp-ocrv6-tiny", language: "en", uiLanguage: "en" },
  invoked: [],
  askAnswer: true,
  handlers: {},
  respond: ${JSON.stringify(PAGE === "settings" ? SETTINGS_RESPOND : {})},
};
window.__QA.respond.get_status = ${JSON.stringify(STATUS)};
window.__QA.respond.get_ui_language = "en";
window.__QA.respond.get_about = ${JSON.stringify({
  productName: "Langception", version: "0.0.0-verify",
  configPath: "C:/fake/config.toml", logsPath: "C:/fake/logs", targetLanguage: "th",
})};
window.__QA.respond.list_fonts = ["Inter", "Noto Sans Thai"];

window.__TAURI__ = {
  core: {
    invoke: (command, args) => {
      const q = window.__QA;
      q.invoked.push({ command, args: args ?? null });
      const seeded = q.respond[command];
      if (seeded !== undefined) {
        return Promise.resolve(
          typeof seeded === "function" ? seeded(args) : JSON.parse(JSON.stringify(seeded))
        );
      }
      return Promise.resolve(null);
    },
  },
  event: {
    listen: (name, handler) => {
      (window.__QA.handlers[name] = window.__QA.handlers[name] || []).push(handler);
      return Promise.resolve(() => {});
    },
  },
  dialog: {
    ask: () => Promise.resolve(window.__QA.askAnswer),
    save: () => Promise.resolve(null),
    open: () => Promise.resolve(null),
  },
  // main.js destructures writeText at its top level: without this the
  // Results Window's script throws on its first line and nothing boots.
  clipboardManager: {
    writeText: () => Promise.resolve(),
  },
  webviewWindow: {
    getCurrentWebviewWindow: () => ({
      minimize: () => {},
      close: () => {},
      hide: () => {},
      listen: (name, handler) => {
        (window.__QA.handlers[name] = window.__QA.handlers[name] || []).push(handler);
        return Promise.resolve(() => {});
      },
    }),
  },
};

// Deliver one event to every page listener, like Tauri does ({ payload }).
window.__QA.emit = (name, payload) => {
  for (const h of window.__QA.handlers[name] || []) h({ payload });
};

const hidden = (id) => {
  const el = document.getElementById(id);
  if (!el) return null;
  return el.classList.contains("hidden") || el.hidden === true;
};

window.__state = () => ${
  PAGE === "settings"
    ? `({
  page: "settings",
  activeTab: document.querySelector("[data-tab].active")?.dataset.tab ?? null,
  saveFooterVisible: !hidden("save-footer"),
  uiLanguage: document.getElementById("general-ui-language")?.value ?? null,
  ocrValue: document.getElementById("engines-ocr")?.value ?? null,
  enginesPill: document.getElementById("engines-active-pill-text")?.textContent ?? null,
  packPanelHidden: hidden("engines-pack-panel"),
  packRows: [...document.querySelectorAll("#engines-pack-rows .pack-row")].map((r) => ({
    pack: r.dataset.pack,
    pill: r.querySelector(".pill")?.textContent ?? null,
  })),
  invoked: window.__QA.invoked.map((c) => c.command),
})`
    : PAGE === "index"
      ? `({
  page: "index",
  rows: [...document.querySelectorAll("#rows li.entry")].map((li) => ({
    source: li.querySelector(".source")?.textContent ?? null,
    thai: li.querySelector(".thai")?.textContent ?? null,
    badge: li.querySelector(".badge")?.textContent ?? null,
  })),
  emptyHidden: hidden("empty-state"),
  errorBanner: (() => {
    const el = document.getElementById("error-banner");
    return el ? { hidden: hidden("error-banner"), text: el.textContent.trim() } : null;
  })(),
  copiedToastVisible: !hidden("copied-toast"),
  logCount: document.getElementById("log-count-label")?.textContent ?? null,
  footerVersion: document.getElementById("footer-version")?.textContent ?? null,
  invoked: window.__QA.invoked.map((c) => c.command),
})`
      : `({
  page: ${JSON.stringify(PAGE)},
  title: document.title,
  lang: document.documentElement.lang,
  invoked: window.__QA.invoked.map((c) => c.command),
})`}
</script>`;

function harnessHtml() {
  let html = fs.readFileSync(path.join(UI, PAGE + ".html"), "utf8");
  // Relative css hrefs -> /ui/ (absolute or remote hrefs stay untouched).
  html = html.replace(/href="([^/.][^"]*\.css)"/g, 'href="/ui/$1"');
  // Relative script srcs -> /__qa/ (served from ui/, keeps i18n fetches working).
  html = html.replace(/<script src="([^/.][^"]*)"><\/script>/g, '<script src="/__qa/$1"></script>');
  html = html.replace("<script", `${STUB}\n    <script`);
  return html;
}

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
};

http
  .createServer((req, res) => {
    const url = new URL(req.url, "http://localhost");
    let p = url.pathname;
    let transform = false;
    if (p === "/__qa/harness.html") {
      transform = true;
    } else if (p.startsWith("/__qa/")) {
      p = p.slice("/__qa/".length);
    } else if (p.startsWith("/ui/")) {
      p = p.slice("/ui/".length);
    } else {
      res.writeHead(404).end("not found");
      return;
    }
    try {
      const body = transform ? harnessHtml() : fs.readFileSync(path.join(UI, p));
      res.writeHead(200, {
        "content-type": transform ? MIME[".html"] : (MIME[path.extname(p)] ?? "application/octet-stream"),
        "cache-control": "no-store",
      });
      res.end(body);
    } catch (e) {
      res.writeHead(404).end(String(e));
    }
  })
  .listen(PORT, () =>
    console.log(
      `[pid ${process.pid}] verify harness on http://localhost:${PORT}/__qa/harness.html (page: ui/${PAGE}.html)`
    )
  );
