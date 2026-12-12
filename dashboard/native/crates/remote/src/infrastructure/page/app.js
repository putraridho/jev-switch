// Flashboard's phone page: the agents waiting on you, answered from your phone. Everything
// the computer sends is put on the page as text, never as markup. The phone's token lives in
// an HttpOnly cookie the computer sets when it pairs, so no script here can read it; this page
// keeps only whether it is paired.
"use strict";
(() => {
  const PAIRED = "flashboard-paired";
  const OLD_TOKEN = "flashboard-token";
  const HOST = "flashboard-host";
  const RETRY_MS = 5000;

  // A phone paired before the cookie kept its token here: it is sent once, the computer moves
  // it to the cookie, and it is wiped from here.
  let oldToken = localStorage.getItem(OLD_TOKEN);
  let paired = oldToken !== null || localStorage.getItem(PAIRED) === "1";
  let host = localStorage.getItem(HOST) || "your computer";
  let state = null;
  let generation = null;
  let reach = paired ? "connecting" : "unpaired";
  let open = null;
  let result = null;
  let polling = false;
  let retry = null;
  let pairError = "";
  let busy = false;

  const $ = (id) => document.getElementById(id);

  function el(tag, cls, ...kids) {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    for (const kid of kids) {
      if (kid === null || kid === undefined || kid === false) continue;
      node.append(kid instanceof Node ? kid : document.createTextNode(String(kid)));
    }
    return node;
  }

  function button(cls, text, onClick) {
    const node = el("button", cls, text);
    node.type = "button";
    node.disabled = busy;
    node.addEventListener("click", onClick);
    return node;
  }

  function mono(text) {
    return el("span", "mono", text);
  }

  function diamond() {
    return el("span", "diamond");
  }

  function age(secs) {
    if (secs < 60) return `${secs}s`;
    if (secs < 3600) return `${Math.floor(secs / 60)}m`;
    return `${Math.floor(secs / 3600)}h`;
  }

  function dots(...parts) {
    const out = [];
    parts.filter((part) => part !== null && part !== "").forEach((part, i) => {
      if (i > 0) out.push(" · ");
      out.push(part);
    });
    return out;
  }

  function fill(id, ...nodes) {
    $(id).replaceChildren(...nodes.filter(Boolean));
  }

  function waiting() {
    return state ? state.waiting : [];
  }

  function opened() {
    return open === null ? null : waiting().find((w) => w.agent === open.agent && w.key === open.key) || null;
  }

  function forget(why) {
    paired = false;
    oldToken = null;
    localStorage.removeItem(PAIRED);
    localStorage.removeItem(OLD_TOKEN);
    state = null;
    generation = null;
    reach = why;
  }

  // ---- talking to the computer

  async function poll() {
    if (polling || !paired) return;
    polling = true;
    clearTimeout(retry);
    try {
      const since = generation === null ? "" : `?since=${generation}`;
      const headers = oldToken ? { Authorization: `Bearer ${oldToken}` } : {};
      const response = await fetch(`/api/state${since}`, { headers, credentials: "same-origin", cache: "no-store" });
      if (response.status === 401) {
        forget("removed");
        polling = false;
        render();
        return;
      }
      if (!response.ok) throw new Error(String(response.status));
      state = await response.json();
      if (oldToken) {
        oldToken = null;
        localStorage.removeItem(OLD_TOKEN);
        localStorage.setItem(PAIRED, "1");
      }
      generation = state.generation;
      host = state.host;
      localStorage.setItem(HOST, host);
      reach = "connected";
      polling = false;
      render();
      setTimeout(poll, 0);
    } catch (_) {
      polling = false;
      generation = null;
      reach = "lost";
      render();
      retry = setTimeout(poll, RETRY_MS);
    }
  }

  async function post(path, body) {
    const headers = { "Content-Type": "application/json" };
    if (oldToken) headers.Authorization = `Bearer ${oldToken}`;
    return fetch(path, { method: "POST", headers, body: JSON.stringify(body), credentials: "same-origin", cache: "no-store" });
  }

  async function pair(offer) {
    busy = true;
    pairError = "";
    render();
    try {
      const response = await post("/api/pair", offer);
      const body = await response.json();
      if (response.ok && body.paired) {
        paired = true;
        oldToken = null;
        localStorage.removeItem(OLD_TOKEN);
        localStorage.setItem(PAIRED, "1");
        reach = "connecting";
        history.replaceState(null, "", "/");
      } else {
        pairError = {
          wrong: "That code doesn't match. Check it in Settings › Phone and try again.",
          over: "This code has run out. Make a new one in Settings › Phone on your computer.",
          throttled: "Too many tries. Wait a minute, then try again.",
        }[body.error] || "Pairing didn't work. Make a new code and try again.";
      }
    } catch (_) {
      pairError = `Can't reach ${host}. Check that this phone is on the same network.`;
    }
    busy = false;
    render();
    poll();
  }

  async function send(w, reply) {
    busy = true;
    render();
    let outcome = "unsent";
    try {
      const response = await post("/api/answer", { agent: w.agent, key: w.key, reply });
      if (response.status === 401) {
        forget("removed");
        busy = false;
        render();
        return;
      }
      if (response.ok) outcome = (await response.json()).outcome;
    } catch (_) {
      outcome = "unsent";
    }
    busy = false;
    open = null;
    result = { outcome, reply, w };
    render();
  }

  // ---- what the page shows

  function header() {
    const detail = opened();
    if (detail) {
      const more = waiting().length - 1;
      const back = button("back", "Waiting", () => {
        open = null;
        render();
      });
      const right = more > 0 ? el("span", "right wait", diamond(), `${more} more waiting`) : el("span", "right muted", "nothing else waiting");
      fill("top", el("div", "line", back, right));
      return;
    }
    const count = waiting().length;
    const brand = el("div", "line", el("span", "brand", "Flashboard"), reach === "connected" && count > 0 ? el("span", "wait", diamond(), `${count} waiting for you`) : null);
    const look = {
      connected: ["dot", "connected"],
      connecting: ["dot gone", "connecting…"],
      lost: ["dot off", "can't reach it"],
      removed: ["dot gone", "paired"],
      unpaired: ["dot gone", "not paired"],
    }[reach];
    fill("top", brand, el("div", "conn", el("span", look[0]), mono(host), ` · ${look[1]}`));
  }

  function stateCard(mark, markClass, title, words, actions, hatched) {
    const card = el("div", hatched ? "state hatched" : "state", el("div", `mark ${markClass}`, mark), el("h1", "title", title), el("p", null, words));
    if (actions) card.append(actions);
    return card;
  }

  function listView() {
    const nodes = [];
    const list = waiting();
    if (list.length === 0) {
      const busyCount = state ? state.working.length : 0;
      const doing = busyCount === 0 ? "No agents are working." : `${busyCount} ${busyCount === 1 ? "agent is" : "agents are"} working.`;
      nodes.push(stateCard("✓", "ok", "Nothing waits for you", `${doing} This page updates on its own; keep it open, or add it to your home screen.`));
    } else {
      nodes.push(el("div", "caps", `Waiting for you · ${list.length}`));
      for (const w of list) {
        const meta = el("div", "meta", diamond(), el("span", "cut", ...dots(w.provider, mono(w.repo), w.terminal ? "terminal" : null)), el("span", "age", age(w.waiting_secs)));
        const line = w.ask.kind === "approval" ? el("div", "shell cut", w.ask.command) : el("div", "cut", w.ask.text);
        const go = button("btn ink", w.ask.kind === "approval" ? "Read and answer" : "Answer", () => {
          open = { agent: w.agent, key: w.key };
          result = null;
          render();
          window.scrollTo(0, 0);
        });
        nodes.push(el("div", "card", meta, el("h2", "title", w.title), line, go));
      }
    }
    if (state && state.working.length > 0) {
      nodes.push(el("div", "caps", `Working · ${state.working.length}`));
      for (const w of state.working) {
        nodes.push(el("div", "working", el("span", "bullet"), el("span", "cut", w.title), el("span", "who", ...dots(w.provider, age(w.elapsed_secs)))));
      }
    }
    fill("main", ...nodes);
    fill("foot", el("div", "note", "Watching only what waits. Open Flashboard on your computer for the rest."));
  }

  function command(ask) {
    const box = el("div", "cmd", el("span", null, "$ "));
    const bad = ask.destructive;
    const at = bad ? ask.command.indexOf(bad) : -1;
    if (at < 0) {
      box.append(ask.command);
    } else {
      box.append(ask.command.slice(0, at), el("span", "bad", bad), ask.command.slice(at + bad.length));
    }
    return box;
  }

  function detailView(w) {
    const also = w.terminal ? "Also asked in its terminal and in Flashboard. The first answer wins." : "Also shown in Flashboard. The first answer wins.";
    if (w.ask.kind === "approval") {
      const ask = el(
        "div",
        "ask",
        el("div", null, el("span", "who", w.provider), "  wants to run a command"),
        w.ask.policy ? el("div", "policy", w.ask.policy) : null,
        command(w.ask),
        w.ask.explanation ? el("div", "why", w.ask.explanation) : null,
      );
      fill(
        "main",
        el("div", "ask-head", diamond(), `Wants to run a command · ${age(w.waiting_secs)}`),
        el("h1", "big-title", w.title),
        el("div", "sub", ...dots(w.provider, mono(w.repo), `step ${w.steps}`, w.terminal ? "terminal" : null)),
        ask,
        el("div", "also", also),
      );
      const note = el("input", "field");
      note.placeholder = 'Deny with a note, like "move it to /tmp"';
      note.maxLength = 4000;
      const row = el(
        "div",
        "row",
        button("btn ink grow", "Allow once", () => send(w, { kind: "allow_once" })),
        button("btn grow", "Deny", () => send(w, { kind: "deny", note: note.value })),
      );
      fill("foot", note, row, el("div", "note", '"Always allow" is only offered at your computer.'));
      return;
    }
    const choices = w.ask.choices.map((choice, i) => button(i === 0 ? "choice first" : "choice", choice, () => send(w, { kind: "answer", text: choice })));
    fill(
      "main",
      el("div", "ask-head", diamond(), `Asked ${age(w.waiting_secs)} ago`),
      el("h1", "big-title", w.title),
      el("div", "sub", ...dots(`${w.provider} ${w.model}`.trim(), mono(w.repo), `${w.steps} steps`)),
      w.summary ? el("div", null, w.summary) : null,
      el("div", "ask", el("div", null, el("span", "who", w.provider), "  asks you"), el("div", null, w.ask.text), ...choices),
      w.terminal ? el("div", "also", also) : null,
    );
    const text = el("input", "field");
    text.placeholder = "Or write an answer";
    text.maxLength = 4000;
    const sendIt = () => {
      if (text.value.trim() !== "") send(w, { kind: "answer", text: text.value });
    };
    text.addEventListener("keydown", (event) => {
      if (event.key === "Enter") sendIt();
    });
    fill("foot", el("div", "row", text, button("btn", "Send", sendIt)));
  }

  function resultView() {
    const { outcome, reply, w } = result;
    const others = () => waiting().filter((x) => x.agent !== w.agent);
    const next = () => {
      const first = others()[0];
      result = null;
      open = first ? { agent: first.agent, key: first.key } : null;
      render();
    };
    const more = others().length > 0;
    const actions = button(more ? "btn ink small" : "btn small", more ? "Next waiting" : "Back to the list", next);
    const sent = {
      allow_once: ["Allowed once", `${w.provider} runs it now. ${w.title} · ${w.repo}`],
      deny: ["Denied", `${w.provider} won't run it${reply.note && reply.note.trim() ? " and reads your note" : ""}. ${w.title} · ${w.repo}`],
      answer: ["Answer sent", `${w.provider} goes on with your answer. ${w.title} · ${w.repo}`],
    }[reply.kind];
    const card = {
      sent: () => stateCard("✓", "ok", sent[0], sent[1], actions),
      answered_in_terminal: () => stateCard("·", "quiet", "Already answered in the terminal", `${w.provider}'s question was answered there before yours arrived. Yours wasn't sent.`, actions),
      answered_elsewhere: () => stateCard("·", "quiet", "Already answered", `It was answered in Flashboard or on another phone before yours arrived. Yours wasn't sent.`, actions),
      turn_ended: () => stateCard("✕", "no", "The turn ended before your answer arrived", `Nothing was sent. ${w.title} stopped.`, actions),
      refused: () => stateCard("✕", "no", "That answer can't be sent from here", "Nothing was sent. Answer it at your computer.", actions),
      unsent: () => stateCard("✕", "no", "Your answer wasn't sent", `Can't reach ${host}. Answers are never queued; answer again once it's back.`, actions),
    }[outcome] || (() => stateCard("✕", "no", "Your answer wasn't sent", "Something went wrong. Answer it at your computer.", actions));
    fill("main", card());
    fill("foot");
  }

  function lostView() {
    const tryNow = button("btn small", "Try now", () => {
      reach = "connecting";
      render();
      poll();
    });
    fill("main", stateCard("◌", "quiet", `Can't reach ${host}`, "It may be asleep, off this Wi-Fi, or off your tailnet. This page tries again every few seconds; answers are never queued.", tryNow, true));
    fill("foot");
  }

  function removedView() {
    const again = button("btn small", "Pair again", () => {
      reach = "unpaired";
      render();
    });
    fill("main", stateCard("✕", "no", "This phone was removed", "Pair it again from Flashboard › Settings › Phone on your computer.", again));
    fill("foot");
  }

  function pairView() {
    const code = el("input", "field code-field");
    code.placeholder = "WQ7-4KD";
    code.autocapitalize = "characters";
    code.autocomplete = "off";
    code.maxLength = 12;
    const go = () => {
      if (code.value.trim() !== "") pair({ code: code.value });
    };
    code.addEventListener("keydown", (event) => {
      if (event.key === "Enter") go();
    });
    fill(
      "main",
      el(
        "div",
        "state",
        el("h1", "title", "Pair this phone"),
        el("p", null, "Type the code Flashboard shows in Settings › Phone on your computer. It works once, for 5 minutes."),
        code,
        el("div", "error", pairError),
        button("btn ink", busy ? "Pairing…" : "Pair", go),
      ),
    );
    fill("foot", el("div", "note", "This phone can then answer agents that wait for you. Nothing else."));
  }

  function render() {
    if (open !== null && !opened() && reach === "connected" && !busy) open = null;
    header();
    if (reach === "removed") return removedView();
    if (!paired) return pairView();
    if (reach === "lost") return lostView();
    if (result) return resultView();
    const w = opened();
    if (w) return detailView(w);
    if (!state) {
      fill("main");
      fill("foot");
      return;
    }
    listView();
  }

  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && reach === "lost") poll();
  });

  const secret = location.hash.replace(/^#/, "");
  if (secret) {
    history.replaceState(null, "", location.pathname);
    pair({ secret });
  } else {
    render();
    poll();
  }
})();
