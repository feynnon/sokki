// CDP helpers for the stage roster test (scripts/stage/test-meet-roster.sh),
// each acting on a target it names itself (backstage's web.ts takes the first
// page, which is ambiguous with a guest window and a second tab open).
//
//   bun meet-cdp.ts guest <meet url> <name>   a made-up guest in a cookie jar of
//                                               its own (own window), asks to join
//   bun meet-cdp.ts admit <guest target id>    the host lets everyone waiting in
//   bun meet-cdp.ts prep                       a second tab in the call's window
//                                               (prints its target id):
//                                               a "meeting prep" page with a main
//                                               area full of texts and a "Verlassen"
//                                               button, shown in front
//   bun meet-cdp.ts front <url part>           shows that tab in front again
//   bun meet-cdp.ts close <target id>          closes that tab (one `prep` or
//                                               `guest` printed)
//
// Env: BACKSTAGE_CDP (default http://127.0.0.1:9333). Everything is made up.
const CDP = process.env.BACKSTAGE_CDP ?? "http://127.0.0.1:9333";
type T = { id: string; type: string; url: string; webSocketDebuggerUrl: string };

async function list(): Promise<T[]> {
  return (await (await fetch(`${CDP}/json/list`)).json()).filter((t: T) => t.type === "page");
}

class Ws {
  private next = 1;
  private waiting = new Map<number, (m: any) => void>();
  private constructor(private ws: WebSocket) {
    ws.onmessage = (m) => {
      const msg = JSON.parse(String(m.data));
      const done = msg.id && this.waiting.get(msg.id);
      if (done) {
        this.waiting.delete(msg.id);
        done(msg);
      }
    };
  }
  static async open(url: string) {
    const ws = new WebSocket(url);
    await new Promise((ok, fail) => ((ws.onopen = ok), (ws.onerror = fail)));
    return new Ws(ws);
  }
  send(method: string, params: object = {}, sessionId?: string): Promise<any> {
    const id = this.next++;
    this.ws.send(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) }));
    return new Promise((ok, fail) =>
      this.waiting.set(id, (m) => (m.error ? fail(new Error(`${method}: ${m.error.message}`)) : ok(m.result))),
    );
  }
  async eval(expr: string, sessionId?: string) {
    const r = await this.send("Runtime.evaluate", { expression: expr, returnByValue: true, awaitPromise: true }, sessionId);
    return r.result?.value;
  }
  close() {
    this.ws.close();
  }
}

const browser = async () => Ws.open((await (await fetch(`${CDP}/json/version`)).json()).webSocketDebuggerUrl);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

// Clicks the first button whose text or label starts with one of `words`.
const clickJs = (words: string[]) => `(() => {
  const w = ${JSON.stringify(words)};
  const b = [...document.querySelectorAll('button,[role=button]')].find((e) => {
    const t = ((e.innerText || '') + ' ' + (e.getAttribute('aria-label') || '')).trim();
    return w.some((x) => t.startsWith(x) || t.includes(' ' + x));
  });
  if (!b) return false; b.click(); return true;
})()`;

async function onPage(match: (t: T) => boolean, expr: string) {
  const t = (await list()).find(match);
  if (!t) throw new Error("no such tab");
  const s = await Ws.open(t.webSocketDebuggerUrl);
  try {
    return await s.eval(expr);
  } finally {
    s.close();
  }
}

// Clicks like a mouse (Meet ignores a script's click() on some controls):
// the element's middle, through Input.dispatchMouseEvent.
async function mouseClick(match: (t: T) => boolean, words: string[]) {
  const t = (await list()).find(match);
  if (!t) throw new Error("no such tab");
  const s = await Ws.open(t.webSocketDebuggerUrl);
  try {
    const p = await s.eval(`(() => {
      const w = ${JSON.stringify(words)};
      const b = [...document.querySelectorAll('button,[role=button]')].find((e) => {
        const t = ((e.innerText || '') + ' ' + (e.getAttribute('aria-label') || '')).trim();
        return e.getClientRects().length && w.some((x) => t.startsWith(x) || t.includes(' ' + x));
      });
      if (!b) return null;
      const r = b.getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    if (!p) return false;
    for (const type of ["mousePressed", "mouseReleased"])
      await s.send("Input.dispatchMouseEvent", { type, x: p.x, y: p.y, button: "left", clickCount: 1 });
    return true;
  } finally {
    s.close();
  }
}

const PREP = `<!doctype html><title>Meeting-Vorbereitung: Nordlicht</title>
<header><button>Verlassen</button></header><main>
<h1>Nordlicht</h1>${["Wann", "Wo", "Mit", "Mara Lind", "Tom Kessler", "Ziel des Calls", "Offene Fragen", "Fragen an sie", "Sagen / nicht sagen", "Log", "Antworten werden gespeichert", "Offene Stellen", "Heute", "JOIN"].map((t) => `<p>${t}</p>`).join("")}
</main>`;

async function main() {
  const [cmd, a, b] = process.argv.slice(2);
  switch (cmd) {
    case "guest": {
      const br = await browser();
      const { browserContextId } = await br.send("Target.createBrowserContext", { disposeOnDetach: false });
      const { targetId } = await br.send("Target.createTarget", { url: a, browserContextId, newWindow: true });
      const { sessionId } = await br.send("Target.attachToTarget", { targetId, flatten: true });
      // Meet asks a browser that isn't signed in first: "Als Gast fortfahren".
      for (let i = 0; i < 60; i++) {
        const ok = await br.eval(`[...document.querySelectorAll('input[type=text]')].some((i) => i.offsetParent)`, sessionId);
        if (ok) break;
        await br.eval(clickJs(["Als Gast fortfahren", "Continue as guest"]), sessionId);
        await sleep(500);
      }
      await br.eval(
        `(() => { const i = [...document.querySelectorAll('input[type=text]')].find((i) => i.offsetParent); i.focus(); const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; set.call(i, ${JSON.stringify(b)}); i.dispatchEvent(new Event('input', {bubbles: true})); return true })()`,
        sessionId,
      );
      await sleep(800);
      for (let i = 0; i < 20; i++) {
        if (await br.eval(clickJs(["Teilnahme erbitten", "Teilnahme anfragen", "Ask to join", "Jetzt teilnehmen", "Join now"]), sessionId)) break;
        await sleep(500);
      }
      console.log(targetId);
      br.close();
      return;
    }
    case "admit": {
      // The host's tab: the Meet tab that isn't the guest's (its id in `a`).
      const host = (t: T) => t.url.includes("meet.google.com/") && t.id !== a;
      for (let i = 0; i < 40; i++) {
        const done = await mouseClick(host, ["Alle zulassen", "Admit all", "Zulassen", "Admit"]);
        if (done) {
          await sleep(1500);
          // A confirmation for "admit all".
          await mouseClick(host, ["Alle zulassen", "Admit all"]);
          console.log("admitted");
          return;
        }
        // The "1 Gast wartet" banner opens the list with the admit button.
        await mouseClick(host, ["Gast wartet", "Gäste warten", "is waiting", "are waiting"]);
        await sleep(1000);
      }
      console.log("nobody waiting");
      return;
    }
    case "prep": {
      const br = await browser();
      // A new tab in the window of the call (the default cookie jar's last window).
      const { targetId } = await br.send("Target.createTarget", { url: "about:blank" });
      const { sessionId } = await br.send("Target.attachToTarget", { targetId, flatten: true });
      await br.send("Page.enable", {}, sessionId);
      const { frameTree } = await br.send("Page.getFrameTree", {}, sessionId);
      await br.send("Page.setDocumentContent", { frameId: frameTree.frame.id, html: PREP }, sessionId);
      await br.send("Target.activateTarget", { targetId });
      console.log(targetId);
      br.close();
      return;
    }
    case "front": {
      const t = (await list()).find((t) => t.url.includes(a));
      if (!t) throw new Error("no such tab");
      const br = await browser();
      await br.send("Target.activateTarget", { targetId: t.id });
      br.close();
      return;
    }
    case "close": {
      const br = await browser();
      await br.send("Target.closeTarget", { targetId: a });
      br.close();
      return;
    }
  }
  throw new Error(`unknown: ${cmd}`);
}
await main();
