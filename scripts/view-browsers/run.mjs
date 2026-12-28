// The test pages of the views, in Firefox and WebKit: the ways a browser cleans
// and shows a plugin's HTML differ, and the gate (scripts/verify.sh) has Chrome
// alone. The job `views` of .github/workflows/verify.yml runs it. By hand:
//
//   cd scripts/view-browsers && npm ci --ignore-scripts
//   npx playwright install firefox webkit && node run.mjs
//
// It serves the repository on 127.0.0.1, opens each page at a phone's width and
// at a wide one, and prints each report. Exit: 0 every page passed in every
// browser, 1 one failed or gave no verdict.
import http from "node:http";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { firefox, webkit } from "playwright";

const PAGES = ["crates/pages/assets/plugin-html.test.html", "crates/pages/assets/answers.test.html"];
const WIDTHS = [390, 1280];
const LIMIT_MS = 60000;
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".mjs": "text/javascript; charset=utf-8", ".json": "application/json", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".woff2": "font/woff2" };

const server = http.createServer(async (request, response) => {
  const file = path.join(ROOT, decodeURIComponent(new URL(request.url, "http://host").pathname));
  const type = TYPES[path.extname(file)];
  const bytes = type && file.startsWith(ROOT + path.sep) ? await readFile(file).catch(() => null) : null;
  response.writeHead(bytes ? 200 : 404, bytes ? { "content-type": type } : {});
  response.end(bytes ?? "");
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const origin = "http://127.0.0.1:" + server.address().port + "/";

async function verdict(browser, page, width) {
  const tab = await browser.newPage({ viewport: { width, height: 844 } });
  const errors = [];
  tab.on("pageerror", (e) => errors.push(e.message));
  try {
    await tab.goto(origin + page);
    await tab.waitForFunction(() => /^(PASS|FAIL)/.test(document.title), null, { timeout: LIMIT_MS });
    return { title: await tab.title(), report: await tab.textContent("#report") };
  } catch (e) {
    return { title: "no verdict", report: [e.message, ...errors].join("\n") };
  } finally {
    await tab.close();
  }
}

let failed = 0;
for (const kind of [firefox, webkit]) {
  const browser = await kind.launch();
  for (const page of PAGES) {
    for (const width of WIDTHS) {
      const { title, report } = await verdict(browser, page, width);
      if (!title.startsWith("PASS")) failed += 1;
      console.log("== " + kind.name() + " " + browser.version() + " " + path.basename(page) + " at " + width + "px: " + title + "\n" + report);
    }
  }
  await browser.close();
}
server.close();
process.exitCode = failed ? 1 : 0;
