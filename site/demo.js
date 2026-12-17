// Replays demo/demo.json: a meeting run through Elg's checklist model by
// demo/make.py.  The ticks come from that file; nothing here decides them.
(async function () {
  const agendaEl = document.getElementById("agenda");
  const talkEl = document.getElementById("transcript");
  const replay = document.getElementById("replay");
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const SPEED = 3;           // the meeting plays three times faster than it was spoken
  let meeting;
  try { meeting = await (await fetch("demo/demo.json")).json(); } catch { return; }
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
