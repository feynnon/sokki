// The launch cockpit page (GET /cockpit): draws /launch-metrics in the
// browser, no LLM and no PostHog key involved. Unlisted: noindex, and the
// Worker's robots.txt disallows everything. See docs/launch-cockpit.md.
// Plain JS without template literals, so the page fits in String.raw.
export const COCKPIT_HTML = String.raw`<!doctype html>
<html lang="de">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex,nofollow">
<title>Sokki Launch-Cockpit</title>
<style>
:root{--bg:#0E0F11;--surface:#16171A;--line:#26282D;--fg:#ECEDEF;--muted:#9A9DA4;--accent:#8AB4FF;
--c1:#8AB4FF;--c2:#F2A65A;--c3:#7CC4A4;--c4:#8E929A;--c5:#C89BF0;color-scheme:dark}
@media (prefers-color-scheme:light){:root{--bg:#F6F6F7;--surface:#FFFFFF;--line:#E3E4E7;--fg:#17181B;--muted:#62656C;
--accent:#3567CC;--c1:#3567CC;--c2:#D9822B;--c3:#2F9A6E;--c4:#8E929A;--c5:#8A5CC8;color-scheme:light}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.45 -apple-system,BlinkMacSystemFont,"SF Pro Text",system-ui,sans-serif}
main{max-width:980px;margin:0 auto;padding:28px 16px 60px;display:grid;gap:28px}
h1{font-size:26px;font-weight:600;margin:0;letter-spacing:-.01em}
h2{font-size:16px;font-weight:600;margin:0 0 4px}
.take{margin:8px 0 0;max-width:70ch}
.stand,.note,section>p{color:var(--muted);font-size:13px;margin:4px 0 0;max-width:74ch}
section>p{margin:0 0 12px}
.kpis{display:grid;grid-template-columns:repeat(auto-fit,minmax(160px,1fr));gap:12px}
.card{background:var(--surface);border:1px solid var(--line);border-radius:12px;padding:14px 16px;min-width:0}
.kl{font-size:12px;color:var(--muted)}
.kv{font-size:26px;font-weight:600;font-variant-numeric:tabular-nums;margin-top:4px}
.ks{font-size:12px;color:var(--muted);margin-top:2px;font-variant-numeric:tabular-nums}
.two{display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:28px}
.legend{display:flex;flex-wrap:wrap;gap:12px;font-size:12px;color:var(--muted);margin-bottom:8px}
.legend span{display:inline-flex;align-items:center;gap:6px}
.legend i{width:10px;height:10px;border-radius:2px;display:inline-block}
.chart{position:relative}
.chart svg{display:block;width:100%}
.chart text{fill:var(--muted);font-size:11px}
.tip{position:absolute;top:6px;pointer-events:none;background:var(--surface);border:1px solid var(--line);border-radius:8px;
padding:6px 10px;font-size:12px;white-space:nowrap;font-variant-numeric:tabular-nums;box-shadow:0 4px 16px rgba(0,0,0,.25)}
.tip b{display:block;margin-bottom:2px}
.wrap{overflow-x:auto}
table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums;font-size:14px}
th,td{text-align:right;padding:6px 10px;border-bottom:1px solid var(--line)}
th:first-child,td:first-child{text-align:left}
th{font-weight:500;color:var(--muted);font-size:12px}
td.path{max-width:340px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
dl{display:grid;grid-template-columns:1fr auto;gap:8px 16px;margin:0;font-variant-numeric:tabular-nums}
dt{color:var(--muted)}dd{margin:0;text-align:right}
.empty{color:var(--muted);font-size:13px}
details summary{cursor:pointer;color:var(--muted)}
details ul{color:var(--muted);font-size:13px;line-height:1.55;max-width:76ch;padding-left:1.2em}
.err{color:#F28B82}
.hero{display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:16px}
.hero .card{padding:20px 22px;display:grid;gap:6px;align-content:start}
.hl{font-size:14px;font-weight:600}
.hv{font-size:44px;font-weight:650;letter-spacing:-.02em;font-variant-numeric:tabular-nums;line-height:1.1}
.hv small{font-size:16px;font-weight:500;color:var(--muted);letter-spacing:0;margin-left:6px}
.hs{font-size:13px;color:var(--muted);font-variant-numeric:tabular-nums}
.how{margin-top:8px;border-top:1px solid var(--line);padding-top:10px;font-size:13px;line-height:1.5;color:var(--muted)}
.how b{color:var(--fg);font-weight:600;display:block;margin-bottom:2px}
.pair{display:grid;grid-template-columns:1fr 1fr;gap:12px}
.raw{font-size:12px;color:var(--muted);text-transform:uppercase;letter-spacing:.06em;margin:0 0 -16px}
</style>
</head>
<body>
<main>
<header>
  <h1>Sokki Launch-Cockpit</h1>
  <p class="take" id="take">Lädt …</p>
  <p class="stand">Stand: <span id="stand">—</span> · Zahlen seit 24.11.2026 · rechnet der sokki.org-Zähler jede Stunde selbst aus (PostHog EU, GitHub), kein Agent</p>
</header>

<section class="hero" id="hero">
  <div class="card">
    <div class="hl">Echte Besucher auf sokki.org</div>
    <div class="hv" id="h-visits">—</div>
    <div class="hs" id="h-visits-sub">—</div>
    <div class="how"><b>Woher wissen wir das?</b>
      Ein Besuch zählt, wenn jemand von außen (Link, Suche, Lesezeichen) auf eine sokki.org-Seite kommt und sein Browser sie wirklich anzeigt: Dann lädt ein unsichtbares Zählbild am Seitenende. Bots und Scanner laden es fast nie. Klicks innerhalb der Seite zählen nicht neu. Ohne Cookie und ohne Besucher-Nummer: Wer zweimal kommt, zählt zweimal, wer das Bild blockiert, gar nicht. Gemessen seit 4.12.2026. <span id="h-visits-raw"></span>
    </div>
  </div>
  <div class="card">
    <div class="hl">Menschen, die Sokki täglich nutzen</div>
    <div class="hv" id="h-macs">—</div>
    <div class="hs" id="h-macs-sub">—</div>
    <div class="how"><b>Woher wissen wir das?</b>
      Jede laufende Sokki-App fragt eine Minute nach dem Start und dann alle 6 Stunden Wachzeit beim sokki.org-Zähler nach Neuigkeiten. Wir zählen nur diese Anfragen, nicht wer fragt. Ein Mac fragt 1- bis 5-mal am Tag, daher die Spanne: wenige Macs, die den ganzen Tag laufen, oder mehr, die kurz laufen. Ein Mac ≈ ein Mensch. Zählt ab Version 0.2.113 (ältere Apps aktualisieren sich von selbst); unsere eigenen Macs sind mit drin. Genauer wird es, sobald Macs mit „Share usage“ melden, wie oft sie fragen.
    </div>
  </div>
  <div class="card">
    <div class="hl">Macs, die Daten mit uns teilen</div>
    <div class="pair">
      <div><div class="hv" id="h-err">—</div><div class="hs">Fehlerberichte an</div></div>
      <div><div class="hv" id="h-rec">—</div><div class="hs">Alle Aufnahmen an</div></div>
    </div>
    <div class="hs" id="h-share-sub">—</div>
    <div class="how"><b>Woher wissen wir das?</b>
      Alle drei Schalter stehen in „Your data“ und sind aus, bis jemand sie selbst anschaltet. Mit „Send error reports“ oder „Share usage“ schickt die App einmal am Tag einen Bericht unter einer Zufalls-ID, und der Bericht sagt, welcher Schalter an ist. Gezählt werden IDs mit Bericht in den letzten 7 Tagen. „Share all my recordings“ meldet die App dem Zähler; schaltet jemand es aus, fällt der Mac sofort aus der Zahl. Unsere eigenen Macs sind mit drin.
    </div>
  </div>
</section>

<p class="raw">Rohzahlen</p>
<section class="kpis" id="kpis"></section>

<section>
  <h2>Seitenaufrufe pro Tag nach Quelle</h2>
  <p>Jeder Seitenaufruf auf sokki.org, reine Zählung ohne Besucher-Nummer. Quelle ist der Link-Tag (?s=hn, ?s=ph, ?s=linkedin) oder die verweisende Seite. Wer danach weiterklickt, zählt als „Direkt“.</p>
  <div class="legend" id="lg-src"></div><div class="chart" id="ch-src"></div>
</section>

<div class="two">
  <section>
    <h2>Downloads pro Tag</h2>
    <p>Klicks auf sokki.org/download und neue Zip-Downloads bei GitHub.</p>
    <div class="legend" id="lg-dl"></div><div class="chart" id="ch-dl"></div>
  </section>
  <section>
    <h2>App pro Tag</h2>
    <p>Update-Abfragen und Zähler-Abrufe sind Anfragen, nicht Macs (Start, dann alle 4 bzw. 6 Stunden). Erste Starts und aktive Installationen nur mit „Share usage“.</p>
    <div class="legend" id="lg-app"></div><div class="chart" id="ch-app"></div>
  </section>
</div>

<div class="two">
  <section>
    <h2>Woche-2-Retention</h2>
    <p>Von den Installationen einer Startwoche: Anteil mit einem Tagesbericht 7 bis 13 Tage danach.</p>
    <div class="wrap"><table><thead><tr><th>Startwoche</th><th>Installationen</th><th>Woche 2 aktiv</th><th>Retention</th></tr></thead><tbody id="tb-ret"></tbody></table></div>
  </section>
  <section>
    <h2>GitHub und Käufe</h2>
    <div class="card"><dl id="gh"></dl></div>
  </section>
</div>

<section>
  <h2>Seiten (letzte 30 Tage)</h2>
  <p>„Echt“ heißt: Der Browser hat die Seite angezeigt und das Zählbild geladen, was die meisten Bots nicht tun.</p>
  <div class="wrap"><table><thead><tr><th>Seite</th><th>Aufrufe</th><th>echt</th></tr></thead><tbody id="tb-pages"></tbody></table></div>
</section>

<div class="two">
  <section>
    <h2>Seitenübergänge (30 Tage)</h2>
    <div class="wrap"><table><thead><tr><th>Von</th><th>Nach</th><th>Klicks</th></tr></thead><tbody id="tb-trans"></tbody></table></div>
  </section>
  <section>
    <h2>Modell-Downloads über sokki.org</h2>
    <div class="wrap"><table><thead><tr><th>Datei</th><th>seit Start</th><th>7 Tage</th></tr></thead><tbody id="tb-models"></tbody></table></div>
  </section>
</div>

<section>
  <h2>Sprachmodelle in Benutzung (7 Tage, Macs mit „Share usage“)</h2>
  <div class="wrap"><table><thead><tr><th>Modell</th><th>Macs</th><th>Diktate</th><th>Meetings</th></tr></thead><tbody id="tb-inuse"></tbody></table></div>
</section>

<details>
  <summary>Was die Zahlen bedeuten und was sie nicht zeigen</summary>
  <ul>
    <li>Website: ein Cloudflare-Worker zählt jede ausgelieferte Seite, ohne Cookie und ohne Besucher-Nummer (seit 3.12. reine Zählung, § 25 TDDDG). Scanner, die sich als Browser ausgeben, zählen mit; „echte Aufrufe“ (Zählbild geladen) filtern die meisten raus.</li>
    <li>„Direkt“: kein fremder Verweis und kein Link-Tag. Slack, Mail und X senden oft keinen Verweis.</li>
    <li>Aktive Apps (geschätzt): Update-Abfragen geteilt durch die durchschnittlichen Abfragen pro Mac der Installationen mit „Share usage“ (14 Tage). Leer, solange keiner berichtet.</li>
    <li>Release-Downloads zählen Zip-Dateien; Update-Downloads sind die .tar.gz für Updates.</li>
    <li>Nur Summen pro Tag, Woche, Seite oder Datei. Keine IDs, keine IP-Adressen. Daten: <a href="/launch-metrics" style="color:var(--accent)">/launch-metrics</a> (JSON).</li>
  </ul>
</details>
</main>
<script>
(function () {
  var nf = new Intl.NumberFormat("de-DE");
  var pf = new Intl.NumberFormat("de-DE", { style: "percent", maximumFractionDigits: 0 });
  var NS = "http://www.w3.org/2000/svg";
  var DATA = null;
  function $(id) { return document.getElementById(id); }
  function n(v) { return Number(v) || 0; }
  function el(tag, text, cls) { var e = document.createElement(tag); if (text != null) e.textContent = text; if (cls) e.className = cls; return e; }
  function sum(rows, k) { return rows.reduce(function (a, r) { return a + n(r[k]); }, 0); }
  function lastNonZero(rows, k) { for (var i = rows.length - 1; i >= 0; i--) if (n(rows[i][k]) > 0) return rows[i]; return null; }
  function dm(day) { return day.slice(8, 10) + "." + day.slice(5, 7) + "."; }

  var SRC = [["views_hn", "Hacker News", "--c2"], ["views_ph", "Product Hunt", "--c5"], ["views_linkedin", "LinkedIn", "--c3"], ["views_direct", "Direkt", "--c1"], ["views_other", "Andere", "--c4"]];
  var DL = [["download_clicks", "Download-Klicks", "--c1"], ["zip_downloads", "Zip-Downloads", "--c2"]];
  var APP = [["update_checks", "Update-Abfragen", "--c1"], ["app_pings", "Zähler-Abrufe", "--c4"], ["first_starts", "Erste Starts", "--c2"], ["active_installs", "Aktive Installationen", "--c3"]];

  function legend(box, series) {
    box.replaceChildren.apply(box, series.map(function (s) {
      var sp = el("span"); var i = el("i"); i.style.background = "var(" + s[2] + ")"; sp.append(i, s[1]); return sp;
    }));
  }

  function bars(box, rows, series, stack) {
    box.replaceChildren();
    var W = box.clientWidth || 600, H = 220, L = 34, B = 22, T = 8;
    var total = function (r) { return stack ? series.reduce(function (a, s) { return a + n(r[s[0]]); }, 0) : Math.max.apply(null, series.map(function (s) { return n(r[s[0]]); })); };
    var max = Math.max(1, Math.max.apply(null, rows.map(total)));
    var step = Math.pow(10, Math.floor(Math.log10(max))); var top = Math.ceil(max / step) * step;
    var svg = document.createElementNS(NS, "svg"); svg.setAttribute("viewBox", "0 0 " + W + " " + H); svg.setAttribute("height", H);
    var y = function (v) { return T + (H - T - B) * (1 - v / top); };
    [0, top / 2, top].forEach(function (v) {
      var ln = document.createElementNS(NS, "line"); ln.setAttribute("x1", L); ln.setAttribute("x2", W); ln.setAttribute("y1", y(v)); ln.setAttribute("y2", y(v));
      ln.setAttribute("stroke", "var(--line)"); svg.append(ln);
      var tx = document.createElementNS(NS, "text"); tx.setAttribute("x", L - 6); tx.setAttribute("y", y(v) + 4); tx.setAttribute("text-anchor", "end"); tx.textContent = nf.format(v); svg.append(tx);
    });
    var bw = (W - L) / rows.length, pad = Math.max(1, bw * 0.18);
    rows.forEach(function (r, i) {
      var x0 = L + i * bw + pad / 2, w = bw - pad, acc = 0;
      series.forEach(function (s, j) {
        var v = n(r[s[0]]); if (!v) return;
        var rc = document.createElementNS(NS, "rect");
        var x = stack ? x0 : x0 + j * w / series.length, ww = stack ? w : w / series.length;
        var y1 = y(stack ? acc + v : v), y0 = y(stack ? acc : 0);
        rc.setAttribute("x", x); rc.setAttribute("width", Math.max(1, ww - (stack ? 0 : 1))); rc.setAttribute("y", y1); rc.setAttribute("height", Math.max(0.5, y0 - y1));
        rc.setAttribute("fill", "var(" + s[2] + ")"); rc.setAttribute("rx", 1.5); svg.append(rc);
        if (stack) acc += v;
      });
      var every = Math.ceil(rows.length / Math.max(2, Math.floor(W / 48)));
      if (i % every === 0 || i === rows.length - 1) {
        var tx = document.createElementNS(NS, "text"); tx.setAttribute("x", x0 + w / 2); tx.setAttribute("y", H - 6); tx.setAttribute("text-anchor", "middle"); tx.textContent = dm(r.day); svg.append(tx);
      }
    });
    var tip = el("div", null, "tip"); tip.hidden = true;
    svg.addEventListener("pointermove", function (ev) {
      var rect = svg.getBoundingClientRect(); var px = (ev.clientX - rect.left) * W / rect.width;
      var i = Math.floor((px - L) / bw); if (i < 0 || i >= rows.length) { tip.hidden = true; return; }
      var r = rows[i]; tip.replaceChildren(el("b", dm(r.day)));
      series.forEach(function (s) { tip.append(el("div", s[1] + ": " + nf.format(n(r[s[0]])))); });
      tip.hidden = false; tip.style.left = Math.min(Math.max(0, ev.clientX - rect.left + 12), box.clientWidth - tip.offsetWidth) + "px";
    });
    svg.addEventListener("pointerleave", function () { tip.hidden = true; });
    box.append(svg, tip);
  }

  function table(tb, rows, cols, empty) {
    tb.replaceChildren();
    if (!rows.length) { var tr = el("tr"); var td = el("td", empty, "empty"); td.colSpan = cols.length; tr.append(td); tb.append(tr); return; }
    rows.forEach(function (r) {
      var tr = el("tr");
      cols.forEach(function (c, i) { var v = typeof c === "function" ? c(r) : r[c]; var td = el("td", v == null || v === "" ? "—" : typeof v === "number" ? nf.format(v) : String(v)); if (i === 0) td.className = "path"; td.title = td.textContent; tr.append(td); });
      tb.append(tr);
    });
  }

  function kpi(label, value, sub) {
    var c = el("div", null, "card"); c.append(el("div", label, "kl"), el("div", value, "kv"), el("div", sub, "ks")); return c;
  }

  function range(lo, hi) { return lo === hi ? nf.format(lo) : nf.format(lo) + "–" + nf.format(hi); }

  function hero(rows) {
    var today = rows[rows.length - 1] || {}, yest = rows[rows.length - 2] || {};
    var week = rows.slice(-7);
    var wk = sum(week, "real_visits");
    $("h-visits").replaceChildren(document.createTextNode(nf.format(wk)), el("small", "letzte 7 Tage"));
    $("h-visits-sub").textContent = "heute bisher " + nf.format(n(today.real_visits)) + " · gestern " + nf.format(n(yest.real_visits)) +
      (rows.filter(function (r) { return r.day >= "2026-12-04"; }).length < 7 ? " · gemessen erst seit 4.12., 09:30 Uhr" : "");
    var pv = sum(week, "pageviews"), rv = sum(week, "rendered_views");
    $("h-visits-raw").textContent = pv ? "Zum Vergleich, 7 Tage: " + nf.format(pv) + " rohe Seitenaufrufe, davon " + nf.format(rv) + " von echten Browsern angezeigt." : "";

    // Last full day with app counts; today is still running.
    var y = yest, est = y.apps_estimate;
    $("h-macs").replaceChildren(document.createTextNode(est != null ? "ca. " + nf.format(est) : range(n(y.macs_low), n(y.macs_high))), el("small", "Macs gestern"));
    var full = rows.slice(-8, -1).filter(function (r) { return n(r.app_pings) > 0; });
    var lo = full.length ? Math.round(sum(full, "macs_low") / full.length) : 0, hi = full.length ? Math.round(sum(full, "macs_high") / full.length) : 0;
    $("h-macs-sub").textContent = (est != null ? "Spanne " + range(n(y.macs_low), n(y.macs_high)) + " · " : "") +
      "heute bisher mind. " + nf.format(n(today.macs_low)) + (full.length > 1 ? " · Schnitt " + range(lo, hi) + " (" + full.length + " Tage)" : "");
  }

  function share(sh) {
    function macs(x) { return nf.format(n(x)) + (n(x) === 1 ? " Mac" : " Macs"); }
    function big(id, x) { $(id).replaceChildren(document.createTextNode(nf.format(n(x))), el("small", n(x) === 1 ? "Mac" : "Macs")); }
    if (!sh) { $("h-share-sub").textContent = "noch nicht gezählt"; return; }
    big("h-err", sh.errors_7d);
    big("h-rec", sh.recordings_on);
    $("h-share-sub").textContent = "„Share usage“ an: " + macs(sh.usage_7d) + " · Aufnahmen geschickt, 7 Tage: " + macs(sh.recordings_7d);
  }

  function render() {
    var d = DATA; if (!d) return;
    var rows = d.daily.rows, gh = d.github || {};
    hero(rows);
    share(d.sharing);
    var today = rows[rows.length - 1] || {};
    var launch = sum(rows, "views_hn") + sum(rows, "views_ph") + sum(rows, "views_linkedin");
    var lastChecks = lastNonZero(rows, "update_checks"), lastEst = null;
    for (var i = rows.length - 1; i >= 0; i--) if (rows[i].apps_estimate != null) { lastEst = rows[i]; break; }
    var lastActive = lastNonZero(rows, "active_installs");
    var t = new Date(d.daily.updated_at);
    $("stand").textContent = t.toLocaleString("de-DE", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit", timeZone: "Europe/Berlin" }) + " Uhr";
    $("take").textContent = nf.format(sum(rows, "pageviews")) + " Seitenaufrufe seit dem 24.11., davon " + nf.format(launch) + " über HN, Product Hunt oder LinkedIn; " +
      nf.format(sum(rows, "download_clicks")) + " Download-Klicks und " + (gh.stars == null ? "—" : nf.format(gh.stars)) + " GitHub-Sterne.";
    var k = $("kpis"); k.replaceChildren(
      kpi("Seitenaufrufe seit Start", nf.format(sum(rows, "pageviews")), "heute " + nf.format(n(today.pageviews))),
      kpi("Echte Aufrufe", nf.format(sum(rows, "rendered_views")), "heute " + nf.format(n(today.rendered_views))),
      kpi("Download-Klicks", nf.format(sum(rows, "download_clicks")), "sokki.org/download"),
      kpi("Release-Downloads", gh.zip_downloads == null ? "—" : nf.format(gh.zip_downloads), "Zip, alle Releases"),
      kpi("Update-Abfragen", lastChecks ? nf.format(n(lastChecks.update_checks)) : "0", lastChecks ? "am " + dm(lastChecks.day) + ", Anfragen" : "noch keine"),
      kpi("Aktive Apps (geschätzt)", lastEst ? nf.format(lastEst.apps_estimate) : "—", lastEst ? "am " + dm(lastEst.day) : "noch kein Bericht"),
      kpi("Erste Starts", nf.format(sum(rows, "first_starts")), "mit „Share usage“"),
      kpi("Aktive Installationen", lastActive ? nf.format(n(lastActive.active_installs)) : "0", lastActive ? "am " + dm(lastActive.day) : "noch keine"),
      kpi("GitHub-Sterne", gh.stars == null ? "—" : nf.format(gh.stars), "feynnon/sokki"),
      kpi("Käufe", d.sales && d.sales.purchases != null ? nf.format(d.sales.purchases) : "—", d.sales ? d.sales.status : "")
    );
    legend($("lg-src"), SRC); legend($("lg-dl"), DL); legend($("lg-app"), APP);
    bars($("ch-src"), rows, SRC, true); bars($("ch-dl"), rows, DL, false); bars($("ch-app"), rows, APP, false);
    table($("tb-ret"), d.retention.rows, [function (r) { return "ab " + dm(r.cohort); }, "installs", "week2_active",
      function (r) { return r.complete ? (r.week2_rate == null ? "—" : pf.format(r.week2_rate)) : "läuft noch"; }], "Noch keine Installation mit „Share usage“.");
    var dl = $("gh"); dl.replaceChildren();
    [["Sterne", gh.stars], ["Forks", gh.forks], ["Zip-Downloads (neue Installationen)", gh.zip_downloads], ["Update-Downloads (bestehende Apps)", gh.update_downloads],
     ["Neuestes Release", gh.latest_release], ["Käufe (Paddle)", d.sales ? d.sales.status : "—"]].forEach(function (p) {
      dl.append(el("dt", p[0]), el("dd", p[1] == null ? "—" : typeof p[1] === "number" ? nf.format(p[1]) : String(p[1])));
    });
    table($("tb-pages"), d.pages.rows, ["page", "views", "rendered"], "Noch keine.");
    table($("tb-trans"), d.transitions.rows, ["from", "to", "count"], "Noch keine Klicks zwischen Seiten.");
    table($("tb-models"), d.models.rows, ["file", "downloads", "last_7_days"], "Noch keine.");
    table($("tb-inuse"), d.models_in_use ? d.models_in_use.rows : [], ["model", "macs", "dictations", "meetings"], "Noch keine Berichte.");
  }

  function load() {
    fetch("/launch-metrics", { cache: "no-store" }).then(function (r) {
      if (!r.ok) throw new Error(r.status === 503 ? "Die erste Berechnung läuft, in einer Minute neu laden." : "Fehler " + r.status);
      return r.json();
    }).then(function (d) { DATA = d; render(); }).catch(function (e) { var t = $("take"); t.textContent = String(e.message || e); t.className = "take err"; });
  }
  load();
  setInterval(load, 10 * 60 * 1000);
  var rw; window.addEventListener("resize", function () { clearTimeout(rw); rw = setTimeout(render, 150); });
})();
</script>
</body>
</html>
`;
