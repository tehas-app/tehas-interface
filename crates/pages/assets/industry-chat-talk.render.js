// Draws the conversation from the page store: who is at the controls, the
// log, what waits on the administrator with a button per choice, and the
// box. A message, a choice and taking control go to the server as actions,
// and the page draws what the server answers.
import {
  For,
  Show,
  action,
  createEffect,
  createMemo,
  createOptimistic,
  createSignal,
  flush,
  html,
  onCleanup,
} from "../../../vendor/tehas/host/fun/kit/vendor/solid.js";
import { view } from "../../../vendor/tehas/host/fun/kit/parts.js";
import { Swap } from "./swap.js";
import { boxIs, useChat, useEnv } from "./industry-chat.state.js";
import {
  ACTS,
  BOX_MAX,
  SIGN_IN_AGAIN,
  WARNING,
  answerText,
  draftsOf,
  draftsText,
  isPosted,
  lostView,
  presenceView,
  saidOf,
  saidOfChoice,
  saidOfRow,
  shutWhy,
  tabsText,
  triesAfter,
  triesOf,
  tryOf,
} from "./industry-chat-talk.model.js";
import { waitUrl } from "./industry-chat-queue.model.js";
import { pageAccount, pageLogin } from "./page-press.wire.js";
import { json, newKey, post } from "./industry-chat.wire.js";

// Where a browser tab keeps what is written and not sent.
const DRAFT_KEY = "tehas.chat.draft";

export const mount = view((_props, ctx) => {
  const { state, actions } = useChat();
  const { env } = useEnv();
  const who = createMemo(() => presenceView(state.presence, state.current));
  const reader = () => who().reader;
  const off = createMemo(() => lostView(state));
  // A visitor's box is closed: the way to the sign-in is said over it. So is the
  // box while no chat is open, since its words would be for none.
  const shut = () => reader() || state.signIn !== null || state.current === null;
  // Why nothing can be pressed, or "". While the chat cannot be read the box
  // stays open: what is written there waits.
  const why = () => shutWhy(state);
  // The box's words that were pressed and are not known to be posted (`Try`), one
  // for each chat they were pressed in. It is not drawn. What this browser tab kept
  // for the page's person is there again (`keep`).
  const account = pageAccount();
  const drafts = draftsOf(json(stored()), account);
  let tries = drafts.tries;
  const factory = () => state.factories.find((f) => f.name === state.current);
  // A press on its way: its button greys out and turns (theme-industry.css),
  // and a second press does nothing until the answer is back.
  const [sending, setSending] = createOptimistic(false);
  const [taking, setTaking] = createOptimistic(false);
  const [pressing, setPressing] = createOptimistic(/** @type {{ issue: number, choice: string } | null} */ (null));
  const [over, setOver] = createSignal(false);
  /** @type {HTMLElement} */
  let log;
  /** @type {HTMLTextAreaElement} */
  let box;
  /** @type {HTMLFormElement} */
  let compose;

  // --- the log follows its end ------------------------------------------
  //
  // Where the log is read only when the reader scrolls, and it is moved to
  // its end once a frame: reading it after every line would lay the page out
  // once per line, and a replay of many lines would freeze it. Only the
  // reader scrolling up stops the follow. A scroll event comes a frame after
  // the move that caused it, and by then more lines may have come, or old
  // ones been cut from the top: neither is the reader. These three are the
  // scroll's own bookkeeping, read and written in the frame that scrolls, so
  // they are plain values here and not drawn.
  let following = true;
  let scrolling = false;
  let lastTop = 0;
  const onScroll = () => {
    const top = log.scrollTop;
    if (log.scrollHeight - top - log.clientHeight < 40) following = true;
    else if (top < lastTop && !scrolling) following = false;
    lastTop = top;
  };
  const toEnd = () => {
    scrolling = false;
    if (following) log.scrollTop = log.scrollHeight;
    lastTop = log.scrollTop;
  };
  createEffect(
    () => state.current,
    () => {
      following = true;
      lastTop = 0;
    },
  );
  createEffect(
    () => [state.lastSeq, state.notes],
    () => {
      if (following && !scrolling) {
        scrolling = true;
        env.frame(toEnd);
      }
    },
  );
  // What became of a press is said at the end, wherever the reader is.
  createEffect(
    () => state.told,
    (n) => {
      if (!n) return;
      following = true;
      env.frame(toEnd);
    },
  );
  // A link to a line: bring it into view.
  createEffect(
    () => state.marked.n,
    () => {
      const node = state.marked.seq === null ? null : log.querySelector("#l" + state.marked.seq);
      if (!node) return;
      following = false;
      env.frame(() => {
        node.scrollIntoView({ block: "center" });
        lastTop = log.scrollTop;
      });
    },
  );
  const watchLog = (el) => {
    log = el;
    // A narrower window, the phone's keyboard or a font that loads late
    // moves the end without a line coming: keep the end in view.
    if (typeof ResizeObserver === "function") {
      const sized = new ResizeObserver(() => following && toEnd());
      sized.observe(el);
      onCleanup(() => sized.disconnect());
    }
    const fonts = el.ownerDocument && el.ownerDocument.fonts;
    if (fonts && fonts.ready) fonts.ready.then(() => following && toEnd());
  };

  // --- talking to the server ----------------------------------------------

  // Sends `text` as the person's message in tab `at`; true when it went. The
  // dots show as soon as the message is taken, not only when the stream sends it
  // back, so the wait between reads as work. The box's words whose fate is not
  // known go with the same key when they are pressed again, so that they are
  // posted once. A choice and a drop have a new key each time: they say the same
  // words whenever they are pressed, so a press later is a message of its own.
  /** @param {string} at @param {string} text @param {(done: import("./industry-chat.wire.js").Post) => string} said */
  async function* saying(at, text, said, box = false) {
    setSending(true);
    const mine = tryOf(box ? tries : [], at, text, newKey(), state.lastSeq);
    const before = tries.includes(mine);
    if (box) {
      tries = triesAfter(tries, mine, true);
      // With its key before it goes, so that a page that is left meanwhile has it.
      keep();
    }
    const done = yield post(at, "say", { text, key: mine.key });
    if (done.status === 200 && done.answer.ok === true) {
      tries = triesAfter(tries, mine, false);
      if (state.current === at) actions.thinking(true);
      return true;
    }
    // Refused now says nothing of an earlier press of it.
    if (done.refused && !before) tries = triesAfter(tries, mine, false);
    if (done.status === 423) actions.locked(at, done.answer.holder);
    actions.tell(at, said(done));
    return false;
  }
  const say = action(saying);

  const take = action(async function* () {
    setTaking(true);
    const at = state.current;
    const done = yield post(at, "control");
    if (done.status === 200 && done.answer.holder) actions.took(at);
    else actions.tell(at, saidOf(ACTS.control, done));
  });

  // Pressing a row is an act on the factory, so it follows the presence
  // rule: refused while someone else has control, and the row stays. The
  // server stops holding the row and its stream takes it from every window,
  // this one included; nothing is removed here. It names the question that the
  // page showed, so a choice is never the answer to another one. Then the choice
  // goes as the person's message, which is what settles the ask. Both go to the
  // tab it was pressed in. A send that fails has
  // the page ask the server what it holds again (chat.js reads it), so the
  // row a press took comes back rather than vanishing on a message that was
  // never sent.
  const choose = action(async function* (/** @type {{ issue: number, question: string }} */ row, /** @type {string} */ choice) {
    const at = state.current;
    const { issue, question } = row;
    setPressing({ issue, choice });
    const done = yield post(at, "waits", { issue, question });
    if (done.status !== 200 || done.answer.ok !== true) {
      if (done.status === 423) actions.locked(at, done.answer.holder);
      actions.tell(at, saidOfRow(done));
      if (done.status !== 423) ctx.emit("stale");
      return;
    }
    if (!(yield* saying(at, answerText(issue, choice), saidOfChoice))) ctx.emit("stale");
  });

  // An action's busy sign shows before the next event is handled, so a
  // second press in the same moment sees it.
  const now = (p) => {
    flush();
    return p;
  };

  // --- the box --------------------------------------------------------------

  // What is written in the box is for the factory `of`, the one whose chat is open.
  // When another is opened the words stay behind with their own, and are in the box
  // again once that is open. The words of a factory that is not there wait too.
  let of = /** @type {string | null} */ (null);
  const left = drafts.words;
  // What the page itself put into the box last, which is no touch of the person's.
  let placed = "";
  const put = (text) => {
    box.value = text;
    placed = text;
    fitBox();
  };
  createEffect(
    () => state.current,
    (name) => {
      if (name === of) return;
      // The box takes no words before a chat is open: what stands in it then was not
      // put there by this page, and goes.
      if (of !== null) left.set(of, box.value);
      of = name;
      put(left.get(name) ?? "");
      left.delete(name);
      keep();
    },
  );

  // Keeps the words that are not sent in this browser tab's own storage, for the
  // page's person alone: a page for nobody leaves what is there, and another
  // person's page takes it away. Without storage they are in the page only.
  let gone = false;
  let keeps = false;
  const keep = () => {
    if (gone || !account) return;
    const words = new Map(left);
    if (of !== null) words.set(of, box.value);
    keeps = store(draftsText(account, words, tries));
    // Where it does not go in, nothing older stays in its place.
    if (!keeps) store("");
    actions.keeps(keeps);
  };
  function stored() {
    try {
      return env.session.getItem(DRAFT_KEY);
    } catch (_) {
      return null;
    }
  }
  function store(text) {
    try {
      env.session.setItem(DRAFT_KEY, text);
    } catch (_) {
      return false;
    }
    return (stored() ?? "") === text;
  }
  createEffect(
    () => account,
    () => keep(),
  );

  // A page that the browser holds for back and forward has no words in it: when it is
  // shown again (page-held.js) it may be another person's.
  const onHide = (e) => {
    keep();
    if (!e.persisted) return;
    gone = true;
    left.clear();
    tries = [];
    box.value = "";
  };
  window.addEventListener("pagehide", onHide);
  onCleanup(() => window.removeEventListener("pagehide", onHide));

  // The box grows with its text, up to the height the stylesheet allows.
  const fitBox = () => {
    box.style.setProperty("--industry-box-height", "auto");
    box.style.setProperty("--industry-box-height", box.scrollHeight + box.offsetHeight - box.clientHeight + "px");
  };
  // Enter sends. Shift+Enter makes a line on its own, Ctrl+Enter does not.
  const onKey = (e) => {
    if (e.key !== "Enter" || e.shiftKey || e.isComposing) return;
    e.preventDefault();
    if (e.ctrlKey) {
      box.setRangeText("\n", box.selectionStart, box.selectionEnd, "end");
      onInput();
    } else if (!why() && !sending()) {
      compose.requestSubmit();
    }
  };
  const onSubmit = async (e) => {
    e.preventDefault();
    const text = box.value.trim();
    const at = of;
    if (!text || at === null || why() || sending()) return;
    tries = triesOf(tries, at, text);
    if (await now(say(at, text, (it) => saidOf(ACTS.say, it), true))) sent(at, text);
    keep();
  };

  // `text` is in the chat of `at`, so it goes out of its box, also when another is
  // open by now. What was written meanwhile stays.
  const sent = (at, text) => {
    if (at !== of) {
      if (left.get(at)?.trim() === text) left.delete(at);
      return;
    }
    if (box.value.trim() !== text) return;
    put("");
    onInput();
  };

  const onInput = () => {
    onTouch();
    tries = triesOf(tries, of, box.value);
    fitBox();
    keep();
  };
  // Once the person was in the box, by its focus or its words, the page opens no
  // tab by itself any more, whatever they do then. A press beside it, as on a
  // choice, and a log scrolled up count too. While no chat is open nothing counts.
  let touched = false;
  const onTouch = () => (touched = of !== null);
  boxIs({
    begun: () => !keeps && [box.value, ...left.values()].some((words) => words.trim() !== ""),
    touched: () => touched || (of !== null && !following) || box.value !== placed,
  });

  // Once the chat shows the words of a press, their key ends in this page: sent after
  // that they are a new message. They stay in the box, since a line does not say which press
  // it came of.
  createEffect(
    () => state.said.at(-1)?.seq,
    () => {
      tries = tries.map((t) => (isPosted(t, state.current, state.said, pageLogin()) ? { ...t, seen: true } : t));
    },
  );

  // An epic or issue dropped on the chat asks millwright what it is about.
  const onDragOver = (e) => {
    if (!state.dragged || why()) return;
    e.preventDefault();
    setOver(true);
  };
  const onDragLeave = (e) => {
    if (!e.currentTarget.contains(e.relatedTarget)) setOver(false);
  };
  const onDrop = (e) => {
    setOver(false);
    const d = state.dragged;
    if (!d || why() || sending()) return;
    e.preventDefault();
    now(say(state.current, "Summarize #" + d.n + " in at most 3 short paragraphs", (it) => saidOf(ACTS.say, it)));
  };

  const onTake = () => {
    if (!env.confirm(WARNING)) return;
    now(take());
  };

  const press = (row, choice) => {
    if (why() || pressing()) return;
    now(choose(row, choice));
  };

  // --- drawing --------------------------------------------------------------

  const pageUrl = () => String(env.location.href || "").split("#")[0];

  // When a message was said, as a link to it, and a button that copies the
  // link to share it.
  const Stamp = (props) => {
    const [copied, setCopied] = createSignal(false);
    const copy = async () => {
      const url = pageUrl() + props.href;
      try {
        await env.clipboard.writeText(url);
      } catch (_) {
        actions.note("The link could not be copied: " + url);
        return;
      }
      setCopied(true);
      env.later(() => setCopied(false), 1500);
    };
    return html`<div class="stamp"><a class="at" href=${props.href}>${props.text}</a><button
        class=${() => (copied() ? "copy done" : "copy")}
        type="button"
        aria-label="Copy a link to this message"
        onClick=${copy}
      >${() => (copied() ? "Copied" : "Copy link")}</button></div>`;
  };

  // A line never changes once it is drawn, so it is read once. Only the mark
  // of a linked line moves.
  const Line = (row) => {
    const r = row();
    const cls = () => (state.marked.seq !== null && state.marked.seq === r.seq ? r.cls + " is-target" : r.cls);
    if (r.html === null) return html`<div class=${cls} id=${r.id ?? undefined}>${r.text}</div>`;
    return html`<div class=${cls} id=${r.id}>${r.who === null ? null : html`<div class="who">${r.who}</div>`}<div class="body md">${[
        ...Swap.nodes(r.html).childNodes,
      ]}</div>${r.left === null ? null : html`<p class="left">${r.left}</p>`}${r.links.length
        ? html`<div class="btns">${r.links.map(
            (l) => html`<a class="btn" href=${l.href} target="_blank" rel="noopener">${l.text}</a>`,
          )}</div>`
        : null}<${Stamp} href=${r.stamp.href} text=${r.stamp.text} /></div>`;
  };

  // What waits on the administrator, read from the reports in this chat and
  // drawn with a button per choice. It sits with the conversation because it
  // is the conversation's own outstanding question, and it is the part of a
  // report a person can act on without typing anything.
  const Wait = (row) => html`<div class="wait">
    <div class="wait-q"><a class="wait-n" href=${() => waitUrl(factory(), row().link)} target="_blank" rel="noopener"
        >#${() => row().issue}</a
      ><span>${() => row().question}</span></div>
    <${Show}
      when=${() => row().options.length}
      fallback=${html`<p class="wait-typed">Answer it in the box below.</p>`}
    ><div class="btns"><${For} each=${() => row().options}>${(o) =>
          html`<button
            class="btn"
            type="button"
            disabled=${() => Boolean(pressing() || why())}
            title=${() => why() || undefined}
            aria-busy=${() => {
              const p = pressing();
              return p && p.issue === row().issue && p.choice === o ? "true" : undefined;
            }}
            onClick=${() => press(row(), o)}
          >${o}</button>`}<//></div><//>
  </div>`;

  const panelClass = () => "panel chat" + (reader() ? " is-reader" : "") + (over() && state.dragged ? " over" : "");
  return html`<section
    class=${panelClass}
    aria-label="Conversation"
    onDragOver=${onDragOver}
    onDragLeave=${onDragLeave}
    onDrop=${onDrop}
    onFocusIn=${onTouch}
    onPointerDown=${onTouch}
  >
    <div class="panel-head">
      <h2>Millwright</h2>
      <div class="who-here">
        <span class="presence">${() => who().text}</span>
        <button class="take" type="button" hidden=${() => !reader()} disabled=${() => taking() || state.down}
          title=${() => (state.down ? why() : undefined)}
          aria-busy=${() => (taking() ? "true" : undefined)} onClick=${onTake}>Take control</button>
      </div>
    </div>
    <div class="stream" role="log" aria-live="polite" ref=${watchLog} onScroll=${onScroll}><${For}
        each=${() => state.log.pages}
        keyed=${(p) => p.key}
      >${(page) => html`<${For} each=${() => page().rows} keyed=${(r) => r.key}>${Line}<//>`}<//></div>
    <p class="note local of-tabs" role="status">${() => tabsText(state.tabs)}</p>
    <p class="note local lost" role="status"><${Show} when=${() => off().again} fallback=${() => off().lost}><a href=${() => off().again}>${SIGN_IN_AGAIN}</a>${() => (off().lost ?? "").slice(SIGN_IN_AGAIN.length)}<//><${Show} when=${() => state.signIn}>${() => html`${" "}<a href=${() => state.signIn}>Sign in</a>`}<//></p>
    <div class="thinking" role="status" hidden=${() => !state.thinking}>
      <span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>
      <span>Millwright is thinking</span>
    </div>
    <section class="waits-panel" aria-label="What waits on you" hidden=${() => state.waits.length === 0}>
      <p class="label">What waits on you: ${() => why() || "press a choice, and millwright acts on the next pass"}</p>
      <div class="waits" aria-live="polite"><${For} each=${() => state.waits} keyed=${(r) => r.issue}>${Wait}<//></div>
    </section>
    <form class="compose" ref=${(el) => (compose = el)} onSubmit=${onSubmit}>
      <textarea
        rows="1"
        aria-label="Message"
        autocomplete="off"
        maxlength=${BOX_MAX}
        ref=${(el) => (box = el)}
        disabled=${shut}
        placeholder=${() => who().placeholder}
        onInput=${onInput}
        onKeyDown=${onKey}
      ></textarea>
      <button type="submit" disabled=${() => why() !== "" || sending()} title=${() => why() || undefined} aria-busy=${() => (sending() ? "true" : undefined)}>Send</button>
    </form>
  </section>`;
});
