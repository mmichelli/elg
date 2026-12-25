// Replays a meeting that was run through Elg's checklist models by
// demo/make.py.  The moment noted beside an item comes from that file; nothing
// here decides it.  The boxes are the visitor's to tick, as in the app.
const NO = document.documentElement.lang === "no";
const clock = s => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;
const hhmm = s => `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(Math.round(s % 60)).padStart(2, "0")}`;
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
  agendaEl.innerHTML = meeting.agenda.map(item =>
    `<li><label><input type="checkbox"><span class="box">${check}</span><span>${esc(item)}</span></label><span class="when"></span></li>`).join("");
  // Ticking a line turns its mark from talked about to done, as the app does.
  const mark = li => {
    li.classList.toggle("noted", !!li.dataset.note);
    li.querySelector(".when").textContent = li.dataset.note ? `${li.querySelector("input").checked ? "✓" : "💬"} ${li.dataset.note}` : "";
  };
  agendaEl.addEventListener("change", e => mark(e.target.closest("li")));

  function reset() {
    timers.forEach(clearTimeout); timers = [];
    talkEl.innerHTML = "";
    for (const li of agendaEl.children) { delete li.dataset.note; li.querySelector("input").checked = false; mark(li); }
  }
  function say(turn) {
    const li = document.createElement("li");
    li.innerHTML = `<span class="who"></span><span class="at">${clock(turn.at)}</span><span class="said"></span>`;
    li.querySelector(".who").textContent = turn.who;
    li.querySelector(".said").textContent = turn.said;
    talkEl.append(li);
    talkEl.scrollTop = talkEl.scrollHeight;
    if (turn.notes.length) li.classList.add("came");
    for (const i of turn.notes) {
      const item = agendaEl.children[i];
      item.dataset.note = `${turn.who} ${hhmm(turn.at)}`;
      mark(item);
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
  const people = [...new Set(m.turns.map(x => x.who))];
  const noted = {};
  m.turns.forEach(x => x.notes.forEach(i => { if (!(i in noted)) noted[i] = x; }));
  const wl = s => `<a class="wl" href="#" tabindex="-1">${esc(s)}</a>`;
  let h = `<h3>${esc(m.title)}</h3><p class="meta">2026-12-03, ${Math.ceil(m.turns[m.turns.length - 1].at / 60)} min</p>`;
  h += `<p class="meta">${t.ppl}: ${people.map(wl).join(", ")}</p><p class="meta">${t.tr}: ${wl(m.title + " " + t.transcript)}</p>`;
  h += `<h4>${t.notes}</h4><ul>` + m.agenda.map((a, i) => {
    const x = noted[i];
    return `<li><span class="cb"></span><span>${esc(a)}${x ? ` 💬 ${wl(x.who + " " + hhmm(x.at))}` : ""}</span></li>`;
  }).join("") + "</ul>";
  // The lines the checker called a decision or an action.
  const picked = m.turns.filter(x => x.kind === "decision" || x.kind === "action");
  if (picked.length) h += `<h4>${t.dec}</h4><ul>` + picked.map(x =>
    `<li><span><span class="k">${t.kinds[x.kind]}:</span> ${esc(x.said)} <span class="src">(<b>${esc(x.who)}</b>, ${hhmm(x.at)})</span></span></li>`).join("") + "</ul>";
  panel.querySelector(".note").innerHTML = h;
  panel.querySelector(".note-name").textContent = m.title;
}

// The key that adds what was said: the question is written, people talk, the
// key goes down, the list comes up, and the pick lands under the question.
// The page holds the end of it; this only plays the way there.
document.querySelectorAll(".keep").forEach(keep => {
  const q = keep.querySelector(".q"), kept = keep.querySelector(".kept"), pick = keep.querySelector(".pick");
  const turns = [...keep.querySelectorAll(".transcript li")], keys = keep.querySelector(".keys");
  const first = pick.querySelector("li"), question = q.textContent;
  if (/Mac/.test(navigator.userAgent)) keys.querySelectorAll("kbd").forEach((k, i) => k.textContent = ["⇧", "⌘", "Return"][i]);
  pick.classList.add("wait");
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) { keep.querySelector(".replay").hidden = true; return; }
  let timers = [];
  const at = (ms, f) => timers.push(setTimeout(f, ms));
  function play() {
    timers.forEach(clearTimeout); timers = [];
    [kept, pick, ...turns].forEach(e => e.classList.add("wait"));
    kept.classList.remove("new"); first.classList.remove("chosen"); keys.classList.remove("down");
    q.textContent = ""; q.classList.add("typing");
    let t = 500;
    for (let i = 1; i <= question.length; i++) at(t += 55, () => q.textContent = question.slice(0, i));
    at(t += 400, () => q.classList.remove("typing"));
    for (const turn of turns) at(t += 1500, () => turn.classList.remove("wait"));
    at(t += 1300, () => keys.classList.add("down"));
    at(t += 260, () => { keys.classList.remove("down"); pick.classList.remove("wait"); });
    at(t += 1700, () => first.classList.add("chosen"));
    at(t += 800, () => { pick.classList.add("wait"); kept.classList.remove("wait"); kept.classList.add("new"); });
    at(t += 900, () => kept.classList.remove("new"));
  }
  keep.querySelector(".replay").addEventListener("click", play);
  new IntersectionObserver((entries, seen) => {
    if (entries.some(e => e.isIntersecting)) { seen.disconnect(); play(); }
  }, { threshold: 0.5 }).observe(keep);
});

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

// On a phone the pages in the bar slide sideways: the one you are on is brought into view.
document.querySelector(".bar .pages [aria-current]")?.scrollIntoView({ block: "nearest", inline: "center" });
