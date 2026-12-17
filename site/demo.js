// Replays demo/demo.json: a meeting run through Elg's checklist model by
// demo/make.py.  The ticks come from that file; nothing here decides them.
(async function () {
  const agendaEl = document.getElementById("agenda");
  const talkEl = document.getElementById("transcript");
  const replay = document.getElementById("replay");
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const SPEED = 3;           // the meeting plays three times faster than it was spoken
  let meeting;
  const src = document.querySelector(".demo").dataset.src || "demo/demo.json";
  try { meeting = await (await fetch(src)).json(); } catch { return; }
  note(meeting);
  document.getElementById("demo-title").textContent = meeting.title;

  const clock = s => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;
  const check = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5l3.2 3.2L13 5"/></svg>';
  let timers = [];

  function reset() {
    timers.forEach(clearTimeout); timers = [];
    talkEl.innerHTML = "";
    agendaEl.innerHTML = meeting.agenda.map(item =>
      `<li><span class="box">${check}</span><span>${item}</span><span class="when"></span></li>`).join("");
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
      item.setAttribute("aria-label", `${meeting.agenda[i]}: ticked at ${clock(turn.at)}`);
    }
  }

  function play() {
    reset();
    if (still) { meeting.turns.forEach(say); return; }
    const start = meeting.turns[0].at;
    for (const turn of meeting.turns) timers.push(setTimeout(() => say(turn), (turn.at - start) * 1000 / SPEED + 600));
  }

  replay.addEventListener("click", play);
  // Start when the demo comes into view, once.
  new IntersectionObserver((entries, seen) => {
    if (entries.some(e => e.isIntersecting)) { seen.disconnect(); play(); }
  }, { threshold: 0.35 }).observe(document.querySelector(".demo"));
  reset();
})();

// The same meeting, as the note Elg writes into the vault (crates/core/src/meeting.rs, render).
function note(m) {
  const el = document.getElementById("note");
  if (!el) return;
  const t = (document.documentElement.lang === "no")
    ? { notes: "Notater", dec: "Beslutninger og oppgaver", ppl: "Deltakere", tr: "Transkripsjon", kinds: { decision: "Beslutning", action: "Oppgave", question: "Spørsmål" }, min: "min", transcript: "transkripsjon" }
    : { notes: "Notes", dec: "Decisions and action items", ppl: "People", tr: "Transcript", kinds: { decision: "Decision", action: "Action", question: "Question" }, min: "min", transcript: "transcript" };
  const esc = s => s.replace(/[&<>]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]);
  const clock = s => `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(Math.round(s % 60)).padStart(2, "0")}`;
  const people = [...new Set(m.turns.map(x => x.who))];
  const ticked = {};
  m.turns.forEach(x => x.ticks.forEach(i => { if (!(i in ticked)) ticked[i] = x; }));
  const last = m.turns[m.turns.length - 1].at;
  const wl = s => `<a class="wl" href="#" tabindex="-1">${esc(s)}</a>`;
  let h = `<h3>${esc(m.title)}</h3><p class="meta">2026-12-03 · ${Math.ceil(last / 60)} ${t.min}</p>`;
  h += `<p class="meta">${t.ppl}: ${people.map(wl).join(", ")}</p><p class="meta">${t.tr}: ${wl(m.title + " " + t.transcript)}</p>`;
  h += `<h4>${t.notes}</h4><ul>` + m.agenda.map((a, i) => {
    const x = ticked[i];
    return `<li><span class="cb${x ? " on" : ""}"></span><span>${esc(a)}${x ? ` ✓ ${wl(clock(x.at))}` : ""}</span></li>`;
  }).join("") + "</ul>";
  const picked = m.turns.filter(x => t.kinds[x.kind]);
  if (picked.length) h += `<h4>${t.dec}</h4><ul>` + picked.map(x =>
    `<li><span>- <span class="k">${t.kinds[x.kind]}:</span> ${esc(x.said)} <span class="src">(<b>${esc(x.who)}</b>, ${clock(x.at)})</span></span></li>`).join("") + "</ul>";
  el.innerHTML = h;
}

// The two-language transcript shows its lines one by one, once, when seen.
(function () {
  const lang = document.querySelector(".lang");
  if (!lang) return;
  const lines = [...lang.querySelectorAll(".lines li")];
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) { lang.classList.add("shown"); return; }
  lines.forEach((li, i) => li.style.transitionDelay = `${i * 0.55}s`);
  new IntersectionObserver((e, seen) => {
    if (e.some(x => x.isIntersecting)) { seen.disconnect(); lang.classList.add("shown"); }
  }, { threshold: 0.4 }).observe(lang);
})();

// The download for this computer is the one filled in.
(function () {
  const ua = navigator.userAgent;
  const os = /Mac/.test(ua) ? "mac" : /Win/.test(ua) ? "windows" : /Linux|X11/.test(ua) ? "linux" : "";
  const mine = document.querySelector(`.platforms [data-os="${os}"]`);
  if (!mine) return;
  mine.classList.add("yours");
  const label = { mac: "Download for Mac", windows: "Download for Windows", linux: "Download for Linux" }[os];
  const get = document.getElementById("get");
  get.textContent = label;
  get.href = mine.querySelector("a").href;
})();
