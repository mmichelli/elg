#!/usr/bin/env python3
"""Builds the website (site/) in English and Norwegian.

    python3 web/build.py

Every page is written twice, once per language, from the same pieces, so the
two never drift apart.  Edit here, not in site/*.html.
"""
import os

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site")
V = "6"  # bump when style.css or demo.js changes, so browsers fetch them again
REL = "https://github.com/mmichelli/elg/releases/latest/download/"

SLUG = {
    "en": {"home": "", "agenda": "agenda/", "languages": "languages/", "notes": "notes/", "private": "private/", "download": "download/"},
    "no": {"home": "no/", "agenda": "no/agenda/", "languages": "no/sprak/", "notes": "no/notater/", "private": "no/personvern/", "download": "no/last-ned/"},
}
NAV = {"en": [("agenda", "Agenda"), ("languages", "Languages"), ("notes", "Notes"), ("private", "Privacy")],
       "no": [("agenda", "Agenda"), ("languages", "Språk"), ("notes", "Notater"), ("private", "Personvern")]}
CHECK = '<svg viewBox="0 0 16 16"><path d="M3 8.5l3.2 3.2L13 5"/></svg>'


def url(lang, page):
    return "/" + SLUG[lang][page]


def flag(lang, alt=""):
    f = "no" if lang == "no" else "gb"
    return f'<img class="flag" src="/img/flag-{f}.svg" alt="{alt}" width="22" height="16">'


def shell(lang, page, title, desc, body):
    other = "no" if lang == "en" else "en"
    t = (lambda en, no: en if lang == "en" else no)
    nav = "".join(f'<a href="{url(lang, p)}"{" aria-current=\"page\"" if p == page else ""}>{name}</a>' for p, name in NAV[lang])
    switch = (f'<a class="lang-switch" href="{url(other, page)}" hreflang="{other}" lang="{other}">'
              f'{flag(other)}{"Norsk" if other == "no" else "English"}</a>')
    return f"""<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{desc}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{desc}">
<meta property="og:image" content="https://elg.michelli.no/img/elg-hero.jpg">
<meta property="og:url" content="https://elg.michelli.no{url(lang, page)}">
<link rel="canonical" href="https://elg.michelli.no{url(lang, page)}">
<link rel="alternate" hreflang="en" href="https://elg.michelli.no{url('en', page)}">
<link rel="alternate" hreflang="no" href="https://elg.michelli.no{url('no', page)}">
<link rel="icon" href="/img/favicon.png">
<link rel="preload" href="/fonts/space-grotesk-700.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/style.css?v={V}">
</head>
<body>

<header class="bar">
  <a class="brand" href="{url(lang, 'home')}"><img src="/img/elg-icon.png" alt="" width="36" height="36"><span>Elg</span></a>
  <nav>
    {nav}
    <a class="nav-get" href="{url(lang, 'download')}">{t("Download", "Last ned")}</a>
    {switch}
  </nav>
</header>

<main>
{body}
</main>

<footer>
  <p class="motto">{t('All ears. Nothing missed. <span lang="no">Alle ører. Ingenting går tapt.</span>', 'Alle ører. Ingenting går tapt. <span lang="en">All ears. Nothing missed.</span>')}</p>
  <p class="footer-nav">{"".join(f'<a href="{url(lang, p)}">{n}</a>' for p, n in NAV[lang])}<a href="{url(lang, 'download')}">{t("Download", "Last ned")}</a><a href="https://github.com/mmichelli/elg">{t("Source", "Kildekode")}</a><a href="https://github.com/mmichelli/elg/blob/main/docs/guide.md">{t("User guide", "Brukerveiledning")}</a></p>
  <p class="fine">{t("Elg is free and open source under the MIT licence.", "Elg er gratis og åpen kildekode, med MIT-lisens.")}</p>
</footer>

<script src="/demo.js?v={V}"></script>
</body>
</html>
"""


# ---- The pictures: each shows one thing Elg does. -------------------------

def replay(lang):
    t = (lambda en, no: en if lang == "en" else no)
    src = "/demo/demo.json" if lang == "en" else "/demo/demo-no.json"
    return f"""<section class="demo window" data-src="{src}" aria-label="{t('A meeting, replayed', 'Et møte, spilt av')}">
  <p class="chrome"><span class="dots"><i></i><i></i><i></i></span><span class="rec"><span class="dot"></span>{t('Listening', 'Lytter')}</span></p>
  <div class="sheet notes">
    <p class="sheet-title" id="demo-title"></p>
    <ul class="agenda" id="agenda"></ul>
  </div>
  <div class="sheet talk">
    <ol class="transcript" id="transcript" aria-live="polite"></ol>
  </div>
  <div class="demo-foot">
    <p class="fine">{t('A short pricing meeting, played back. Elg did the ticking.', 'Et kort prismøte, spilt av. Elg krysset av.')} <a href="https://github.com/mmichelli/elg/tree/main/site/demo">{t('How we made this', 'Slik laget vi dette')}</a></p>
    <button class="replay" id="replay" type="button">{t('Replay', 'Spill av igjen')}</button>
  </div>
</section>"""


def mini(lang):
    t = (lambda en, no: en if lang == "en" else no)
    rows = [(t("Who covers support in July", "Hvem tar support i juli"), "4:12, Kari"),
            (t("New office chairs", "Nye kontorstoler"), "9:40, Ola"),
            (t("Summer party date", "Dato for sommerfesten"), None)]
    li = "".join(f'<li class="done"><span class="box">{CHECK}</span>{a}<span class="when">✓ {w}</span></li>' if w
                 else f'<li><span class="box"></span>{a}</li>' for a, w in rows)
    return f'<div class="mini" aria-hidden="true"><p class="mini-title">{t("Monday planning", "Mandagsmøte")}</p><ul>{li}</ul></div>'


def lang_panel(lang):
    t = (lambda en, no: en if lang == "en" else no)
    lines = [("Kari", "no", "Skal vi ta budsjettet først?"),
             ("Sam", "en", "Sure, budget first. We're about forty thousand over on travel."),
             ("Kari", "no", "Førti tusen? Da må vi kutte noe før jul."),
             ("Sam", "en", "The Oslo offsite is the big one. We could do it online."),
             ("Kari", "no", "Ok."),
             ("Kari", "no", "Ola, kan du sjekke hva vi sparer på det?"),
             ("Ola", "no", "Ja, jeg har tallene til fredag.")]
    alt = {"no": t("Norwegian", "Norsk"), "en": t("English", "Engelsk")}
    li = []
    for who, l, said in lines:
        f = '<img class="flag" src="/img/flag-%s.svg" alt="%s" width="22" height="16">' % ("no" if l == "no" else "gb", alt[l])
        aside = ' class="aside"' if said == "Ok." else ""
        note = f'<span class="note">{t("still Norwegian", "fortsatt norsk")}</span>' if aside else ""
        li.append(f'<li{aside}><span class="who">{who}</span>{f}<span class="said" lang="{l}">{said}{note}</span></li>')
    return f"""<figure class="panel lang" aria-label="{t('A transcript that switches between Norwegian and English', 'En transkripsjon som veksler mellom norsk og engelsk')}">
    <p class="panel-title">{t('Budget check-in', 'Budsjettprat')} <span class="flags">{flag('no')}{flag('en')}</span></p>
    <ol class="lines">{''.join(li)}</ol>
  </figure>"""


def vault_panel(lang):
    t = (lambda en, no: en if lang == "en" else no)
    return f"""<figure class="panel vault" aria-label="{t('The meeting as a note in Obsidian', 'Møtet som et notat i Obsidian')}">
    <p class="vault-bar"><span class="dots"><i></i><i></i><i></i></span><span class="path">{t('Meetings', 'Møter')} / <b class="note-name"></b>.md</span></p>
    <div class="note"></div>
  </figure>"""


def desk_panel(lang):
    t = (lambda en, no: en if lang == "en" else no)
    rows = [(t("Speech to text", "Tale til tekst"), t("This computer", "Denne maskinen"), ""),
            (t("Notes", "Notater"), t("This computer", "Denne maskinen"), ""),
            (t("Audio", "Lyd"), t("Not kept", "Lagres ikke"), ""),
            (t("Cloud services", "Skytjenester"), t("Off", "Av"), ' class="off"')]
    dl = "".join(f"<div><dt>{a}</dt><dd{c}>{b}</dd></div>" for a, b, c in rows)
    return f"""<figure class="panel desk" aria-label="{t('A video call with Elg beside it, everything on this computer', 'En videosamtale med Elg ved siden av, alt på denne maskinen')}">
    <div class="call">
      <span class="tile">KH</span><span class="tile">SL</span><span class="tile">OB</span><span class="tile me">{t('You', 'Deg')}</span>
      <p class="call-bar"><i></i><i></i><i class="hang"></i></p>
    </div>
    <div class="side">
      <p class="rec"><span class="dot"></span>{t('Listening', 'Lytter')}</p>
      <dl>{dl}</dl>
      <p class="bot">{t('No one else joined the call.', 'Ingen andre ble med i samtalen.')}</p>
    </div>
  </figure>"""


def platforms(lang):
    t = (lambda en, no: en if lang == "en" else no)
    return f"""<ul class="platforms">
    <li data-os="mac"><a class="button" href="{REL}Elg.dmg">Mac</a><span class="fine">{t("macOS 14.6 or later, Apple silicon. Drag Elg to Applications. It isn't signed by Apple yet, so the first time, right-click it and choose Open.", "macOS 14.6 eller nyere, Apple silicon. Dra Elg til Programmer. Den er ikke signert av Apple ennå, så første gang høyreklikker du og velger Åpne.")}</span></li>
    <li data-os="windows"><a class="button" href="{REL}Elg-Setup.exe">Windows</a><span class="fine">{t("Installs for you alone, no administrator needed. It isn't code-signed yet, so Windows asks you to confirm.", "Installeres bare for deg, uten administrator. Den er ikke kodesignert ennå, så Windows ber deg bekrefte.")}</span></li>
    <li data-os="linux"><a class="button" href="{REL}elg-linux-x86_64.tar.gz">Linux</a><span class="fine">{t("x86-64. Unpack and run <code>install.sh</code>. Needs GTK 4 and libadwaita, and follows your theme.", "x86-64. Pakk ut og kjør <code>install.sh</code>. Trenger GTK 4 og libadwaita, og følger temaet ditt.")}</span></li>
  </ul>"""


def facts(items):
    return '<div class="facts">' + "".join(f"<div><h3>{h}</h3><p>{p}</p></div>" for h, p in items) + "</div>"


def more(lang, page, label):
    return f'<p class="more-link"><a href="{url(lang, page)}">{label}</a></p>'


def page_head(h1, lede):
    return f'<section class="page-head"><h1>{h1}</h1><p class="lede">{lede}</p></section>'


# ---- The pages. ------------------------------------------------------------

def home(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = f"""<section class="hero">
  <div class="hero-text">
    <h1>{t("Your agenda ticks itself off while you&nbsp;talk.", "Agendaen krysser seg av mens dere&nbsp;snakker.")}</h1>
    <div class="hero-side">
      <p class="lede">{t("Write down what you need to get through. Elg listens along, and when something gets decided you see it ticked off, with who said it and when.", "Skriv ned det dere skal gjennom. Elg lytter med, og når noe blir bestemt, ser du det krysset av, med hvem som sa det og når.")}</p>
      <p class="get"><a class="button" id="get" href="{url(lang, 'download')}">{t("Download Elg", "Last ned Elg")}</a><span class="fine">{t("Free. Runs on your own computer.", "Gratis. Kjører på din egen maskin.")}</span></p>
    </div>
  </div>
  <div class="stage">
    <img class="moose" src="/img/elg-hero.webp" alt="{t('Elg the moose, in headphones, on a video call with an agenda on a clipboard', 'Elgen med hodetelefoner i en videosamtale, med agendaen på et skriveark')}" width="616" height="588">
    {replay(lang)}
  </div>
</section>

<section class="entry first">
  <div class="entry-text">
    <h2>{t("I've got five things to get through in half an hour.", "Vi har fem ting å rekke på en halvtime.")}</h2>
    <p>{t("Put the agenda in, then just talk. Elg ticks off what gets settled, so nothing gets squeezed into the last two minutes.", "Skriv inn agendaen og bare snakk. Elg krysser av det som blir avgjort, så ingenting blir klemt inn de siste to minuttene.")}</p>
    {more(lang, 'agenda', t('How the ticking works', 'Slik fungerer avkryssingen'))}
  </div>
</section>

<section class="entry navy">
  <div class="entry-text">
    <h2>{t("Half the meeting is in Norwegian.", "Halve møtet er på engelsk.")}</h2>
    <p>{t('So is the transcript. Each line is written in the language it was said in, and a quick "ok" won\'t confuse it.', 'Det blir transkripsjonen også. Hver linje skrives på språket den ble sagt på, og et kjapt «ok» bringer den ikke ut av kurs.')}</p>
    {more(lang, 'languages', t('Languages and voices', 'Språk og stemmer'))}
  </div>
  {lang_panel(lang)}
</section>

<section class="entry flip">
  <div class="entry-text">
    <h2>{t("I want the notes where the rest of my notes are.", "Jeg vil ha notatene der resten av notatene mine er.")}</h2>
    <p>{t("Every meeting is a note in your Obsidian vault, with the people linked and each tick pointing to the moment it was said.", "Hvert møte blir et notat i Obsidian-hvelvet ditt, med personene lenket og hvert kryss pekende til øyeblikket det ble sagt.")}</p>
    {more(lang, 'notes', t('What the notes look like', 'Slik ser notatene ut'))}
  </div>
  {vault_panel(lang)}
</section>

<section class="entry antler">
  <div class="entry-text">
    <h2>{t("My company won't let a note&#8209;taker bot into our calls.", "Jobben slipper ikke inn notatroboter i møtene.")}</h2>
    <p>{t("Elg doesn't join the call. Everything happens on your laptop, and the audio isn't kept.", "Elg blir ikke med i samtalen. Alt skjer på din egen maskin, og lyden lagres ikke.")}</p>
    {more(lang, 'private', t('What stays on your computer', 'Hva som blir på maskinen din'))}
  </div>
  {desk_panel(lang)}
</section>

<section class="more">
  <h2>{t("And the small things", "Og de små tingene")}</h2>
  {facts([
    (t("Ready when the call is", "Klar når samtalen starter"), t("Starts from your calendar, or offers itself when Zoom or Teams opens the mic.", "Starter fra kalenderen, eller tilbyr seg når Zoom eller Teams tar mikrofonen.")),
    (t("Learns voices", "Lærer stemmer"), t("Name someone once and Elg knows them next time.", "Gi noen et navn én gang, så kjenner Elg dem igjen neste gang.")),
    (t("Follow-ups", "Oppfølging"), t("Last time's decisions are already in your notes.", "Beslutningene fra sist ligger allerede i notatene.")),
    (t("A summary that only quotes", "Et sammendrag som bare siterer"), t("Real lines, with who said them and when.", "Ekte replikker, med hvem som sa dem og når.")),
  ])}
</section>

<section class="download" id="download">
  <h2>{t("Download", "Last ned")}</h2>
  {platforms(lang)}
  <p>{t('Then click <b>Get the models</b>: a one-time download of about 3 GB.', 'Klikk så <b>Hent modellene</b>: en engangsnedlasting på rundt 3 GB.')} <a href="{url(lang, 'download')}">{t('Setting up', 'Komme i gang')}</a></p>
</section>"""
    return (t("Elg: your agenda ticks itself off while you talk", "Elg: agendaen krysser seg av mens dere snakker"),
            t("A free meeting notepad that runs on your computer. Bring the agenda; Elg ticks each item when the meeting settles it. English, Norwegian, or both.",
              "En gratis møteblokk som kjører på din egen maskin. Ta med agendaen, så krysser Elg av hvert punkt når møtet avgjør det. Norsk, engelsk eller begge deler."), body)


def agenda(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("The agenda that keeps up with you", "Agendaen som henger med"),
                     t("Write the agenda as a checklist. Talk as you normally would. Each item ticks when the meeting settles it.",
                       "Skriv agendaen som en sjekkliste. Snakk som dere pleier. Hvert punkt krysses av når møtet avgjør det.")) + f"""
<section class="wide-demo stage">{replay(lang)}</section>
<section class="steps">
  <h2>{t("How it goes", "Slik går det for seg")}</h2>
  <ol>
    <li><h3>{t("Before the call", "Før møtet")}</h3><p>{t("Type the agenda, one item per line. Starting from your calendar fills in the title and the people.", "Skriv agendaen, ett punkt per linje. Starter du fra kalenderen, er tittel og deltakere fylt ut.")}</p></li>
    <li><h3>{t("While you talk", "Mens dere snakker")}</h3><p>{t("When something is agreed, the item ticks, with the time and who said it.", "Når dere blir enige om noe, krysses punktet av, med tidspunkt og hvem som sa det.")}</p></li>
    <li><h3>{t("Afterwards", "Etterpå")}</h3><p>{t("Click a tick to jump to the moment it happened in the transcript.", "Klikk på et kryss for å hoppe til øyeblikket i transkripsjonen.")}</p></li>
  </ol>
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("You have the last word", "Du har siste ord"), t("Tick or untick anything yourself and Elg leaves that box alone for the rest of the meeting.", "Krysser du av eller fjerner et kryss selv, lar Elg den boksen være resten av møtet.")),
    (t("Unsure means untouched", "Usikker betyr urørt"), t("If it isn't clear something was settled, the box stays open. A missed tick is easier to fix than a wrong one.", "Er det uklart om noe ble avgjort, står boksen åpen. Et glemt kryss er lettere å rette enn et feil kryss.")),
    (t("Not while you type", "Ikke mens du skriver"), t("A tick never lands on the line you're typing on. It waits until you move.", "Et kryss havner aldri på linjen du skriver på. Det venter til du går videre.")),
    (t("Decisions, actions, questions", "Beslutninger, oppgaver, spørsmål"), t("Lines that decide something or hand out a task are picked out for the notes, even when they're not on the agenda.", "Replikker som avgjør noe eller deler ut en oppgave plukkes ut til notatene, også når de ikke står på agendaen.")),
    (t("Follow-ups", "Oppfølging"), t("Start a follow-up and last time's decisions and action items are already in your notes.", "Start et oppfølgingsmøte, så ligger beslutninger og oppgaver fra sist allerede i notatene.")),
    (t("Keyboard first", "Tastaturet først"), t("Ctrl+Enter (⌘Return on a Mac) ticks or unticks the line you're on.", "Ctrl+Enter (⌘Retur på Mac) krysser av eller fjerner krysset på linjen du står på.")),
  ])}
</section>"""
    return (t("Elg: the agenda that keeps up with you", "Elg: agendaen som henger med"),
            t("Write the agenda as a checklist and Elg ticks each item when the meeting settles it, with who said it and when.",
              "Skriv agendaen som en sjekkliste, så krysser Elg av hvert punkt når møtet avgjør det, med hvem som sa det og når."), body)


def languages(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Norwegian, English, or both at once", "Norsk, engelsk eller begge deler"),
                     t("Each line is written in the language it was said in, even when people switch mid-meeting.",
                       "Hver linje skrives på språket den ble sagt på, også når folk bytter midt i møtet.")) + f"""
<section class="entry navy">
  <div class="entry-text">
    <h2>{t("Switching is fine", "Det går fint å bytte")}</h2>
    <p>{t("You tell Elg which languages your meetings use. It checks each stretch of speech and only picks from those, so a mixed meeting doesn't come out in the wrong language.", "Du forteller Elg hvilke språk møtene dine bruker. Den sjekker hver bit tale og velger bare blant dem, så et blandet møte ikke havner på feil språk.")}</p>
  </div>
  {lang_panel(lang)}
</section>
<section class="more">
  <h2>{t("Under the hood", "Under panseret")}</h2>
  {facts([
    (t("Norwegian from the National Library", "Norsk fra Nasjonalbiblioteket"), t("Norwegian goes to NB-Whisper, trained by the National Library on Norwegians actually talking.", "Norsk går til NB-Whisper, trent av Nasjonalbiblioteket på nordmenn som faktisk snakker.")),
    (t("25 European languages", "25 europeiske språk"), t("English and 24 others go to Parakeet, a fast speech model that runs well on an ordinary laptop.", "Engelsk og 24 andre går til Parakeet, en rask talemodell som går fint på en vanlig bærbar.")),
    (t("A laugh won't switch it", "En latter bytter ikke språk"), t("A speaker only changes language when Elg is sure, so a laugh or a short \"ok\" stays put.", "En taler bytter bare språk når Elg er sikker, så en latter eller et kort «ok» blir der det er.")),
    (t("Close behind", "Tett på"), t("Lines show up a couple of seconds after they're said, not at the end of the meeting.", "Replikkene dukker opp et par sekunder etter at de er sagt, ikke etter møtet.")),
  ])}
</section>
<section class="entry flip">
  <div class="entry-text">
    <h2>{t("Who said what", "Hvem sa hva")}</h2>
    <p>{t("Your microphone is you. Everyone else on the call is told apart by voice. Name a voice once, and next time Elg puts the name on by itself, about a second and a half after they start talking.", "Mikrofonen din er deg. Alle andre i samtalen skilles fra hverandre på stemmen. Gi en stemme et navn én gang, så setter Elg navnet på selv neste gang, halvannet sekund etter at de begynner å snakke.")}</p>
  </div>
  <figure class="panel people" aria-hidden="true">
    <p class="panel-title">{t('In this meeting', 'I dette møtet')}</p>
    <ul class="chips"><li class="me">{t('Me', 'Meg')}</li><li class="talking">Kari</li><li>Sam</li><li>Ola</li><li class="new">+</li></ul>
    <p class="fine chips-note">{t('Kari is talking. Elg knew her voice from last week.', 'Kari snakker. Elg kjente igjen stemmen hennes fra forrige uke.')}</p>
  </figure>
</section>"""
    return (t("Elg: Norwegian, English, or both at once", "Elg: norsk, engelsk eller begge deler"),
            t("Elg transcribes each line in the language it was said in, with the National Library's model for Norwegian.",
              "Elg transkriberer hver linje på språket den ble sagt på, med Nasjonalbibliotekets modell for norsk."), body)


def notes(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Notes that live with your other notes", "Notater som bor sammen med de andre notatene dine"),
                     t("Every meeting is an ordinary Markdown note in your vault. Nothing to sync, nothing to export.",
                       "Hvert møte er et vanlig Markdown-notat i hvelvet ditt. Ingenting å synkronisere, ingenting å eksportere.")) + f"""
<section class="entry">
  <div class="entry-text">
    <h2>{t("What gets saved", "Hva som lagres")}</h2>
    <p>{t("Your agenda with its ticks, the people as links, the decisions and action items, and the transcript in a file beside it. Each tick links to the line where it was said.", "Agendaen med kryssene, personene som lenker, beslutninger og oppgaver, og transkripsjonen i en egen fil ved siden av. Hvert kryss lenker til linjen der det ble sagt.")}</p>
  </div>
  {vault_panel(lang)}
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("People pages", "Personsider"), t("Everyone in a meeting is a link, so in Obsidian each person's page lists the meetings they were in.", "Alle i et møte er en lenke, så i Obsidian viser hver persons side møtene de var med i.")),
    (t("A summary that only quotes", "Et sammendrag som bare siterer"), t("The key points are lines people actually said, with who and when. Ask for it any time, even mid-meeting.", "Hovedpunktene er replikker folk faktisk sa, med hvem og når. Be om det når som helst, også midt i møtet.")),
    (t("Written notes, on your laptop", "Skrevne notater, på maskinen din"), t("After the meeting a small language model writes proper notes from the transcript, on your computer. It takes about a minute.", "Etter møtet skriver en liten språkmodell ordentlige notater fra transkripsjonen, på maskinen din. Det tar rundt et minutt.")),
    (t("Any folder works", "Alle mapper fungerer"), t("Obsidian is the nicest way to read them, but they're plain Markdown files. Any editor will do.", "Obsidian er den fineste måten å lese dem på, men det er vanlige Markdown-filer. Alle redigeringsprogrammer går.")),
    (t("For your assistant", "For assistenten din"), t("If you use an AI assistant, it can start and stop meetings and read your notes through Elg's MCP server. It can never change where your meetings are sent.", "Bruker du en KI-assistent, kan den starte og stoppe møter og lese notatene gjennom Elgs MCP-server. Den kan aldri endre hvor møtene sendes.")),
  ])}
</section>"""
    return (t("Elg: notes that live with your other notes", "Elg: notater som bor sammen med de andre"),
            t("Each meeting is a Markdown note in your Obsidian vault, with people linked and ticks pointing to the transcript.",
              "Hvert møte er et Markdown-notat i Obsidian-hvelvet ditt, med personene lenket og kryss som peker til transkripsjonen."), body)


def private(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("No bot in the call. Nothing in the cloud.", "Ingen robot i møtet. Ingenting i skyen."),
                     t("Elg listens on your own laptop, writes everything there, and doesn't keep the audio.",
                       "Elg lytter på din egen maskin, skriver alt der, og lagrer ikke lyden.")) + f"""
<section class="entry antler">
  <div class="entry-text">
    <h2>{t("Nobody else sees it", "Ingen andre ser det")}</h2>
    <p>{t("It hears your microphone and what your computer plays, the same as you do. No one gets an invite from a bot, and there's no account to sign up for.", "Den hører mikrofonen din og det maskinen spiller av, akkurat som du. Ingen får invitasjon fra en robot, og det finnes ingen konto å registrere seg for.")}</p>
  </div>
  {desk_panel(lang)}
</section>
<section class="more">
  <h2>{t("The details", "Detaljene")}</h2>
  {facts([
    (t("Audio stays in memory", "Lyden blir i minnet"), t("Sound is held only until it's turned into text. It's never written to disk.", "Lyden holdes bare til den er gjort om til tekst. Den skrives aldri til disk.")),
    (t("The network, once", "Nettet, én gang"), t("Elg goes online to download its models the first time, and sends nothing. After that it works offline.", "Elg går på nett for å laste ned modellene første gang, og sender ingenting. Etter det virker den uten nett.")),
    (t("Cloud is your choice", "Skyen er ditt valg"), t("You can have a service do the transcribing or the notes. It's off until you switch it on, and the home screen says so while it's on.", "Du kan la en tjeneste ta transkriberingen eller notatene. Det er av til du slår det på, og hjemskjermen sier fra så lenge det er på.")),
    (t("Runs next to your call", "Går ved siden av samtalen"), t("It's built to run beside Zoom or Teams on an ordinary laptop without slowing the call down.", "Den er laget for å gå ved siden av Zoom eller Teams på en vanlig bærbar uten å gjøre samtalen treg.")),
    (t("Open source", "Åpen kildekode"), t("Every line of Elg is on GitHub, so anyone can check what it does.", "Hver linje i Elg ligger på GitHub, så hvem som helst kan sjekke hva den gjør.")),
  ])}
</section>"""
    return (t("Elg: No bot in the call. Nothing in the cloud.", "Elg: Ingen robot i møtet. Ingenting i skyen."),
            t("Elg runs on your own laptop. It doesn't join the call, doesn't keep audio, and sends nothing unless you turn on a cloud service.",
              "Elg kjører på din egen maskin. Den blir ikke med i samtalen, lagrer ikke lyd, og sender ingenting med mindre du slår på en skytjeneste."), body)


def download(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Download Elg", "Last ned Elg"),
                     t("Free for Mac, Windows and Linux.", "Gratis for Mac, Windows og Linux.")) + f"""
<section class="download">{platforms(lang)}</section>
<section class="steps">
  <h2>{t("Getting started", "Kom i gang")}</h2>
  <ol>
    <li><h3>{t("Pick your vault", "Velg hvelvet ditt")}</h3><p>{t("The first time you open Elg, it asks where your Obsidian vault is. Any folder works.", "Første gang du åpner Elg, spør den hvor Obsidian-hvelvet ditt er. Alle mapper fungerer.")}</p></li>
    <li><h3>{t("Get the models", "Hent modellene")}</h3><p>{t("A one-time download of about 3 GB. Maybe not on hotel wifi.", "En engangsnedlasting på rundt 3 GB. Kanskje ikke på hotell-wifi.")}</p></li>
    <li><h3>{t("Say which languages", "Velg språk")}</h3><p>{t("In Settings, list the languages your meetings use. English and Norwegian is a good start.", "I Innstillinger lister du språkene møtene dine bruker. Norsk og engelsk er en god start.")}</p></li>
    <li><h3>{t("Start a meeting", "Start et møte")}</h3><p>{t("Type the agenda, then talk. When Zoom or Teams starts, Elg offers to take notes.", "Skriv agendaen og snakk. Når Zoom eller Teams starter, tilbyr Elg å ta notater.")}</p></li>
  </ol>
</section>
<section class="more">
  <h2>{t("What it needs", "Hva den trenger")}</h2>
  {facts([
    (t("Disk", "Lagring"), t("About 3 GB for the models: speech 900 MB, checklist 550 MB, languages 86 MB, notes 1.6 GB.", "Rundt 3 GB til modellene: tale 900 MB, sjekkliste 550 MB, språk 86 MB, notater 1,6 GB.")),
    (t("Memory", "Minne"), t("Notes are written after the meeting and need about 3 GB while they're being written.", "Notatene skrives etter møtet og trenger rundt 3 GB mens de skrives.")),
    (t("Mac", "Mac"), t("Apple silicon (M1 or newer). It uses the graphics chip.", "Apple silicon (M1 eller nyere). Den bruker grafikkbrikken.")),
    (t("Help", "Hjelp"), t('The <a href="https://github.com/mmichelli/elg/blob/main/docs/guide.md">user guide</a> covers every setting. Questions and bugs go in <a href="https://github.com/mmichelli/elg/issues">GitHub issues</a>.', '<a href="https://github.com/mmichelli/elg/blob/main/docs/guide.md">Brukerveiledningen</a> (på engelsk) dekker alle innstillinger. Spørsmål og feil legger du i <a href="https://github.com/mmichelli/elg/issues">GitHub issues</a>.')),
  ])}
</section>"""
    return (t("Download Elg", "Last ned Elg"),
            t("Download Elg for Mac, Windows or Linux. Free and open source.", "Last ned Elg for Mac, Windows eller Linux. Gratis og åpen kildekode."), body)


PAGES = {"home": home, "agenda": agenda, "languages": languages, "notes": notes, "private": private, "download": download}

if __name__ == "__main__":
    for lang in ("en", "no"):
        for page, make in PAGES.items():
            title, desc, body = make(lang)
            path = os.path.join(ROOT, SLUG[lang][page], "index.html")
            os.makedirs(os.path.dirname(path), exist_ok=True)
            open(path, "w").write(shell(lang, page, title, desc, body))
            print("wrote", os.path.relpath(path, ROOT))
