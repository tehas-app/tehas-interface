// The page's own relay (shell-relay.wire.js, and page-press.wire.js under it)
// against the running program: a document of two framed views, and a fetch that
// goes to the program as the browser's does, with the person's cookie. It
// prints what each view hears and what the page says. Run by tests/it/relay.rs:
// node relay_page.mjs <port> <cookie>
import http from "node:http";
import { Readable } from "node:stream";

const heard = [];
// An answer that nobody hears ends the run, and no connection keeps it.
setTimeout(() => {
  console.error(`too slow, after ${JSON.stringify(heard)}`);
  process.exit(1);
}, 60000);

const [port, cookie] = process.argv.slice(2);
const HOST = "industry.example";

function go(url, { method = "GET", headers = {}, body, signal } = {}) {
  const own = { host: HOST, cookie, "sec-fetch-site": "same-origin", "sec-fetch-mode": "cors" };
  if (method !== "GET") own.origin = `http://${HOST}`;
  return new Promise((ok, no) => {
    const asked = http.request({ host: "127.0.0.1", port, path: url, method, headers: { ...headers, ...own }, signal }, (res) => {
      const empty = [204, 304].includes(res.statusCode);
      const given = Object.entries(res.headers).map(([n, v]) => [n, String(v)]);
      ok(new Response(empty ? null : Readable.toWeb(res), { status: res.statusCode, headers: given }));
    });
    asked.on("error", no);
    asked.end(body);
  });
}

const line = { textContent: "", hidden: true };
const bar = { dataset: { login: "person-1" } };
const view = (annex) => {
  const has = { "data-annex": annex, part: "acme" };
  return { getAttribute: (n) => has[n] ?? null, relay: null };
};
const views = { green: view("green"), blue: view("blue") };
globalThis.fetch = go;
globalThis.customElements = { whenDefined: async () => {} };
globalThis.document = {
  querySelector: (s) => (s === ".shell-said" ? line : s === "[data-login]" ? bar : null),
  querySelectorAll: () => Object.values(views),
  addEventListener: () => {},
};
await import("../../pages/assets/shell-relay.wire.js");
while (!views.blue.relay) await new Promise((r) => setTimeout(r, 1));

const ask = async (annex, method, path, more = {}) => {
  const got = await views[annex].relay.request({ method, path, framed: null, ...more });
  heard.push([`${annex} ${method} ${path}`, got, line.hidden ? "" : line.textContent]);
};
const watch = (annex, path, on = () => {}) =>
  new Promise((done) => {
    const events = [];
    const event = (name, data) => {
      events.push([name, data]);
      on();
    };
    const end = (why) => {
      heard.push([`${annex} watch ${path}`, { events, why }, ""]);
      done();
    };
    views[annex].relay.subscribe({ path, framed: null }, { event, end });
  });

for (const annex of ["green", "blue"]) {
  await ask(annex, "GET", "of?x=1", { framed: "1.1.0" });
  await ask(annex, "PATCH", "of", { body: { a: 1 } });
}
for (const path of ["conflict", "text", "empty", "refused", "down", "reload", "failed", "odd", "slow"]) {
  await ask("green", "GET", path);
  await ask("green", "POST", path);
}
// Drawn for person-1, and somebody else is signed in now.
bar.dataset.login = "person-2";
await ask("green", "POST", "of");
bar.dataset.login = "person-1";

await watch("green", "ends");
await watch("green", "refused");
await watch("green", "conflict");
// A sign-out in the same browser ends the stream that is open.
await watch("blue", "open", () => go("/auth/signout", { method: "POST" }));
// Past the time a view has to open a lost stream again.
await new Promise((r) => setTimeout(r, 5500));
await ask("green", "GET", "of");
process.stdout.write(JSON.stringify(heard), () => process.exit(0));
