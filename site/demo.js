// Replays a meeting that was run through Elg's checklist model by
// demo/make.py.  The ticks come from that file; nothing here decides them.
const NO = document.documentElement.lang === "no";
const clock = s => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;
const esc = s => s.replace(/[&<>]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]);

(async function () {
  const demo = document.querySelector(".demo");
  const vaults = document.querySelectorAll(".vault");
  if (!demo && !vaults.length) return;
  let meeting;
  try { meeting = await (await fetch(NO ? "/demo/demo-no.json" : "/demo/demo.json")).json(); } catch { return; }
  vaults.forEach(v => note(v, meeting));
  if (demo) replay(demo, meeting);
})();

function replay(demo, meeting) {
  const agendaEl = demo.querySelector("#agenda"), talkEl = demo.querySelector("#transcript");
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const SPEED = 3;           // the meeting plays three times faster than it was spoken
  const check = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5l3.2 3.2L13 5"/></svg>';
  let timers = [];
  demo.querySelector("#demo-title").textContent = meeting.title;

  function reset() {
    timers.forEach(clearTimeout); timers = [];
    talkEl.innerHTML = "";
    agendaEl.innerHTML = meeting.agenda.map(item =>
      `<li><span class="box">${check}</span><span>${esc(item)}</span><span class="when"></span></li>`).join("");
  }
  function say(turn) {
    const li = document.createElement("li");
    li.innerHTML = `<span class="who"></span><span class="at">${clock(turn.at)}</span><span class="said"></span>`;
    li.querySelector(".who").textContent = turn.who;
    li.querySelector(".said").textContent = turn.said;
    talkEl.append(li);
    talkEl.scrollTop = talkEl.scrollHeight;
    if (turn.ticks.length) li.classList.add("settled");
    for (const i of turn.ticks) {
      const item = agendaEl.children[i];
      item.classList.add("done");
      item.querySelector(".when").textContent = `✓ ${clock(turn.at)}, ${turn.who}`;
    }
  }
  function play() {
    reset();
    if (still) { meeting.turns.forEach(say); return; }
    const start = meeting.turns[0].at;
    for (const turn of meeting.turns) timers.push(setTimeout(() => say(turn), (turn.at - start) * 1000 / SPEED + 600));
  }
  demo.querySelector("#replay").addEventListener("click", play);
  // Start when the demo comes into view, once.
  new IntersectionObserver((entries, seen) => {
    if (entries.some(e => e.isIntersecting)) { seen.disconnect(); play(); }
  }, { threshold: 0.35 }).observe(demo);
  reset();
}

// The same meeting, as the note Elg writes into the vault (crates/core/src/meeting.rs, render).
function note(panel, m) {
  const t = NO
    ? { notes: "Notater", dec: "Beslutninger og oppgaver", ppl: "Deltakere", tr: "Transkripsjon", transcript: "transkripsjon", kinds: { decision: "Beslutning", action: "Oppgave", question: "Spørsmål" } }
    : { notes: "Notes", dec: "Decisions and action items", ppl: "People", tr: "Transcript", transcript: "transcript", kinds: { decision: "Decision", action: "Action", question: "Question" } };
  const hhmm = s => `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(Math.round(s % 60)).padStart(2, "0")}`;
  const people = [...new Set(m.turns.map(x => x.who))];
  const ticked = {};
  m.turns.forEach(x => x.ticks.forEach(i => { if (!(i in ticked)) ticked[i] = x; }));
  const wl = s => `<a class="wl" href="#" tabindex="-1">${esc(s)}</a>`;
  let h = `<h3>${esc(m.title)}</h3><p class="meta">2026-12-03, ${Math.ceil(m.turns[m.turns.length - 1].at / 60)} min</p>`;
  h += `<p class="meta">${t.ppl}: ${people.map(wl).join(", ")}</p><p class="meta">${t.tr}: ${wl(m.title + " " + t.transcript)}</p>`;
  h += `<h4>${t.notes}</h4><ul>` + m.agenda.map((a, i) => {
    const x = ticked[i];
    return `<li><span class="cb${x ? " on" : ""}"></span><span>${esc(a)}${x ? ` ✓ ${wl(hhmm(x.at))}` : ""}</span></li>`;
  }).join("") + "</ul>";
  // Only the lines that settled an agenda item, so the picture shows what the ticks rest on.
  const picked = m.turns.filter(x => x.ticks.length && t.kinds[x.kind]);
  if (picked.length) h += `<h4>${t.dec}</h4><ul>` + picked.map(x =>
    `<li><span><span class="k">${t.kinds[x.kind]}:</span> ${esc(x.said)} <span class="src">(<b>${esc(x.who)}</b>, ${hhmm(x.at)})</span></span></li>`).join("") + "</ul>";
  panel.querySelector(".note").innerHTML = h;
  panel.querySelector(".note-name").textContent = m.title;
}

// The two-language transcript shows its lines one by one, once, when seen.
document.querySelectorAll(".lang").forEach(lang => {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) { lang.classList.add("shown"); return; }
  lang.querySelectorAll(".lines li").forEach((li, i) => li.style.transitionDelay = `${i * 0.55}s`);
  new IntersectionObserver((e, seen) => {
    if (e.some(x => x.isIntersecting)) { seen.disconnect(); lang.classList.add("shown"); }
  }, { threshold: 0.4 }).observe(lang);
});

// The download for this computer is the one filled in.
(function () {
  const ua = navigator.userAgent;
  const os = /Mac/.test(ua) ? "mac" : /Win/.test(ua) ? "windows" : /Linux|X11/.test(ua) ? "linux" : "";
  document.querySelectorAll(`.platforms [data-os="${os}"]`).forEach(li => li.classList.add("yours"));
  const get = document.getElementById("get");
  if (!get || !os) return;
  get.textContent = NO ? { mac: "Last ned for Mac", windows: "Last ned for Windows", linux: "Last ned for Linux" }[os]
                       : { mac: "Download for Mac", windows: "Download for Windows", linux: "Download for Linux" }[os];
})();

// The page is an agenda too: each section heading ticks as you read past it,
// with the time since the page opened.
(function () {
  const heads = document.querySelectorAll(".page-head ~ .more h2, .steps h2, .download h2");
  if (!heads.length) return;
  const opened = performance.now();
  const you = NO ? "deg" : "you";
  const svg = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5l3.2 3.2L13 5"/></svg>';
  heads.forEach(h => {
    h.classList.add("item");
    h.innerHTML = `<span class="box">${svg}</span><span>${h.innerHTML}</span><span class="when"></span>`;
  });
  const seen = new IntersectionObserver(entries => entries.forEach(e => {
    if (!e.isIntersecting) return;
    seen.unobserve(e.target);
    e.target.classList.add("done");
    e.target.querySelector(".when").textContent = `✓ ${clock((performance.now() - opened) / 1000)}, ${you}`;
  }), { rootMargin: "0px 0px -45% 0px" });
  heads.forEach(h => seen.observe(h));
})();
