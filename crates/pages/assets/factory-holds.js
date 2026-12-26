// What a factory holds for a person, on the factory's page. The page as it is served
// has no word of it: this asks once the page is there, and again as often as the token
// panel is read. Industry tells a labeller of the factory alone. For whoever is
// refused, in a doubt and without an answer there is no section and no word, and the
// page does not say that it asks.

import { holdsOf } from "./factory-holds.model.js";
import { aged, put, section } from "./factory-holds.render.js";
import { ask, pageLogin } from "./page-press.wire.js";

const EVERY_MS = 30000;
// The program gives up sooner, so no answer by now means none is coming.
const WAIT_MS = 30000;
const at = location.pathname.replace(/\/$/, "");
const tickets = "/f/" + at.split("/").pop() + "/t/";

/** The section on the page. @type {HTMLElement | null} */
let now = null;
// What it shows but its age: the same rows stay as they are, with what is selected.
let shows = "";
// One question at a time: an answer may be slow.
let asking = false;

async function read() {
  try {
    const answer = await ask(at + "/held.json", { cache: "no-store", signal: AbortSignal.timeout(WAIT_MS) });
    return answer.ok ? holdsOf(await answer.json()) : null;
  } catch {
    return null;
  }
}

async function look() {
  if (asking) return;
  asking = true;
  const holds = await read();
  asking = false;
  const next = JSON.stringify(holds && { ...holds, age: 0 });
  if (now?.isConnected && holds && next === shows) return aged(now, holds.age);
  const fresh = holds && section(holds, tickets);
  put(now, fresh);
  now = fresh;
  shows = next;
}

// Nobody who is not signed in is told.
if (pageLogin() !== "") {
  look();
  setInterval(look, EVERY_MS);
}
