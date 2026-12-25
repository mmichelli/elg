#!/usr/bin/env python3
"""Builds the website (site/) in English and Norwegian.

    python3 web/build.py

Every page is written twice, once per language, from the same pieces, so the
two never drift apart.  Edit here, not in site/*.html.

After a release, `python3 web/build.py --newest` asks GitHub for its version,
date and sizes first (it needs `gh`), so the download page says what is there.
"""
import json
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, "..", "site")
V = "34"  # bump when style.css or demo.js changes, so browsers fetch them again
REL = "https://github.com/mmichelli/elg/releases/latest/download/"

SLUG = {
    "en": {"home": "", "agenda": "agenda/", "languages": "languages/", "notes": "notes/", "private": "private/", "download": "download/",
           "uses": "use-cases/", "how": "how-it-works/", "why": "why/", "faq": "faq/", "credits": "credits/", "terms": "terms/", "ethics": "ethics/", "assistant": "assistant/", "answers": "answers/", "guide": "guide/", "summaries": "summaries/"},
    "no": {"summaries": "no/sammendrag/", "home": "no/", "agenda": "no/agenda/", "languages": "no/sprak/", "notes": "no/notater/", "private": "no/personvern/", "download": "no/last-ned/",
           "uses": "no/bruk/", "how": "no/slik-virker-det/", "why": "no/hvorfor/", "faq": "no/sporsmal/", "credits": "no/takk/", "terms": "no/vilkar/", "ethics": "no/etikk/", "assistant": "no/assistent/", "answers": "no/svar/", "guide": "no/veiledning/"},
}
NAV = {"en": [("uses", "Use cases"), ("guide", "Guide"), ("assistant", "Assistant"), ("private", "Privacy"), ("faq", "Questions")],
       "no": [("uses", "Bruksområder"), ("guide", "Veiledning"), ("assistant", "Assistent"), ("private", "Personvern"), ("faq", "Spørsmål")]}
JOBS = {"en": [("agenda", "Get through the agenda"), ("languages", "Meetings in two languages"), ("notes", "Notes beside your own"), ("private", "No bot in the call"), ("answers", "Have the answer ready"), ("assistant", "Ask Claude about your meetings")],
        "no": [("agenda", "Rekk gjennom agendaen"), ("languages", "Møter på to språk"), ("notes", "Møtenotater sammen med dine egne"), ("private", "Ingen robot i møtet"), ("answers", "Ha svaret klart"), ("assistant", "Spør Claude om møtene")]}
CHECK = '<svg viewBox="0 0 16 16"><path d="M3 8.5l3.2 3.2L13 5"/></svg>'


# What search results, browser tabs and shared links say: title, description,
# and the headline on the share picture.  The title starts with what the
# visitor is looking for.
META = {
    "en": {
        "home": ("Elg: the meeting notepad that keeps the answers", "A free meeting notepad for Mac, Windows and Linux. Write down what you want to find out. When somebody answers, press one key, and what they said goes into your notes word for word. It works in English, Norwegian or both, on your own computer.", "When you hear the answer, keep it."),
        "agenda": ("A meeting agenda that shows where you are | Elg", "Write the agenda as a checklist and talk as you normally would. As the conversation reaches each item, Elg notes the time and who was speaking. Free, and it runs on your own computer.", "The agenda that keeps up with you"),
        "languages": ("Meeting transcripts in Norwegian and English | Elg", "When a meeting moves between Norwegian and English, Elg writes each line in the language it was spoken in. Norwegian is transcribed with the National Library's speech model.", "Norwegian, English, or both at once"),
        "notes": ("Meeting notes straight into Obsidian | Elg", "Every meeting becomes a plain Markdown note in your Obsidian vault. The people are linked, and the time beside each agenda item takes you to the line where it came up.", "Your meetings, already in Obsidian"),
        "private": ("Meeting notes without a bot in the call | Elg", "Elg does its listening on your own laptop. No bot joins the call, the audio is not kept, and nothing is sent anywhere unless you switch on a cloud service yourself.", "No bot in the call. Nothing in the cloud."),
        "assistant": ("Ask your assistant about your meetings | Elg", "Connect Claude, or a model on your own computer, over MCP, and you can ask what was decided, find a meeting or start the next one.", "Ask your assistant what was decided"),
        "answers": ("Answers that appear when someone asks | Elg", "Keep the questions people ask you in a folder, with their answers. When one comes up in a meeting, Elg puts the answer in front of you.", "The answer, while they're still asking"),
        "uses": ("Use cases: team meetings, client calls, boards | Elg", "The meetings people use Elg for: weekly team meetings, one-to-ones, client calls, board meetings, and interviews, along with the places where it is the wrong tool.", "Where people use Elg"),
        "guide": ("How to use Elg: a guide with screenshots", "How to set up Elg, run a meeting from a checklist, read the notes afterwards and find them again, step by step, with pictures of the app and every shortcut.", "How to use Elg, step by step"),
        "download": ("Download Elg for Mac, Windows, and Linux", "Free, open source and with no account to create. Download Elg for Apple silicon Macs, Windows or Linux, and find out what it needs and how to get started.", "Download Elg. It's free."),
        "faq": ("Questions about Elg: Teams, Zoom, audio, and privacy", "Does it work with Teams, Zoom and Google Meet? Is the audio saved? Can I use it at work? Short answers to the things people ask first about Elg.", "Questions people ask about Elg"),
        "ethics": ("Taking meeting notes fairly: consent and the law | Elg", "Ask first, stop when it isn't appropriate, and share nothing without consent. Practical advice on using a meeting note-taker, with what the law says in Norway, the EU and the US.", "Taking notes fairly"),
        "credits": ("Credits: the models and libraries behind Elg", "The speech models, language models, libraries and datasets Elg is built on, who made them, and the licence each one comes with.", "Credits"),
        "summaries": ("How Elg sums up a meeting, and how to change it | Elg", "While a meeting is under way, Elg quotes it, and once it is saved, Elg writes the notes on your own computer. Here is what you get, and what you can change.", "How Elg sums up a meeting"),
        "terms": ("Terms of use | Elg", "Elg's terms in plain English: the MIT licence, the absence of any warranty, the models' licences, your data, and telling people that you are taking notes.", "Terms of use"),
    },
    "no": {
        "home": ("Elg: notatblokken som tar vare på svarene fra møtet", "En gratis notatblokk for møter, til Mac, Windows og Linux. Skriv ned det du vil finne ut. Når noen svarer, trykker du én tast, og det de sa, havner i notatene dine, ord for ord. Norsk, engelsk eller begge deler, på din egen maskin.", "Når du hører svaret, ta vare på det."),
        "agenda": ("En møteagenda som viser hvor dere er | Elg", "Skriv agendaen som en sjekkliste og snakk som vanlig. Elg skriver ved hvert punkt hvem som snakket og når dere kom til det. Gratis, på din egen maskin.", "Agendaen som henger med"),
        "languages": ("Transkribering av møter på norsk og engelsk | Elg", "Når møtet veksler mellom norsk og engelsk, skriver Elg hver linje på språket den ble sagt på. Norsk transkriberes med Nasjonalbibliotekets talemodell.", "Norsk, engelsk eller begge deler"),
        "notes": ("Møtenotater rett i Obsidian | Elg", "Hvert møte blir et vanlig Markdown-notat i Obsidian-hvelvet ditt, med personene lenket. Tidspunktet ved hvert punkt peker til linjen der det kom opp.", "Møtene dine, allerede i Obsidian"),
        "private": ("Møtenotater uten robot i møtet | Elg", "Elg lytter på din egen maskin. Ingen robot blir med i møtet, lyden lagres ikke, og ingenting sendes noe sted med mindre du selv slår på en skytjeneste.", "Ingen robot i møtet. Ingenting i skyen."),
        "assistant": ("Spør assistenten om møtene dine | Elg", "Koble til Claude, eller en modell på din egen maskin, over MCP, og spør hva dere bestemte, finn et møte eller start det neste.", "Spør assistenten hva dere bestemte"),
        "answers": ("Svar som dukker opp når noen spør | Elg", "Samle spørsmålene du får i en mappe, sammen med svarene. Når ett av dem kommer opp i et møte, viser Elg deg svaret.", "Svaret, mens de ennå spør"),
        "uses": ("Bruk: teammøter, kundemøter og styremøter | Elg", "Møtene folk bruker Elg i: teammøter, medarbeidersamtaler, kundemøter, styremøter og intervjuer. Og når den ikke passer.", "Hvor folk bruker Elg"),
        "guide": ("Slik bruker du Elg: veiledning med skjermbilder", "Sett opp Elg, hold et møte med en sjekkliste, les notatene etterpå og finn dem igjen. Steg for steg, med bilder av appen og alle hurtigtastene.", "Slik bruker du Elg, steg for steg"),
        "download": ("Last ned Elg for Mac, Windows og Linux", "Gratis og åpen kildekode, uten konto. Last ned Elg for Mac med Apple silicon, Windows eller Linux, og se hva den trenger og hvordan du kommer i gang.", "Last ned Elg. Den er gratis."),
        "faq": ("Spørsmål om Elg: Teams, Zoom, lyd og personvern", "Virker den med Teams, Zoom og Google Meet? Lagres lyden? Kan jeg bruke den på jobben? Korte svar på det folk spør om først.", "Det folk lurer på om Elg"),
        "ethics": ("Møtenotater på en ryddig måte: samtykke og lov | Elg", "Spør først, stopp når det ikke passer, og ikke del uten samtykke. Praktiske råd om å bruke et notatverktøy i møter, med reglene i Norge, EU og USA.", "Ta notater på en ryddig måte"),
        "credits": ("Takk til: modellene og bibliotekene bak Elg", "Talemodellene, språkmodellene, bibliotekene og datasettene Elg er bygget på, hvem som laget dem, og hvilken lisens hver av dem har.", "Takk til"),
        "summaries": ("Slik oppsummerer Elg et møte, og slik endrer du det | Elg", "Elg siterer møtet mens det pågår og skriver notatene på din egen maskin når det er lagret. Se hva du får, og hva du kan endre.", "Slik oppsummerer Elg et møte"),
        "terms": ("Vilkår for bruk | Elg", "Elgs vilkår med vanlige ord: MIT-lisensen, ingen garanti, lisensene til modellene, dataene dine og å si fra at du tar notater.", "Vilkår for bruk"),
    },
}
SITE = "https://elg.michelli.no"


def url(lang, page):
    return "/" + SLUG[lang][page]


def flag(lang, alt=""):
    f = "no" if lang == "no" else "gb"
    return f'<img class="flag" src="/img/flag-{f}.svg" alt="{alt}" width="22" height="16">'


def shell(lang, page, body):
    title, desc, headline = (x.replace("&", "&amp;").replace('"', "&quot;") for x in META[lang][page])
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
<link rel="canonical" href="{SITE}{url(lang, page)}">
<link rel="alternate" hreflang="en" href="{SITE}{url('en', page)}">
<link rel="alternate" hreflang="no" href="{SITE}{url('no', page)}">
<link rel="alternate" hreflang="x-default" href="{SITE}{url('en', page)}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Elg">
<meta property="og:locale" content="{t('en_GB', 'nb_NO')}">
<meta property="og:locale:alternate" content="{t('nb_NO', 'en_GB')}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{desc}">
<meta property="og:url" content="{SITE}{url(lang, page)}">
<meta property="og:image" content="{SITE}/img/share/{page}-{lang}.jpg?v=6">
<meta property="og:image:type" content="image/jpeg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{headline}">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#F5F6F3" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#12161E" media="(prefers-color-scheme: dark)">
<link rel="icon" href="/img/favicon.svg?v=3" type="image/svg+xml">
<link rel="alternate icon" href="/img/favicon.png?v=3" sizes="32x32">
<link rel="apple-touch-icon" href="/img/apple-touch-icon.png?v=3">
<link rel="preload" href="/fonts/space-grotesk-700.woff2?2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/style.css?v={V}">
</head>
<body>

<header class="bar">
  <a class="brand" href="{url(lang, 'home')}"><img src="/img/elg-mark.svg?v=3" alt="" width="40" height="40"><span>Elg</span></a>
  <nav>
    <span class="pages">{nav}</span>
    <a class="nav-get" href="{url(lang, 'download')}">{t("Download", "Last ned")}</a>
    {switch}
  </nav>
</header>

<main>
{body}
</main>

<footer>
  <p class="motto">{t('All ears. <span lang="no">Alle ører.</span>', 'Alle ører. <span lang="en">All ears.</span>')}</p>
  <div class="footer-cols">
    <div><p class="footer-h">{t("What Elg is for", "Hva Elg er til")}</p>{"".join(f'<a href="{url(lang, p)}">{n}</a>' for p, n in JOBS[lang])}</div>
    <div><p class="footer-h">Elg</p>{"".join(f'<a href="{url(lang, p)}">{n}</a>' for p, n in NAV[lang])}<a href="{url(lang, 'summaries')}">{t("Summaries", "Sammendrag")}</a><a href="{url(lang, 'download')}">{t("Download", "Last ned")}</a></div>
    <div><p class="footer-h">{t("Fine print", "Det med liten skrift")}</p><a href="{url(lang, 'credits')}">{t("Credits", "Takk til")}</a><a href="{url(lang, 'ethics')}">{t("Taking notes fairly", "Ta notater ryddig")}</a><a href="{url(lang, 'terms')}">{t("Terms", "Vilkår")}</a><a href="https://github.com/mmichelli/elg">{t("Source", "Kildekode")}</a></div>
  </div>
  <p class="fine">{t("Elg is free and open source, under the MIT licence. No cookies and no tracking on this site.", "Elg er gratis og åpen kildekode, med MIT-lisens. Ingen informasjonskapsler og ingen sporing her.")}</p>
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
    <p class="fine">{t('A short pricing meeting, played back. Each 💬 is what Elg really wrote, misses and all.', 'Et kort prismøte, spilt av. 💬 er det Elg faktisk skrev, bommene også.')} <a href="https://github.com/mmichelli/elg/tree/main/site/demo">{t('How we made this', 'Slik laget vi dette')}</a></p>
    <button class="replay" id="replay" type="button">{t('Replay', 'Spill av igjen')}</button>
  </div>
</section>"""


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
      {tile("fox", "Kari", " talking")}{tile("hare", "Sam")}{tile("owl", "Ola")}{tile("elg", t('You', 'Deg'))}
      <p class="call-bar"><i></i><i></i><i class="hang"></i></p>
    </div>
    <div class="side">
      <p class="rec"><span class="dot"></span>{t('Listening', 'Lytter')}</p>
      <dl>{dl}</dl>
      <p class="bot">{t('No one else joined the call.', 'Ingen andre ble med i samtalen.')}</p>
    </div>
  </figure>"""


def chat_panel(lang):
    t = (lambda en, no: en if lang == "en" else no)
    chat = [
        (True, t("What did we decide about the annual discount?", "Hva bestemte vi om årsrabatten?")),
        (False, t("Fifteen per cent off annual Team plans, starting in January. Lena made the call in <em>Pricing sync</em>, 19 seconds into the meeting.", "Femten prosent på årlige Team-planer, fra januar. Lena avgjorde det i <em>Prismøte</em>, 19 sekunder ut i møtet.")),
        (True, t("And when are we meeting next?", "Og når møtes vi igjen?")),
        (False, t("Tuesday the 20th at ten. Lena said she'd send the invite.", "Tirsdag den tjuende klokka ti. Lena sa at hun sender invitasjon.")),
    ]
    said = "".join(f'<li{" class=\"mine\"" if mine else ""}>{text}</li>' for mine, text in chat)
    return f"""<figure class="panel chat">
    <p class="panel-title">{t("Your assistant", "Assistenten din")}</p>
    <ol>{said}</ol>
    <figcaption class="fine">{t("An example.", "Et eksempel.")}</figcaption>
  </figure>"""


def answer_panel(lang):
    """A question is asked on the call, and the answer comes up."""
    t = (lambda en, no: en if lang == "en" else no)
    return f"""<figure class="panel answer" role="img" aria-label="{t('Kari asks whether they could run it themselves, and Elg brings up the answer from the Q&amp;A folder', 'Kari spør om de kan kjøre det selv, og svaret fra Q&amp;A-mappen dukker opp i Elg')}">
    <ul class="heard">
      <li><b>Sam</b><span>{t("The price looks fine to us.", "Prisen ser grei ut for oss.")}</span></li>
      <li><b>Kari</b><span>{t("Could we run it on our own servers, though?", "Men kan vi kjøre det på våre egne servere?")}</span></li>
    </ul>
    <div class="came-up">
      <p class="q">{t("Can we host it ourselves?", "Kan vi drifte det selv?")}</p>
      <p>{t("Yes, from the Team plan and up. Setting it up takes about a day, and we help with the first one.", "Ja, fra Team-planen og oppover. Det tar omtrent en dag å sette opp, og vi hjelper til første gang.")}</p>
      <p class="do"><span>{t("Open", "Åpne")}</span><span>{t("Link", "Lenk")}</span><span>×</span></p>
    </div>
  </figure>"""


def keep(lang):
    """The key that adds what was said, played: a question in the notes, the talk
    beside it, the list the key brings up, and the answer under the question."""
    t = (lambda en, no: en if lang == "en" else no)
    talk = [("Lena", "14:18", t("The last two fixes are in review.", "De to siste feilene er til gjennomgang.")),
            ("Sam", "14:24", t("Marketing still wants a date from us.", "Markedsavdelingen vil fortsatt ha en dato.")),
            ("Kari", "14:31", t("We go live on the twelfth of January, if the tests are green.", "Vi lanserer tolvte januar, hvis testene er grønne."))]
    rows = [(talk[2][2], "Kari 14:31"),
            (t("Marketing would like it before Christmas.", "Markedsavdelingen vil helst ha det før jul."), "Sam 08:12"),
            (t("Then we have three weeks for the last fixes.", "Da har vi tre uker på de siste feilene."), "Lena 11:40")]
    said = "".join(f'<li><span class="who">{who}</span><span class="at">{at}</span><span class="said">{text}</span></li>' for who, at, text in talk)
    li = "".join(f"<li><span>{text}</span><small>{who}</small></li>" for text, who in rows)
    return f"""<section class="keep window" aria-label="{t('The question “When do we go live?” in the notes. Kari answers, a key brings up three things people said, and her answer goes under the question.', 'Spørsmålet «Når lanserer vi?» i notatene. Kari svarer, en tast henter fram tre ting folk sa, og svaret hennes havner under spørsmålet.')}">
  <p class="chrome"><span class="dots"><i></i><i></i><i></i></span><span class="rec"><span class="dot"></span>{t('Listening', 'Lytter')}</span></p>
  <div class="sheet notes">
    <p class="sheet-title">{t("Launch plan", "Lanseringsplan")}</p>
    <p class="q">{t("When do we go live?", "Når lanserer vi?")}</p>
    <p class="kept">{rows[0][0]} <span>💬 {rows[0][1]}</span></p>
    <div class="pick"><p>{t("Is it one of these?", "Er det en av disse?")}</p><ol>{li}</ol></div>
  </div>
  <div class="sheet talk">
    <ol class="transcript">{said}</ol>
  </div>
  <div class="demo-foot">
    <p class="keys"><kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>Enter</kbd><span>{t("adds what was said", "tar med det som ble sagt")}</span></p>
    <button class="replay" type="button">{t('Replay', 'Spill av igjen')}</button>
  </div>
</section>"""


def qa_file(lang):
    """One question and its answer, as a file in the vault."""
    t = (lambda en, no: en if lang == "en" else no)
    return f"""<figure class="panel qa-file" role="img" aria-label="{t('A file in the Q&amp;A folder, with the question in three wordings and the answer below', 'En fil i Q&amp;A-mappen, med spørsmålet på tre måter og svaret under')}">
    <p class="vault-bar"><span class="dots"><i></i><i></i><i></i></span><span class="path">Q&amp;A / <b>{t("Self-hosting", "Egen drift")}</b>.md</span></p>
    <div class="qa-body">
      <dl><dt>questions</dt><dd>{t("Can we host it ourselves?", "Kan vi drifte det selv?")}</dd><dd>{t("Is there an on-premises version?", "Finnes det en versjon for egne servere?")}</dd><dd>{t('<span lang="no">Kan vi drifte det selv?</span>', '<span lang="en">Can we host it ourselves?</span>')}</dd></dl>
      <p>{t("Yes, from the Team plan and up. Setting it up takes about a day, and we help with the first one.", "Ja, fra Team-planen og oppover. Det tar omtrent en dag å sette opp, og vi hjelper til første gang.")}</p>
    </div>
  </figure>"""


def afterwards_panel(lang):
    """The questions from a meeting, when it is over."""
    t = (lambda en, no: en if lang == "en" else no)
    rows = [
        (t("How long is the notice period?", "Hvor lang er oppsigelsestiden?"), t("Lina said: three months, from the first of the next month.", "Lina sa: tre måneder, fra den første i neste måned."), t("Add", "Legg til")),
        (t("Do you support single sign-on?", "Støtter dere SSO?"), t("Nobody answered. Write the answer, or add it as an open question.", "Ingen svarte. Skriv svaret, eller legg det til som et åpent spørsmål."), t("Answer", "Svar")),
        (t("Can we host it ourselves?", "Kan vi drifte det selv?"), t("Already in your Q&amp;A.", "Ligger allerede i mappen."), t("Open", "Åpne")),
    ]
    lis = "".join(f"<li><div><b>{q}</b><p>{p}</p></div><span class=\"do-one\">{b}</span></li>" for q, p, b in rows)
    return f"""<figure class="panel after">
    <p class="panel-title">{t("Questions from this meeting", "Spørsmål fra dette møtet")}</p>
    <ul>{lis}</ul>
  </figure>"""


# The newest release, as GitHub had it when `python3 web/build.py --newest` was
# last run: its version, the day it came out, and the size of each download.
RELEASE = os.path.join(HERE, "release.json")
DOWNLOADS = ("Elg.dmg", "Elg-Setup.exe", "elg-linux-x86_64.tar.gz")
MONTHS = {"en": "January February March April May June July August September October November December".split(),
          "no": "januar februar mars april mai juni juli august september oktober november desember".split()}


def ask_for_newest():
    """Asks GitHub for the newest release and keeps what the download page prints."""
    seen = json.loads(subprocess.run(["gh", "release", "view", "--repo", "mmichelli/elg", "--json", "tagName,publishedAt,assets"],
                                     check=True, capture_output=True, text=True).stdout)
    sizes = {a["name"]: a["size"] for a in seen["assets"] if a["name"] in DOWNLOADS}
    missing = [name for name in DOWNLOADS if name not in sizes]
    if missing:
        sys.exit(f"the newest release has no {' or '.join(missing)}: release.json is left as it was")
    with open(RELEASE, "w") as f:
        json.dump({"version": seen["tagName"].lstrip("v"), "date": seen["publishedAt"][:10], "sizes": sizes}, f, indent=2)
        f.write("\n")


def release():
    with open(RELEASE) as f:
        return json.load(f)


def newest(lang):
    """The newest release's version and the day it came out, as people write a date."""
    version, date = release()["version"], release()["date"]
    year, month, day = (int(n) for n in date.split("-"))
    return version, (f"{day} {MONTHS['en'][month - 1]} {year}" if lang == "en" else f"{day}. {MONTHS['no'][month - 1]} {year}")


def since(version, now, until=""):
    """The site is about the app people can download: `now` from the day `version` is out, and `until` before it."""
    out, needed = (tuple(int(n) for n in v.split(".")) for v in (release()["version"], version))
    return now if out >= needed else until


def coming(lang):
    """The site leads with the key that adds what was said.  Until a release has it, the site says so."""
    return since("0.5.0", "", "The key that keeps an answer comes with the next version." if lang == "en" else "Tasten som tar vare på svaret, kommer med neste versjon.")


def megabytes(name):
    """How large a download is, the way a browser says it."""
    return f"{round(release()['sizes'][name] / 1e6)} MB"


def platforms(lang):
    t = (lambda en, no: en if lang == "en" else no)
    mac, windows, linux = (megabytes(name) for name in DOWNLOADS)
    return f"""<ul class="platforms">
    <li data-os="mac"><a class="button" href="{REL}Elg.dmg">Mac</a><span class="fine">{t(f"{mac}. For Apple silicon Macs with macOS 14.6 or later; not for Intel Macs yet. Open it and drag Elg to Applications.", f"{mac}. For Mac-er med Apple silicon og macOS 14.6 eller nyere; ikke for Intel-Mac-er ennå. Åpne den og dra Elg til Programmer.")}</span></li>
    <li data-os="windows"><a class="button" href="{REL}Elg-Setup.exe">Windows</a><span class="fine">{t(f"{windows}. For Windows 10 and 11. It installs just for you, and asks for no administrator password.", f"{windows}. For Windows 10 og 11. Installeres bare for deg, uten administratorpassord.")}</span></li>
    <li data-os="linux"><a class="button" href="{REL}elg-linux-x86_64.tar.gz">Linux</a><span class="fine">{t(f"{linux}. For x86-64 with GTK 4.14 and libadwaita 1.5 or later, as in Ubuntu 24.04. Unpack it and run <code>install.sh</code>", f"{linux}. For x86-64 med GTK 4.14 og libadwaita 1.5 eller nyere, som i Ubuntu 24.04. Pakk ut og kjør <code>install.sh</code>")}{since("0.5.0", t(", which says if this computer lacks anything", ", som sier fra om maskinen mangler noe"))}.</span></li>
  </ul>"""


def pose(name, alt, cls="pose"):
    return f'<img class="{cls}" src="/img/elg-{name}.webp?v=2" alt="{alt}" loading="lazy">'


def tile(who, name, cls=""):
    """One face in the video call."""
    return (f'<span class="tile{cls}"><picture><source srcset="/img/call-{who}-moving.webp" media="(prefers-reduced-motion: no-preference)">'
            f'<img src="/img/call-{who}.webp" alt="" width="560" height="418" loading="lazy"></picture><b>{name}</b></span>')


def scene(name, alt="", eager=False):
    """A drawn scene: by day, or by night in dark mode.  Some move a little,
    for visitors who haven't asked for less motion."""
    day, evening = (f"/img/{name}-{when}.webp?v=5" for when in ("day", "evening"))
    moving = ""
    if os.path.exists(os.path.join(ROOT, "img", f"{name}-day-moving.webp")):
        calm = "(prefers-reduced-motion: no-preference)"
        moving = (f'<source srcset="/img/{name}-evening-moving.webp?v=5" media="{calm} and (prefers-color-scheme: dark)">'
                  f'<source srcset="/img/{name}-day-moving.webp?v=5" media="{calm}">')
    load = "" if eager else ' loading="lazy"'
    return (f'<picture class="scene">{moving}<source srcset="{evening}" media="(prefers-color-scheme: dark)">'
            f'<img src="{day}" alt="{alt}" width="1200" height="896"{load}></picture>')


def facts(items):
    return '<dl class="facts">' + "".join(f"<div><dt>{h}</dt><dd>{p}</dd></div>" for h, p in items) + "</dl>"


def rows(items):
    """One row each: a heading, what it means, and a short note beside it."""
    return '<ul class="rows">' + "".join(f'<li><h3>{h}</h3><p>{p}</p><p class="row-note">{n}</p></li>' for h, p, n in items) + "</ul>"


def more(lang, page, label, part=""):
    return f'<p class="more-link"><a href="{url(lang, page)}{"#" + part if part else ""}">{label}</a></p>'


def job(text):
    return f'<p class="job">{text}</p>'


def page_head(h1, lede, picture="", alt=""):
    if not picture:
        return f'<section class="page-head plain"><h1>{h1}</h1><p class="lede">{lede}</p></section>'
    return f'<section class="page-head"><div><h1>{h1}</h1><p class="lede">{lede}</p></div>{scene("scene-" + picture, alt, eager=True)}</section>'


def closing(lang):
    t = (lambda en, no: en if lang == "en" else no)
    return f"""
<section class="get-it">
  <div class="get-it-inner">
    <h2>{t("Try it in your next meeting", "Prøv den i neste møte")}</h2>
    <p class="get"><a class="button" id="get" href="{url(lang, 'download')}">{t("Download Elg", "Last ned Elg")}</a><span class="fine">{t("Free, for Mac, Windows, and Linux.", "Gratis, for Mac, Windows og Linux.")}</span></p>
  </div>
</section>"""


# ---- The pages. ------------------------------------------------------------

def home(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = f"""<section class="hero">
  <div class="hero-text">
    <div class="hero-copy">
    <h1>{t("When you hear the answer, keep&nbsp;it.", "Når du hører svaret, ta vare på&nbsp;det.")}</h1>
      <p class="lede">{t("Write down what you want to find out. When somebody answers, press one key and pick what they said. It goes into your notes word for word, with who said it and when.", "Skriv ned det du vil finne ut. Når noen svarer, trykker du én tast og velger det de sa. Det havner i notatene dine ord for ord, med hvem som sa det og når.")}</p>
      <p class="get"><a class="button get-here" href="{url(lang, 'download')}">{t("Download Elg", "Last ned Elg")}</a><span class="fine">{t("Free, with no account, for Mac, Windows, and Linux. Elg listens to your meetings on your own computer, after one 4.5 GB download.", "Gratis og uten konto, for Mac, Windows og Linux. Elg lytter til møtene på din egen maskin, etter én nedlasting på 4,9 GB.")} {coming(lang)}</span></p>
    </div>
    {scene("cabin", t('Elg the moose at a desk with a paper agenda and a pen, on a video call with a fox, a hare, and an owl', 'Elgen ved et skrivebord med en papiragenda og en penn, i en videosamtale med en rev, en hare og en ugle'), eager=True)}
  </div>
</section>

<section class="watch">
  <p class="watch-quote">{t("“I came to find out one thing, and I left without it.”", "«Jeg kom for å få vite én ting, og gikk uten svar.»")}</p>
  <div class="stage">{keep(lang)}</div>
  {more(lang, 'agenda', t('More about your questions', 'Mer om spørsmålene dine'), "questions")}
</section>

<section class="entry navy">
  <div class="entry-text">
    {pose("languages", "")}
    <h2>{t("Half the meeting is in Norwegian.", "Halve møtet er på engelsk.")}</h2>
    <p>{t('So is the transcript. Each line is written in the language it was spoken in, and a stray "ok" won\'t throw it.', 'Det blir transkripsjonen også. Hver linje skrives på språket den ble sagt på, og et kjapt «ok» vipper den ikke av pinnen.')}</p>
    {more(lang, 'languages', t('Languages and voices', 'Språk og stemmer'))}
  </div>
  {lang_panel(lang)}
</section>

<section class="watch">
  <p class="watch-quote">{t("“I've got five things to get through in half an hour.”", "«Vi har fem ting å rekke på en halvtime.»")}</p>
  <div class="stage">{replay(lang)}</div>
  {more(lang, 'agenda', t('How the agenda works', 'Slik virker agendaen'))}
</section>

<section class="entry flip">
  <div class="entry-text">
    {pose("notes", "")}
    <h2>{t("I want my meeting notes with the rest of my notes.", "Jeg vil ha møtenotatene sammen med resten av notatene mine.")}</h2>
    <p>{t("Every meeting becomes a note in your Obsidian vault. The people are linked, and the time beside each agenda item takes you to that moment in the transcript.", "Hvert møte blir et notat i Obsidian-hvelvet ditt, med personene lenket. Tidspunktet ved hvert punkt peker til det øyeblikket i transkripsjonen.")}</p>
    {more(lang, 'notes', t('What the notes look like', 'Slik ser notatene ut'))}
  </div>
  {vault_panel(lang)}
</section>

<section class="entry antler">
  <div class="entry-text">
    {pose("private", "")}
    <h2>{t("My company won't let a note&#8209;taker bot into our calls.", "Jobben slipper ikke inn notatroboter i møtene.")}</h2>
    <p>{t("Elg doesn't join the call. Everything happens on your laptop, and the audio isn't kept.", "Elg blir ikke med i samtalen. Alt skjer på din egen maskin, og lyden lagres ikke.")}</p>
    {more(lang, 'private', t('What stays on your computer', 'Hva som blir på maskinen din'))}
  </div>
  {desk_panel(lang)}
</section>

<section class="entry">
  <div class="entry-text">
    <h2>{t("What did we decide about that again?", "Hva var det vi bestemte om det?")}</h2>
    <p>{t("Ask your assistant. Claude, or a model on your own computer, can look things up in your meetings.", "Spør assistenten din. Claude, eller en modell på din egen maskin, kan slå opp i møtene dine.")}</p>
    {more(lang, 'assistant', t('Connect your assistant', 'Koble til assistenten'))}
  </div>
  {chat_panel(lang)}
</section>

<section class="entry flip">
  <div class="entry-text">
    <h2>{t("They always ask me that, and I never have the answer to hand.", "De spør alltid om det, og jeg har aldri svaret klart.")}</h2>
    <p>{t("Keep the questions you always get, and your answers, in a folder. When someone asks one in a meeting, Elg quietly shows you how your answer starts.", "Samle spørsmålene du alltid får, og svarene dine, i en mappe. Når noen stiller ett av dem i et møte, viser Elg deg i det stille hvordan svaret ditt begynner.")}</p>
    {more(lang, 'answers', t('How the answers work', 'Slik virker svarene'))}
  </div>
  {answer_panel(lang)}
</section>

""" + closing(lang)
    return body


def agenda(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("The agenda that keeps up with you", "Agendaen som henger med"),
                     t("Write the agenda as a checklist and talk as you normally would. When you get to an item, Elg notes the time beside it, and who was talking.",
                       "Skriv agendaen som en sjekkliste. Snakk som dere pleier. Elg skriver ved hvert punkt når dere kom til det, og hvem som snakket."), "agenda", t("Elg with a pen at a big paper agenda while a hedgehog holds a spare pen", "Elgen med en penn ved en stor papiragenda mens et pinnsvin holder en ekstra penn")) + job(t("When I've got five things to cover in half an hour, I want to see how far we've got and what's still ahead, so the last item doesn't get two rushed minutes.", "Når vi har fem ting å rekke på en halvtime, vil jeg se hvor langt vi har kommet og hva som står igjen, så det siste punktet ikke får to stressede minutter.")) + f"""
<section class="wide-demo stage">{replay(lang)}</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("Follow-ups", "Oppfølging"), t("Start a follow-up meeting and the decisions and action items from last time are already in your notes.", "Start et oppfølgingsmøte, så ligger beslutninger og oppgaver fra sist allerede i notatene.")),
    (t("Decisions, actions, questions", "Beslutninger, oppgaver, spørsmål"), t("When something is decided, or someone gets a job to do, Elg picks that line out for the notes, even if it wasn't on the agenda.", "Når noe blir bestemt, eller noen får en oppgave, plukker Elg ut den replikken til notatene, også når det ikke sto på agendaen.")),
    (t("It misses a few", "Den får ikke med seg alt"), t("Tested on real conversations, it caught about two items in three, sometimes a little early or late. It struggles when every item is on the same subject.", "I testene våre på ekte samtaler fikk den med seg omtrent to av tre punkter, og den kan være tidlig eller sen. Den gjør det dårlig når alle punktene handler om det samme.")),
  ])}
</section>
<section class="more" id="questions">
  <h2>{t("Get the answers you came for", "Få svarene du kom for")}</h2>
  {facts([
    (t("Write what you want to find out", "Skriv det du vil ha svar på"), t("Put your question on a line of its own, before the meeting or halfway through.", "Sett spørsmålet på en egen linje, før møtet eller midt i det.")),
    (t("One key when you hear it", "Én tast når du hører svaret"), t("Put the cursor on the question and press Ctrl+Shift+Enter (⇧⌘Return on a Mac). Elg shows you up to three things people said: pick the one that answers it.", "Sett markøren på spørsmålet og trykk Ctrl+Shift+Enter (⇧⌘Retur på Mac). Elg viser deg opptil tre ting folk sa. Velg den som svarer på det.") + f" {coming(lang)}"),
    (t("The last thing said", "Det siste som ble sagt"), t("On any other line, the same key puts in what was just said. Press it again to go one further back.", "På en vanlig linje setter den samme tasten inn det som nettopp ble sagt. Trykk en gang til for å gå ett hakk lenger tilbake.")),
    (t("After the meeting too", "Etter møtet også"), t("The saved meeting tells you how many of your questions are still open, and looks through everything that was said for the answers.", "Det lagrede møtet sier hvor mange av spørsmålene dine som står åpne, og leter etter svarene i alt som ble sagt.")),
    (t("It won't always be there", "Svaret er ikke alltid med"), t("In our tests on real meetings in English, the answer was among the three about six times in ten. The rest is in the transcript.", "I testene våre på ekte møter på engelsk var svaret blant de tre omtrent seks av ti ganger. Resten står i transkripsjonen.")),
  ])}
</section>""" + closing(lang)
    return body


def languages(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Norwegian, English, or both at once", "Norsk, engelsk eller begge deler"),
                     t("Each line is written in the language it was spoken in, even when people switch halfway through a meeting.",
                       "Hver linje skrives på språket den ble sagt på, også når folk bytter midt i møtet."), "languages", t("Elg taking notes between a puffin with a Norwegian flag and a robin with a British one, both talking at once", "Elgen noterer mellom en lunde med norsk flagg og en rødstrupe med britisk, som snakker samtidig")) + job(t("When a meeting drifts between Norwegian and English, I want a transcript I can read, not one that forces everything into one language.", "Når møtet glir mellom norsk og engelsk, vil jeg ha en transkripsjon jeg kan lese, ikke en som tvinger alt inn i ett språk.")) + f"""
<section class="entry navy">
  <div class="entry-text">
    <h2>{t("Switching languages is fine", "Det går fint å bytte")}</h2>
    <p>{t("Tell Elg which languages you hold meetings in. It listens for those and no others, so a mixed meeting doesn't come out in the wrong one.", "Si til Elg hvilke språk dere snakker i møtene. Den lytter etter dem og ingen andre, så et blandet møte ikke havner på feil språk.")}</p>
  </div>
  {lang_panel(lang)}
</section>
<section class="entry flip">
  <div class="entry-text">
    <h2>{t("Who said what", "Hvem sa hva")}</h2>
    <p>{t("Elg tells everyone apart by voice. Name someone once, and the next time their name is there a second or two after they start talking.", "Elg skiller alle fra hverandre på stemmen. Gi noen et navn én gang, så står navnet der neste gang, et sekund eller to etter at de begynner å snakke.")}</p>
  </div>
  <figure class="panel people" aria-hidden="true">
    <p class="panel-title">{t('In this meeting', 'I dette møtet')}</p>
    <ul class="chips"><li class="me">{t('Me', 'Meg')}</li><li class="talking">Kari</li><li>Sam</li><li>Ola</li><li class="new">+</li></ul>
    <p class="fine chips-note">{t('Kari is talking. Elg recognised her voice from last week.', 'Kari snakker. Elg kjente igjen stemmen hennes fra forrige uke.')}</p>
  </figure>
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("Norwegian from the National Library", "Norsk fra Nasjonalbiblioteket"), t("It was trained on Norwegians actually talking.", "Den er trent på ekte norsk tale.")),
    (t("Other languages", "Andre språk"), t("Elg is good at 24 other European languages too. The rest work, but less accurately.", "Elg er god på 24 andre europeiske språk også. Resten virker, men mindre nøyaktig.")),
    (t("Close behind", "Tett på"), t("Each line turns up a couple of seconds after it's said, not at the end of the meeting.", "Replikkene dukker opp et par sekunder etter at de er sagt, ikke etter møtet.")),
  ])}
</section>
""" + closing(lang)
    return body


def notes(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Your meetings, already in Obsidian", "Møtene dine, allerede i Obsidian"),
                     t("Every meeting is an ordinary Markdown note in your vault, with nothing to sync and nothing to export.",
                       "Hvert møte er et vanlig Markdown-notat i hvelvet ditt. Ingenting å synkronisere, ingenting å eksportere."), "notes", t("Elg putting a notebook back in its row while a hare steadies the stool", "Elgen setter en notatbok på plass i rekken mens en hare holder krakken")) + job(t("When a meeting ends, I want its notes beside my other notes and linked to the people, without copying anything across.", "Når møtet er over, vil jeg ha notatene ved siden av de andre notatene mine, lenket til personene, uten å kopiere noe.")) + f"""
<section class="entry">
  <div class="entry-text">
    <h2>{t("What is saved", "Hva som lagres")}</h2>
    <p>{t("The note holds your agenda with the time each item came up, the people as links, and the decisions and action items, with the transcript in a separate file beside it. Each time links to the line where it was said.", "Agendaen med tidspunktet hvert punkt kom opp, personene som lenker, beslutninger og oppgaver, og transkripsjonen i en egen fil ved siden av. Hvert tidspunkt lenker til linjen der det ble sagt.")}</p>
  </div>
  {vault_panel(lang)}
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("People pages", "Personsider"), t("In Obsidian, each person's page lists the meetings they were in.", "I Obsidian viser hver persons side møtene de var med i.")),
    (t("Any folder will do", "Alle mapper fungerer"), t("The notes are plain Markdown files, so any editor can open them.", "Notatene er vanlige Markdown-filer, så alle skriveprogrammer kan åpne dem.")),
    (t("Who writes them", "Hvem som skriver dem"), t("Your own computer does, once the meeting is over. ", "Det gjør din egen maskin, når møtet er over. ") + a(url(lang, "summaries"), t("How Elg sums up a meeting", "Slik oppsummerer Elg et møte")) + "."),
  ])}
</section>""" + closing(lang)
    return body


def private(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("No bot in the call. Nothing in the cloud.", "Ingen robot i møtet. Ingenting i skyen."),
                     t("Elg listens on your own laptop, writes everything down there, and doesn't keep the audio.",
                       "Elg lytter på din egen maskin, skriver alt der, og lagrer ikke lyden."), "private", t("Elg in an armchair with a laptop, while a magpie tries to look in through the window", "Elgen i en lenestol med en bærbar, mens en skjære prøver å kikke inn gjennom vinduet")) + job(t("When my company or my client won't allow a note-taker on the call, I still want a record, without sending the meeting anywhere.", "Når jobben eller kunden ikke tillater notatroboter i møtet, vil jeg likevel ha et referat, uten å sende møtet noe sted.")) + f"""
<section class="entry antler">
  <div class="entry-text">
    <h2>{t("Nobody else sees it", "Ingen andre ser det")}</h2>
    <p>{t("It hears your microphone and whatever your computer plays, just as you do. Nobody gets an invitation from a bot, and there is no account to sign up for.", "Den hører mikrofonen din og det maskinen spiller av, akkurat som du. Ingen får invitasjon fra en robot, og det finnes ingen konto å registrere seg for.")}</p>
  </div>
  {desk_panel(lang)}
</section>
<section class="more">
  <h2>{t("The details", "Detaljene")}</h2>
  {facts([
    (t("No recording", "Ingen opptak"), t("Sound is held only until it's turned into text.", "Lyden holdes bare til den er gjort om til tekst.")
        + since("0.5.0", t(" If your computer falls behind, what's waiting is encrypted on your disk, and deleted as soon as it's transcribed.", " Henger maskinen etter, ligger det som venter, kryptert på disken din, og slettes så snart det er transkribert."))),
    (t("Barely any network", "Nesten ikke på nett"), t("Elg goes online to download its models, to look for new versions, which you can turn off in Settings, and to read your calendar if you've added one. Otherwise it works offline.", "Elg går på nett for å laste ned modellene, for å se etter nye versjoner, som du kan slå av i Innstillinger, og for å lese kalenderen din hvis du har lagt den til. Ellers virker den uten nett.")),
    (t("The cloud is your choice", "Skyen er ditt valg"), t("You can have a service do the transcribing or write the notes. It stays off until you switch it on.", "Du kan la en tjeneste ta transkriberingen eller notatene. Det er av til du slår det på.")),
    (t("Your meetings are yours", "Møtene er dine"), t("They are files on your computer. Delete them, move them, or open them in any program you like.", "Det er filer på maskinen din. Slett dem, flytt dem, åpne dem i hva du vil.")),
    (t("Open source", "Åpen kildekode"), t('Every line of Elg is on <a href="https://github.com/mmichelli/elg">GitHub</a>, so anyone can check what it does.', 'Hver linje i Elg ligger på <a href="https://github.com/mmichelli/elg">GitHub</a>, så hvem som helst kan sjekke hva den gjør.')),
  ])}
</section>""" + closing(lang)
    return body


def assistant(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Ask your assistant what was decided", "Spør assistenten hva dere bestemte"),
                     t("Connect Claude, or a model on your own computer, and it can search and read your meetings.", "Koble til Claude, eller en modell på din egen maskin, så kan den søke og lese i møtene dine."),
                     "assistant", t("Elg at its desk while a squirrel with a satchel brings over a notebook", "Elgen ved skrivebordet mens et ekorn med veske henter en notatbok")) + job(t("When someone asks what we agreed three weeks ago, I'd rather ask once and get the answer than dig through six sets of notes.", "Når noen spør hva vi ble enige om for tre uker siden, vil jeg spørre én gang og få svaret, ikke åpne seks notater.")) + f"""
<section class="entry navy">
  <div class="entry-text">
    <h2>{t("You don't need to remember which meeting it was", "Du trenger ikke å huske hvilket møte det var")}</h2>
    <p>{t("Ask about a person, a meeting title or something that was said. The assistant finds the meeting, reads its notes or transcript, and answers from what it finds there.", "Spør om en person, en møtetittel eller noe som ble sagt. Assistenten finner møtet, leser notatene eller transkripsjonen, og svarer ut fra det den finner der.")}</p>
  </div>
  {chat_panel(lang)}
</section>
<section class="more">
  <h2>{t("What you can ask it to do", "Det du kan be den om")}</h2>
  {facts([
    (t("Write the summary", "Skrive sammendraget"), t("The decisions, the action items, and the open questions go into the note, each with the words it's based on. Elg turns down any point whose words aren't in the meeting, and leaves your own notes alone.", "Beslutningene, oppgavene og de åpne spørsmålene kommer inn i notatet, hver med ordene den bygger på. Elg sier nei til punkter der ordene ikke finnes i møtet, og lar dine egne notater være i fred.")),
    (t("Pick up from last time", "Fortsette fra sist"), t("It reads the previous meeting too, and tells you which of its action items came up again and which nobody mentioned.", "Den leser også forrige møte, og sier hvilke oppgaver derfra som kom opp igjen, og hvilke ingen nevnte.")),
    (t("Use your own templates", "Bruke dine egne maler"), t("Write a note on how a kind of meeting should be summarised, and put it in your vault's <code>Templates</code> folder. A meeting with that note's name in its title, such as \"One-to-one with Lena\", is summarised that way.", "Skriv et notat om hvordan en type møte skal oppsummeres, og legg det i mappen <code>Templates</code> i hvelvet. Et møte som har navnet på notatet i tittelen, for eksempel «Én-til-én med Lena», oppsummeres slik.")),
    (t("Start and stop a meeting", "Starte og stoppe et møte"), t("It can do both while Elg is open. Telling the others in the meeting is still up to you.", "Det kan den så lenge Elg er åpen. Å si fra til de andre i møtet er fortsatt din jobb.")),
    (t("Tidy up", "Rydde opp"), t("It can put a name to a speaker for the whole of a meeting, have the notes rewritten, or forget a voice altogether.", "Den kan sette navn på en stemme i hele møtet, få notatene skrevet på nytt, eller glemme en stemme helt.")),
    (t("Change settings", "Endre innstillinger"), t("The languages or the microphone, say. On Linux it can also change the typeface, the colours, and the size of the text.", "Språkene eller mikrofonen, for eksempel. På Linux kan den også endre skriften, fargene og størrelsen på teksten.")),
  ])}
</section>
<section class="more">
  <h2>{t("Worth knowing before you rely on it", "Verdt å vite før du stoler på den")}</h2>
  {facts([
    (t("A cloud assistant sends what it reads", "En assistent i skyen sender det den leser"), t("When a cloud assistant such as Claude looks something up, the meeting it reads is sent to its provider. For meetings that must not leave your computer, use a model that runs on it. Lines you have removed from a transcript are never passed on.", "Når en assistent i skyen, som Claude, slår opp noe, sendes møtet den leser, til leverandøren av assistenten. For møter som ikke skal ut av maskinen din, bruker du en modell som kjører på den. Linjer du har fjernet fra transkripsjonen, blir aldri gitt videre.")),
    (t("A quotation is not a guarantee", "Et sitat er ingen garanti"), t("It proves that something was said, not that the point is fair to what people meant. Read a summary before you pass it on.", "Det viser at noe ble sagt, ikke at punktet treffer det folk mente. Les sammendraget før du sender det videre.")),
    (t("Four settings only you can change", "Fire innstillinger bare du kan endre"), t("The assistant can't set an API key, a service's address, the calendar, or a command to run, so nobody in a meeting can talk it into sending your meetings somewhere new.", "Assistenten kan ikke sette en API-nøkkel, adressen til en tjeneste, kalenderen eller en kommando som skal kjøres. Da kan ingen i et møte overtale den til å sende møtene dine et nytt sted.")),
  ])}
</section>
<section class="more wide">
  <h2>{t("Letting it set Elg up", "La den sette opp Elg")}</h2>
  <p>{t('An assistant that can run commands, such as Claude Code, can install Elg, check it, and fix it for you. Tell it: <code>Set up Elg on this computer, following elg.michelli.no/llms.txt</code>. It asks you before anything large is downloaded or anything leaves your computer.', 'En assistent som kan kjøre kommandoer, som Claude Code, kan installere Elg, sjekke den og rette det som er galt. Si: <code>Sett opp Elg på denne maskinen etter elg.michelli.no/llms.txt</code>. Den spør deg før noe stort lastes ned eller noe forlater maskinen.')}</p>
</section>
<section class="more wide">
  <h2>{t("Connecting it", "Koble den til")}</h2>
  <p class="connect-lede">{t("Open Elg once first, so that it knows where your notes are kept. Then, if you use Claude Code, run:", "Åpne Elg én gang først, så den vet hvor notatene ligger. Bruker du Claude Code, kjører du så:")}</p>
  <dl class="connect">
    <div><dt>Linux</dt><dd><code>claude mcp add elg -- elg-mcp</code></dd></div>
    <div><dt>Mac</dt><dd><code>claude mcp add elg -- /Applications/Elg.app/Contents/MacOS/elg-mcp</code></dd></div>
    <div><dt>Windows</dt><dd>{t("Use the same command, with the full path to <code>elg-mcp.exe</code> in the Elg folder.", "Samme kommando, med full sti til <code>elg-mcp.exe</code> i Elg-mappen.")}</dd></div>
  </dl>
  <p class="fine table-note">{t('Any client that supports MCP will work, including the Claude desktop app and LM Studio: give it the same program as its command. There is more in the <a href="https://github.com/mmichelli/elg/blob/main/docs/assistant.md">user guide</a>.', 'Det virker med alle klienter som snakker MCP, som Claude-appen eller LM Studio: gi dem det samme programmet som kommando. Det står mer i <a href="https://github.com/mmichelli/elg/blob/main/docs/assistant.md">brukerveiledningen</a> (på engelsk).')}</p>
</section>""" + closing(lang)
    return body


def download(lang):
    t = (lambda en, no: en if lang == "en" else no)
    version, day = newest(lang)
    speak = since("0.5.0", f'''<li><h3>{t("Say what you speak in meetings", "Si hva dere snakker i møtene")}</h3><p>{t("Norwegian and English, English, or something else. Mixing is fine.", "Norsk og engelsk, engelsk, eller noe annet. Dere kan godt blande.")}</p></li>''')
    body = page_head(t("Download Elg", "Last ned Elg"),
                     t(f"Free for Mac, Windows, and Linux. Version {version} came out on {day}.", f"Gratis for Mac, Windows og Linux. Versjon {version} kom {day}.") + f" {coming(lang)}", "download", t("Elg picking up a parcel at the cabin door as a hare hops off through the snow", "Elgen henter en pakke i hyttedøren mens en hare hopper av gårde i snøen")) + f"""
<section class="download">{platforms(lang)}
  <div class="open-anyway">
    <p>{t("<b>A Mac stops Elg the first time,</b> because Elg isn't signed by Apple yet. In the warning, choose <b>Done</b>, not Move to Trash. Open System Settings, go to <b>Privacy &amp; Security</b>, scroll down to Security, and choose <b>Open Anyway</b>; the button is there for about an hour after you tried. The Mac asks once more, and then for your password. After that, Elg opens like any other app. A Mac that your employer manages may not show the button.", "<b>Mac-en stopper Elg første gang,</b> fordi Elg ikke er signert av Apple ennå. Velg <b>Ferdig</b> i advarselen, ikke Flytt til papirkurven. Åpne Systeminnstillinger, gå til <b>Personvern og sikkerhet</b>, rull ned til Sikkerhet, og velg <b>Åpne likevel</b>. Knappen er der i omtrent en time etter at du prøvde. Mac-en spør én gang til, og så etter passordet ditt. Etterpå åpner Elg seg som alle andre apper. En Mac som arbeidsgiveren din styrer, viser kanskje ikke knappen.")}</p>
    <p>{t("<b>Windows stops it too,</b> because Elg isn't code-signed yet. A blue box says that Windows protected your PC: choose <b>More info</b>, then <b>Run anyway</b>. If Edge holds the download back first, open the three dots beside it and choose <b>Keep</b>, <b>Show more</b>, and <b>Keep anyway</b>. A PC with Smart App Control switched on can't run Elg yet.", "<b>Windows stopper den også,</b> fordi Elg ikke er kodesignert ennå. En blå boks sier at Windows beskyttet PC-en: velg <b>Mer informasjon</b>, og så <b>Kjør likevel</b>. Holder Edge nedlastingen tilbake først, åpner du de tre prikkene ved siden av den og velger <b>Behold</b>, <b>Vis mer</b> og <b>Behold likevel</b>. En PC der Smart appkontroll er slått på, kan ikke kjøre Elg ennå.")}</p>
  </div>
</section>
<section class="steps">
  <h2>{t("Getting started", "Kom i gang")}</h2>
  <ol>
    <li><h3>{t("Give your notes a home", "Gi notatene et hjem")}</h3><p>{t("The first time you open Elg, it offers a folder in your documents. If you keep an Obsidian vault, choose that instead.", "Første gang du åpner Elg, foreslår den en mappe blant dokumentene dine. Har du et Obsidian-hvelv, velger du det i stedet.")}</p></li>
    {speak}
    <li><h3>{t("Start the download", "Start nedlastingen")}</h3><p>{t("4.5 GB, or 4.9 GB with Norwegian, and only once. Not one for hotel wi-fi. You can start a meeting before it's done.", "4,5 GB, eller 4,9 GB med norsk, og bare én gang. Kanskje ikke på hotell-wifi. Du kan starte et møte før den er ferdig.")}</p></li>
    <li><h3>{t("Start a meeting", "Start et møte")}</h3><p>{t("Type the agenda, then talk. When Zoom, Teams or Google Meet starts, Elg offers to take notes.", "Skriv agendaen og snakk. Når Zoom, Teams eller Google Meet starter, tilbyr Elg å ta notater.")}</p></li>
  </ol>
</section>
<section class="more">
  <h2>{t("What it needs", "Hva den trenger")}</h2>
  {facts([
    (t("Disk", "Lagring"), t("About 5 GB for what it downloads.", "Rundt 5 GB til det den laster ned.")),
    (t("Memory", "Minne"), t("About 5.5 GB free while it writes the notes. With less, everything else still works, and Elg offers to have the notes written by a service you choose or by your own assistant.", "Rundt 5,5 GB ledig mens den skriver notatene. Har maskinen mindre, virker alt annet likevel, og Elg tilbyr å la en tjeneste du velger, eller din egen assistent, skrive dem.")),
    (t("Help", "Hjelp"), t('The <a href="/guide/">guide</a> shows you around. Stuck, or found a bug? Tell us on <a href="https://github.com/mmichelli/elg/issues">GitHub</a>.', '<a href="/no/veiledning/">Veiledningen</a> viser deg rundt. Står du fast, eller har du funnet en feil? Si fra på <a href="https://github.com/mmichelli/elg/issues">GitHub</a>.')),
  ])}
</section>"""
    return body


def answers(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("The answer, while they're still asking", "Svaret, mens de ennå spør"),
                     t("Keep the questions people ask you in a folder, with their answers. When one of them comes up in a meeting, so does its answer.",
                       "Samle spørsmålene du får, i en mappe, sammen med svarene. Når ett av dem kommer opp i et møte, gjør svaret det også."), "faq", t("Elg behind a shop counter, listening to a hedgehog with a question", "Elgen bak en disk, mens et pinnsvin spør om noe")) + job(t("When someone asks me something I've answered before, I want the answer in front of me, so I don't have to say I'll get back to them.", "Når noen spør om noe jeg har svart på før, vil jeg ha svaret foran meg, så jeg slipper å si at jeg må komme tilbake til det.")) + f"""
<section class="entry">
  <div class="entry-text">
    <h2>{t("In the meeting", "I møtet")}</h2>
    <p>{t("When someone asks a question you have an answer to, one quiet line comes up with the question and the start of your answer. Leave it alone and it goes away after a minute.", "Når noen stiller et spørsmål du har et svar på, dukker én stille linje opp med spørsmålet og starten på svaret ditt. Lar du den stå, er den borte etter et minutt.")}</p>
  </div>
  {answer_panel(lang)}
</section>
<section class="entry flip">
  <div class="entry-text">
    <h2>{t("When it's over", "Når møtet er ferdig")}</h2>
    <p>{t("Elg lists the questions that were asked and what was said in reply. Tidy up the wording and add the ones worth keeping, so they're ready next time.", "Elg viser spørsmålene som ble stilt, og det som ble svart. Rett på ordene og legg til de som er verdt å ta vare på, så er de klare til neste gang.")}</p>
  </div>
  {afterwards_panel(lang)}
</section>
<section class="entry">
  <div class="entry-text">
    <h2>{t("A folder of ordinary files", "En mappe med vanlige filer")}</h2>
    <p>{t("Each answer is a Markdown note in the <b>Q&amp;A</b> folder, next to <b>Meetings</b>, or in another folder you choose in Settings. The note's title is the question. If people ask it in several ways, list them all under <code>questions</code> at the top, in any language. Short answers can share a file, with each question as a heading.", "Hvert svar er et Markdown-notat i mappen <b>Q&amp;A</b>, ved siden av <b>Meetings</b>, eller i en annen mappe du velger i Innstillinger. Spørsmålet er tittelen på notatet. Stiller folk det på flere måter, lister du dem opp under <code>questions</code> øverst, på hvilket språk du vil. Korte svar kan dele en fil, med hvert spørsmål som overskrift.")}</p>
  </div>
  {qa_file(lang)}
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("It keeps quiet", "Den holder seg i bakgrunnen"), t("It shows one answer at a time, only when it's sure, and never the same one twice in a meeting.", "Den viser ett svar om gangen, bare når den er sikker, og aldri det samme to ganger i ett møte.")),
    (t("Ask when it stays silent", "Spør når den tier"), t("If someone puts the question in words other than yours, press Ctrl Shift A (⌘ Shift A on a Mac), and Elg lists up to three answers that fit.", "Spør noen med andre ord enn dine, trykker du Ctrl Shift A (⌘ Shift A på Mac), så viser Elg opptil tre svar som passer.")),
    (t("Questions without an answer", "Spørsmål uten svar"), t("Add a question nobody could answer, and it waits on the home screen until you've found out.", "Legg til et spørsmål ingen kunne svare på, så venter det på startsiden til du har funnet det ut.")),
    (t("How old an answer is", "Hvor gammelt er svaret?"), t("Elg shows when an answer was last changed, so you notice last year's price before you say it out loud.", "Elg viser når svaret sist ble endret, så du oppdager fjorårets pris før du sier den høyt.")),
  ])}
</section>""" + closing(lang)
    return body


def table(head, rows):
    th = "".join(f"<th>{h}</th>" for h in head)
    tr = "".join("<tr>" + "".join(f"<td>{c}</td>" for c in r) + "</tr>" for r in rows)
    return f'<div class="table-wrap"><table><thead><tr>{th}</tr></thead><tbody>{tr}</tbody></table></div>'


def a(href, text):
    return f'<a href="{href}">{text}</a>'


def uses(lang):
    t = (lambda en, no: en if lang == "en" else no)
    items = [
        (t("The weekly team meeting", "Det ukentlige teammøtet"),
         t("The same agenda every week. Elg notes when you reached each item, and next week's follow-up begins with what you decided.", "Samme agenda hver uke. Elg noterer når dere kom til hvert punkt, og neste ukes oppfølging starter med det dere bestemte."),
         t("Agenda, follow-ups", "Agenda, oppfølging")),
        (t("One-to-ones", "Medarbeidersamtaler og én-til-én"),
         t("Nothing leaves your laptop, and the person's page in your vault shows every conversation you've had with them.", "Ingenting forlater maskinen, og personens side i hvelvet viser alle samtalene dere har hatt."),
         t("Privacy, people pages", "Personvern, personsider")),
        (t("Client and sales calls", "Kunde- og salgsmøter"),
         t("No bot joins the client's call. Afterwards you know who promised what, and when.", "Ingen robot blir med i kundens møte. Etterpå vet du hvem som lovet hva, og når."),
         t("No bot, action items", "Ingen robot, oppgaver")),
        (t("Board and committee meetings", "Styre- og utvalgsmøter"),
         t("Each item shows who was speaking and when you reached it, which makes a good start on the minutes.", "Ved hver sak står det hvem som snakket og når dere kom til den. En god start på protokollen."),
         t("Agenda, decisions", "Agenda, beslutninger")),
        (t("Housing co-ops and clubs", "Borettslag, sameier og lag"),
         t("Evening meetings in Norwegian, with the odd English word. It's free, and nobody needs an account.", "Kveldsmøter på norsk, med et og annet engelsk ord. Gratis, og ingen trenger en konto."),
         t("Norwegian, free", "Norsk, gratis")),
        (t("Interviews and user research", "Intervjuer og brukertester"),
         t("A transcript with a name on every line, and quotes you can trust, because they're what was said.", "En transkripsjon med navn på hver linje, og sitater du kan stole på fordi det var det som ble sagt."),
         t("Voices, quoted summary", "Stemmer, sammendrag med sitater")),
        (t("Around one table", "Rundt ett bord"),
         t("Everyone is in one room, with a single laptop on the table. Turn on \"Everyone is in the room\" before you start the meeting, and Elg tells the voices apart.", "Alle i samme rom og én maskin på bordet. Slå på «Alle er i samme rom» før du starter møtet, så skiller Elg stemmene fra hverandre."),
         t("In the room", "I samme rom")),
    ]
    body = page_head(t("Where people use Elg", "Hvor folk bruker Elg"),
                     t("Elg suits any meeting with a list of things to get through.", "Elg passer til alle møter med en liste over ting dere skal gjennom."), "uses", t("Elg in a meeting with a fox, a hare, and a hedgehog on a stack of books", "Elgen i møte med en rev, en hare og et pinnsvin på en stabel bøker")) + f"""
<section class="more wide">
  <h2>{t("The meetings they use it for", "Møtene de bruker den i")}</h2>
  {rows([(h, p, a(url(lang, pg), f)) for (h, p, f), pg in zip(items, ["agenda", "private", "private", "agenda", "languages", "languages", "languages"])])}
</section>
<section class="more">
  <h2>{t("Where it's the wrong tool", "Når den ikke passer")}</h2>
  {facts([
    (t("A loud room or a big hall", "Et støyende rom eller en stor sal"), t("Elg can tell apart the voices around one table. In a large hall, or when people talk over each other, it mixes them up.", "Elg skiller stemmene rundt ett bord. I en stor sal, eller når folk snakker i munnen på hverandre, blander den dem sammen.")),
    (t("An agenda on a single subject", "En agenda om én ting"), t("Elg recognises an item by what the conversation is about, so when every item is on the same subject, it can't tell them apart.", "Elg kjenner igjen et punkt ut fra hva dere snakker om. Når alle punktene handler om det samme, klarer den ikke å skille mellom dem.")),
    (t("Word-perfect minutes", "Ordrett protokoll"), t("The transcript is good but not flawless. For anything with legal weight, someone still has to read it through.", "Transkripsjonen er god, men ikke feilfri. Skal den brukes til noe juridisk, må noen fortsatt lese gjennom den.")),
  ])}
</section>""" + closing(lang)
    return body


def faq(lang):
    t = (lambda en, no: en if lang == "en" else no)
    qa = [
        (t("Does it work with Teams, Zoom and Meet?", "Virker den med Teams, Zoom og Meet?"),
         t("Yes. Elg listens to your microphone and to whatever your computer plays, so it works with any calling app, including those that run in a browser.", "Ja. Elg lytter til mikrofonen din og til det maskinen spiller av, så den virker med alle møteprogrammer, også de som kjører i nettleseren.")),
        (t("Do I need to be online?", "Må jeg være på nett?"),
         t("Only once, to download the models. After that Elg works offline.", "Bare én gang, for å laste ned modellene. Etter det virker Elg uten nett.")),
        (t("How do I update?", "Hvordan oppdaterer jeg?"),
         t("Press Update now when the home screen says there's a new version. You can also download it from this site and install it over the old one. Your notes and settings stay as they are.", "Trykk Oppdater nå når startsiden sier at det er kommet en ny versjon. Du kan også laste den ned herfra og installere den over den gamle. Notatene og innstillingene dine blir som de var.")),
        (t("Is the audio saved?", "Lagres lyden?"),
         t("No. Elg keeps it only until it's been turned into text, then throws it away.", "Nei. Elg beholder den bare til den er gjort om til tekst, og kaster den så.")),
        (t("Where do my meetings end up?", "Hvor havner møtene mine?"),
         t("In your vault, in a Meetings folder: one note per meeting, with the transcript in a Transcripts folder beside it.", "I hvelvet ditt, i en Meetings-mappe: ett notat per møte, med transkripsjonen i en Transcripts-mappe ved siden av.")),
        (t("Which languages does it understand?", "Hvilke språk forstår den?"),
         t("Norwegian, English and 24 other European languages well. Others work, but less accurately.", "Norsk, engelsk og 24 andre europeiske språk godt. Andre språk virker, men mindre nøyaktig.")),
        *since("0.5.0", [(t("It keeps getting a name wrong. What can I do?", "Den hører et navn feil hver gang. Hva gjør jeg?"),
         t("Open the meeting and choose Correct a word. The name is corrected throughout that meeting, and whenever Elg hears it the same way again.", "Åpne møtet og velg «Rett et ord». Da blir navnet riktig i hele møtet, og hver gang Elg hører det på samme måte igjen."))], []),
        (t("How do I make it forget a voice?", "Hvordan får jeg den til å glemme en stemme?"),
         t("Settings lists every voice Elg remembers, each with a Forget button.", "Innstillinger viser alle stemmene Elg husker, hver med en Glem-knapp.")),
        (t("Will it slow down my call?", "Gjør den samtalen treg?"),
         t("It shouldn't. Elg saves the heavy work, writing the notes, for after the call.", "Det skal den ikke. Elg sparer det tunge arbeidet, å skrive notatene, til samtalen er over.")),
        (t("Can I use it at work?", "Kan jeg bruke den på jobben?"),
         t('Yes, in a company of any size. The app and its models are open for work use. See the ' + a(url('en', 'terms'), 'terms') + '.',
           'Ja, i selskaper av alle størrelser. Appen og modellene er åpne for bruk på jobb. Se ' + a(url('no', 'terms'), 'vilkårene') + '.')),
        (t("Should I tell people I'm using it?", "Bør jeg si fra at jeg bruker den?"),
         t("Yes. Tell everyone in the meeting that you're taking notes with Elg. In some places the law says you must.", "Ja. Si fra til alle i møtet at du tar notater med Elg. Noen steder krever loven det.")),
        (t("Who makes it?", "Hvem lager den?"),
         t("It's a hobby project from Norway, built in the open on " + a("https://github.com/mmichelli/elg", "GitHub") + ". Bug reports and ideas are welcome there.", "Et hobbyprosjekt fra Norge, laget åpent på " + a("https://github.com/mmichelli/elg", "GitHub") + ". Si gjerne fra der om feil og ideer.")),
    ]
    items = "".join(f"<details><summary>{q}</summary><p>{ans}</p></details>" for q, ans in qa)
    body = page_head(t("Questions", "Spørsmål"), t("The things people tend to ask first.", "Det folk spør om først."), "faq", t("Elg behind a shop counter, listening to a hedgehog with a question", "Elgen bak en disk, mens et pinnsvin spør om noe")) + f'<section class="faq">{items}</section>' + closing(lang)
    return body


def credits(lang):
    t = (lambda en, no: en if lang == "en" else no)
    H = "https://huggingface.co/"
    models = [
        (a(H + "nvidia/parakeet-tdt-0.6b-v3", "Parakeet TDT 0.6B v3"), "NVIDIA", t("Speech to text, 25 languages", "Tale til tekst, 25 språk"), "CC BY 4.0"),
        (a(H + "NbAiLab/nb-whisper-small", "NB-Whisper small"), t("National Library of Norway", "Nasjonalbiblioteket"), t("Norwegian speech to text", "Norsk tale til tekst"), "Apache 2.0"),
        (a(H + "openai/whisper-tiny", "Whisper tiny"), "OpenAI", t("Other languages", "Andre språk"), "MIT"),
        (a(H + "speechbrain/lang-id-voxlingua107-ecapa", "VoxLingua107 ECAPA"), "SpeechBrain", t("Telling languages apart", "Skille språk"), "Apache 2.0"),
        (a("https://github.com/snakers4/silero-vad", "Silero VAD"), "Silero", t("Detecting speech", "Finne tale"), "MIT"),
        (a("https://github.com/wenet-e2e/wespeaker", "CAM++ (VoxCeleb)"), "WeSpeaker", t("Telling voices apart", "Skille stemmer"), "Apache 2.0"),
        (a(H + "intfloat/multilingual-e5-base", "multilingual-e5-base"), "Microsoft, Liang Wang et al.", t("Finds the agenda item the conversation has reached", "Finner agendapunktet samtalen har kommet til"), "MIT"),
        (a(H + "sentence-transformers/paraphrase-multilingual-mpnet-base-v2", "paraphrase-multilingual-mpnet-base-v2"), "Nils Reimers et al.", t("Matches a question to one you have answered", "Kobler et spørsmål til ett du har svart på"), "Apache 2.0"),
        (a(H + "cross-encoder/mmarco-mMiniLMv2-L12-H384-v1", "mmarco-mMiniLMv2-L12-H384-v1"), "Sentence Transformers, Nils Reimers et al.", t("Finds what was said that answers your question", "Finner det som ble sagt som svarer på spørsmålet ditt"), "Apache 2.0"),
        (a(H + "google/gemma-4-E2B-it", "Gemma 4 E2B"), "Google DeepMind", t("Writing the notes, in any language", "Skrive notatene, på alle språk"), "Apache 2.0"),
    ]
    libs = [
        (a("https://github.com/k2-fsa/sherpa-onnx", "sherpa-onnx"), t("Runs the speech models", "Kjører talemodellene"), "Apache 2.0"),
        (a("https://onnxruntime.ai", "ONNX Runtime"), t("Runs the checklist models and the language detector", "Kjører sjekklistemodellene og språkgjenkjenningen"), "MIT"),
        (a("https://github.com/ggml-org/llama.cpp", "llama.cpp"), t("Runs the notes model", "Kjører notatmodellen"), "MIT"),
        (a("https://github.com/huggingface/tokenizers", "tokenizers"), t("Splits text up for them", "Deler opp tekst for dem"), "Apache 2.0"),
        (a("https://github.com/dignifiedquire/sonora", "sonora"), t("Echo cancellation", "Ekkofjerning"), "BSD 3-Clause"),
        (a("https://github.com/RustAudio/cpal", "cpal"), t("Audio input", "Lyd inn"), "Apache 2.0"),
        (a("https://gtk.org", "GTK 4") + ", " + a("https://gnome.pages.gitlab.gnome.org/libadwaita/", "libadwaita"), t("The Linux app", "Linux-appen"), "LGPL 2.1+"),
        (a("https://github.com/microsoft/WindowsAppSDK", "Windows App SDK"), t("The Windows app", "Windows-appen"), "MIT"),
        (a("https://github.com/pykeio/ort", "ort") + ", serde, chrono, regex, ndarray", t("The Rust building blocks", "Byggeklossene i Rust"), "MIT / Apache 2.0"),
    ]
    data = [
        (a("https://groups.inf.ed.ac.uk/ami/corpus/", "AMI Meeting Corpus"), t("Real meetings, used for tuning and testing", "Ekte møter, brukt til å tilpasse og teste"), "CC BY 4.0"),
        (a("https://www.nb.no/sprakbanken/ressurskatalog/oai-nb-no-sbr-85/", "NB Samtale") + t(", National Library of Norway", ", Nasjonalbiblioteket"), t("Norwegian conversations, used for tuning and testing", "Norske samtaler, brukt til å tilpasse og teste"), "CC0"),
        (a("https://github.com/Yale-LILY/QMSum", "QMSum") + " / ICSI", t("Research meetings, used for tuning and testing", "Forskningsmøter, brukt til å tilpasse og teste"), "MIT"),
        (a("https://rsms.me/inter/", "Inter") + ", " + a("https://github.com/floriankarsten/space-grotesk", "Space Grotesk"), t("The typefaces on this site", "Skriftene på dette nettstedet"), "SIL OFL 1.1"),
    ]
    body = page_head(t("Credits", "Takk til"),
                     t("Elg is built on other people's work. Here is whose, and under which licence.", "Elg står på andres skuldre. Her er hvem, og under hvilken lisens.")) + f"""
<section class="more wide"><h2>{t("Models", "Modeller")}</h2>{table([t("Model", "Modell"), t("From", "Fra"), t("Used for", "Brukes til"), t("Licence", "Lisens")], models)}</section>
<section class="more wide"><h2>{t("Libraries", "Biblioteker")}</h2>{table([t("Library", "Bibliotek"), t("Used for", "Brukes til"), t("Licence", "Lisens")], libs)}</section>
<section class="more wide"><h2>{t("Data and type", "Data og skrift")}</h2>{table([t("Source", "Kilde"), t("Used for", "Brukes til"), t("Licence", "Lisens")], data)}
<p class="fine table-note">{t('The full list of libraries, with versions, is in the <a href="https://github.com/mmichelli/elg">source</a>.', 'Hele listen over biblioteker, med versjoner, ligger i <a href="https://github.com/mmichelli/elg">kildekoden</a>.')}</p></section>"""
    return body


def terms(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Terms of use", "Vilkår for bruk"),
                     t("These are the terms in plain English. The licences themselves are the binding text.", "Dette er vilkårene med vanlige ord. Det er lisensene selv som er bindende.")) + f"""
<section class="more wide">{facts([
    (t("The app is MIT-licensed", "Appen har MIT-lisens"),
     t('You may use, change and share it, at home or at work. The full wording is in the <a href="https://github.com/mmichelli/elg/blob/main/LICENSE">MIT licence</a>.', 'Bruk den, endre den, del den, hjemme eller på jobben. Hele teksten står i <a href="https://github.com/mmichelli/elg/blob/main/LICENSE">MIT-lisensen</a>.')),
    (t("No warranty", "Ingen garanti"),
     t("Elg is a hobby project, provided as is. A transcript, or a mark beside an item, can be wrong, so check anything that matters.", "Elg er et hobbyprosjekt, og du får den som den er. En transkripsjon eller et merke ved et punkt kan være feil. Sjekk det som betyr noe.")),
    (t("The models have their own licences", "Modellene har egne lisenser"),
     t('Each is open for any use, at home or at work, under its own licence. See the ' + a(url('en', 'credits'), 'credits') + '.',
       'Alle er åpne for all bruk, hjemme eller på jobben, hver under sin egen lisens. Se ' + a(url('no', 'credits'), 'Takk til') + '.')),
    (t("Tell people you're taking notes", "Si fra at du tar notater"),
     t("You are responsible for how you use Elg. Let everyone in the meeting know. In Norway and much of Europe, recording or transcribing other people can require their consent.",
       "Du har ansvaret for hvordan du bruker Elg. Si fra til alle i møtet. I Norge og store deler av Europa kan opptak eller transkribering av andre kreve samtykke.")),
    (t("Your data", "Dine data"),
     t("Meetings stay on your computer. If you switch on a cloud service, whatever you send it is covered by that service's terms.", "Møtene blir på maskinen din. Slår du på en skytjeneste, gjelder den tjenestens vilkår for det du sender.")),
    (t("This website", "Dette nettstedet"),
     t("No cookies and no tracking on this site. It's hosted on GitHub Pages, which keeps its own server logs.", "Ingen informasjonskapsler og ingen sporing. Det ligger på GitHub Pages, som har sine egne serverlogger.")),
  ])}</section>"""
    return body


def ethics(lang):
    t = (lambda en, no: en if lang == "en" else no)
    L = lambda href, text: a(href, text)
    rules = rows([
        (t("Ask first", "Spør først"),
         t("Say at the outset that Elg is taking notes and that it keeps the text, not the sound. Say so again when someone joins late. If anyone objects, don't use it.",
           "Si fra i starten at Elg tar notater, og at den tar vare på tekst, ikke lyd. Si det igjen når noen kommer sent. Sier noen nei, la være."),
         t("In Elg, put a line at the top of the notepad, so that the saved note records who was told.", "I Elg: skriv en linje øverst i notatblokken, så står det i notatet hvem som fikk beskjed.")),
        (t("Stop when it isn't appropriate", "Stopp når det ikke passer"),
         t("When the talk turns to a personal matter, a health question or something said off the record, stop, and start again when you are back on the agenda.",
           "En personlig sak, et helsespørsmål, noe som sies utenfor referatet: stopp, og start igjen når dere er tilbake på agendaen."),
         t("In Elg, press Stop, and nothing after that is heard. × takes a line out of the notes.", "I Elg trykker du Stopp, og ingenting etter det blir hørt. × tar en linje ut av notatene.")),
        (t("Share notes only with the room's consent", "Del notatene bare når de som var der, sier ja"),
         t("The people in the meeting decide who else may read what they said. Send the notes to those who were there, and ask before you pass them any further.",
           "De som var i møtet, bestemmer hvem andre som får lese det de sa. Send notatene til dem som var der, og spør før du sender dem videre."),
         t("In Elg, the notes are a file on your computer, and they stay there until you share them.", "I Elg: notatene er en fil på maskinen din, og de blir der til du deler dem.")),
        (t("Keep the transcript to yourself", "Hold transkripsjonen for deg selv"),
         t("A word-for-word transcript holds half-sentences and asides nobody meant to put on record. Share the summary and the decisions instead.",
           "En ordrett transkripsjon har halve setninger og sidebemerkninger ingen mente skulle stå skrevet. Del sammendraget og beslutningene i stedet."),
         t("In Elg, the summary and the agenda are kept apart from the transcript.", "I Elg: sammendraget og agendaen står for seg, atskilt fra transkripsjonen.")),
        (t("Forget voices you shouldn't keep", "Glem stemmer du ikke bør beholde"),
         t("A named voice lets Elg recognise someone the next time. Name a voice only with that person's agreement, and forget it when they leave or ask you to.",
           "Når en stemme har fått navn, kjenner Elg personen igjen neste gang. Gi en stemme navn bare når personen sier ja, og glem den når de slutter eller ber om det."),
         t("In Elg, go to Settings, then What Elg remembers, and press Forget.", "I Elg: gå til Innstillinger, så Det Elg husker, og trykk Glem.")),
    ])
    harder = facts([
        (t("People who can't easily say no", "Folk som vanskelig kan si nei"),
         t("Someone you manage, a job candidate, a patient or a client in difficulty may find it hard to refuse, so their yes counts for little. Think twice, or take notes by hand.",
           "Noen du er leder for, en jobbsøker, en pasient, en kunde i en vanskelig situasjon. De kan ha vanskelig for å si nei, så et ja fra dem veier lite. Tenk deg om, eller skriv for hånd.")),
        (t("Sensitive meetings", "Sensitive møter"),
         t("These include health, HR and disciplinary meetings, legal advice, union business and therapy. Leave Elg switched off unless your organisation has considered it and approved.",
           "Helse, personalsaker og disiplinærmøter, juridiske råd, fagforeningssaker, terapi. La Elg være av, med mindre virksomheten din har vurdert det og sagt ja.")),
        (t("Check before you act", "Sjekk før du gjør noe med det"),
         t("A name on the wrong line puts words in someone's mouth, so read who said what. The mark beside an item shows when it came up. It does not show that anyone agreed.",
           "Et navn på feil linje legger ord i munnen på noen. Les hvem som sa hva. Merket ved et punkt sier når det kom opp. Det sier ikke at noen ble enige.")),
        (t("Copies are copies", "Kopier er kopier"),
         t("A synced folder, a cloud transcription service and an AI assistant that reads your meetings all pass the text to someone else. Choose them deliberately, and keep sensitive meetings on your own computer.",
           "En synkronisert mappe, en transkriberingstjeneste i skyen eller en KI-assistent som leser møtene dine, gir alle teksten til noen andre. Velg dem bevisst, og hold sensitive møter på din egen maskin.")),
        (t("At work, check the rules", "På jobben: sjekk reglene"),
         t("Datatilsynet, the Norwegian data protection authority, sees many breaches in which staff transcribe meetings with tools their employer has not approved, so ask first. An employer rolling Elg out needs a legitimate reason, must consult employee representatives and tell staff in advance, and must never use it to monitor or rate people.",
           "Datatilsynet ser mange avvik der ansatte transkriberer møter med verktøy arbeidsgiveren ikke har godkjent. Spør først. Arbeidsgivere som tar i bruk Elg, trenger en saklig grunn, må drøfte det med tillitsvalgte og si fra på forhånd, og må aldri bruke det til å overvåke eller vurdere folk.")),
    ])
    law = table([t("Where", "Hvor"), t("What it means for you", "Hva det betyr for deg")], [
        (t("Norway", "Norge"), t("Recording a conversation between other people, or a closed meeting you are not attending, is a criminal offence (", "Å ta opp en samtale mellom andre, eller et lukket møte du ikke er med i, er straffbart (") + L("https://lovdata.no/lov/2005-05-20-28/§205", "straffeloven § 205") + t("). Datatilsynet's view is that recording a meeting is usually not private use, so you should tell people and obtain their agreement beforehand (", "). Datatilsynet sier at opptak av møter som regel ikke er privat bruk, så du bør si fra og få samtykke på forhånd (") + L("https://www.datatilsynet.no/personvern-pa-ulike-omrader/overvaking-og-sporing/lydopptak/privatpersoners-lydopptak/", "Datatilsynet") + ")."),
        (t("EU and EEA", "EU og EØS"), t("A transcript is personal data, so ", "En transkripsjon er personopplysninger, så ") + L("https://eur-lex.europa.eu/eli/reg/2016/679/oj", "GDPR") + t(" applies to anything beyond purely private use. Tell people, keep only what you need, and delete it when asked.", " gjelder utenfor rent privat bruk: si fra, behold bare det du trenger, og slett når noen ber om det.")),
        (t("Voices", "Stemmer"), t("A voice used to recognise a person is biometric data. The ", "En stemme som brukes til å kjenne igjen en person, er biometriske opplysninger. ") + L("https://www.edpb.europa.eu/system/files/2021-07/edpb_guidelines_202102_on_vva_v2.0_adopted_en.pdf", t("European Data Protection Board", "Personvernrådet i EU")) + t(" says this requires the person's explicit consent.", " sier at det krever personens uttrykkelige samtykke.")),
        (t("EU AI Act", "EUs KI-forordning"), t("AI that reads people's emotions at work or in school is banned (", "KI som leser følelser på jobb eller i skolen, er forbudt (") + L("https://ai-act-service-desk.ec.europa.eu/en/ai-act/article-5", t("article 5", "artikkel 5")) + t("). Elg has no mood or sentiment features, and never will.", "). Elg har ingen funksjoner for humør eller stemning, og får det aldri.")),
        (t("United States", "USA"), t("Some states, California among them, require everyone's consent before a private conversation is recorded. Illinois treats voiceprints as biometric data. Follow the strictest rule that applies to anyone on the call.", "Noen delstater, som California, krever samtykke fra alle for å ta opp en privat samtale. Illinois regner stemmeavtrykk som biometriske opplysninger. Følg den strengeste regelen blant dem som er med.")),
    ])
    body = page_head(t("Taking notes fairly", "Ta notater på en ryddig måte"),
                     t("Elg writes down what other people say. Here's how to use it so they'd be glad you did.", "Elg skriver ned det andre sier. Slik bruker du den, så de blir glade for at du gjorde det."), "ethics", t("Elg with the headphones off and the notebook closed, listening to a fox", "Elgen med hodetelefonene av og notatboken lukket, mens den lytter til en rev")) + f"""
<section class="more wide"><h2>{t("Five rules", "Fem regler")}</h2>{rules}</section>
<section class="more"><h2>{t("The harder cases", "De vanskelige tilfellene")}</h2>{harder}</section>
<section class="more wide"><h2>{t("The law, in brief", "Hva loven sier, kort")}</h2>{law}
<p class="card-foot">{t("This summary is meant to help you think things through and is not legal advice. When it matters, ask someone who knows your situation.", "Dette er ment som en hjelp til å tenke gjennom tingene, ikke som juridisk rådgivning. Når det betyr noe, spør noen som kjenner situasjonen din.")}</p></section>""" + closing(lang)
    return body


def summaries(lang):
    t = (lambda en, no: en if lang == "en" else no)
    idea = "https://github.com/mmichelli/elg/issues/new?title=" + t("Notes%3A%20", "Notater%3A%20")
    body = page_head(t("How Elg sums up a meeting", "Slik oppsummerer Elg et møte"),
                     t("While you talk, Elg quotes the meeting. Afterwards it writes the notes, on your own computer.",
                       "Mens dere snakker, siterer Elg møtet. Etterpå skriver den notatene, på din egen maskin."), "how", t("Elg listening in on a video call and writing in a notebook", "Elgen lytter til en videosamtale og skriver i en notatbok")) + f"""
<section class="more">
  <h2>{t("What you get", "Hva du får")}</h2>
  {facts([
    (t("While you talk", "Mens dere snakker"), t("Ctrl M (⌘M on a Mac) shows the key points, decisions, action items, and open questions so far, quoted, with who said them and when. Just before you hang up is a good moment.", "Ctrl M (⌘M på Mac) viser hovedpunktene, beslutningene, oppgavene og de åpne spørsmålene så langt, sitert, med hvem som sa dem og når. Rett før dere legger på, er et godt tidspunkt.")),
    (t("Once the meeting is saved", "Når møtet er lagret"), t("Elg writes the notes from the agenda, what you typed, and what was said. What you typed is kept word for word. A short meeting takes about a minute, and a long one a few minutes.", "Elg skriver notatene ut fra agendaen, det du skrev, og det som ble sagt. Det du skrev, beholdes ord for ord. Et kort møte tar omtrent et minutt, et langt noen få.")),
    (t("What Elg takes out", "Hva Elg tar bort"), t("A figure nobody said, a task for someone who wasn't there, a name nobody mentioned. It won't catch every mistake, so each time in the note takes you to the line where it was said.", "Et tall ingen sa, en oppgave til noen som ikke var med, et navn ingen nevnte. Den fanger ikke alle feil, så hvert tidspunkt i notatet tar deg til linjen der det ble sagt.")),
    (t("Pauses are on the record", "Pauser står i referatet"), t("When you stop and carry on, the transcript shows where, and the note says when the pause began and ended.", "Når du stopper og fortsetter, viser transkripsjonen hvor, og notatet sier når pausen begynte og sluttet.")),
  ])}
</section>
<section class="more">
  <h2>{t("What you can change", "Hva du kan endre")}</h2>
  {facts([
    (t("Who writes the notes", "Hvem som skriver notatene"), t("Choose in Settings: this computer, Claude, OpenAI or similar, or a command of your own. Point it at Ollama, LM Studio, or llama-server on this computer, and you can use any model without anything leaving it.", "Velg i Innstillinger: denne datamaskinen, Claude, OpenAI eller lignende, eller en egen kommando. Pek den mot Ollama, LM Studio eller llama-server på maskinen din, så kan du bruke hvilken modell du vil uten at noe forlater den.")),
    (t("What a service is given", "Hva en tjeneste får"), t("The title, the date, the people, your notes, and the transcript of that one meeting. Never the sound, and never a line you took out with ×.", "Tittelen, datoen, personene, notatene dine og transkripsjonen fra det ene møtet. Aldri lyden, og aldri en linje du tok ut med ×.")),
    (t("Write the notes again", "Skriv notatene på nytt"), t("It's under <b>Actions</b> on a saved meeting, for when you've renamed a speaker, say. Tasks you've ticked stay ticked.", "Det ligger under <b>Handlinger</b> på et lagret møte, for eksempel når du har gitt en stemme nytt navn. Oppgaver du har krysset av, blir stående avkrysset.")),
    (t("Ask your assistant", "Spør assistenten din"), t("It can write a fuller summary, to a template of your own. ", "Den kan skrive et fyldigere sammendrag, etter en mal du har laget selv. ") + a(url(lang, "assistant"), t("How that works", "Slik fungerer det")) + "."),
  ])}
</section>
<section class="entry">
  <div class="entry-text">
    <h2>{t("Ideas welcome", "Ideer er velkomne")}</h2>
    <p>{t("Do your notes keep missing something? Tell us on GitHub, with a made-up example rather than a real meeting.", "Er det noe notatene dine alltid mangler? Si fra på GitHub, med et oppdiktet eksempel i stedet for et ekte møte.")}</p>
    <p class="get"><a class="button" href="{idea}">{t("Share an idea", "Del en idé")}</a></p>
  </div>
</section>""" + closing(lang)
    return body


def guide(lang):
    t = (lambda en, no: en if lang == "en" else no)

    def part(name, title, shot, alt, items):
        does = "".join(f"<div><h3>{h}</h3><p>{p}</p></div>" for h, p in items)
        return (f'<li id="{name}"><h2>{title}</h2>'
                f'<div class="guide-does">{does}</div>'
                f'<figure class="shot"><a href="/img/guide/{shot}.webp"><img src="/img/guide/{shot}.webp" alt="{alt}" width="1620" height="1140" loading="lazy"></a></figure></li>')

    parts = [
        (t("before", "for"), t("Before: write what you want to get through", "Før: skriv det dere skal gjennom"), "before",
         t("A meeting called Pricing page with Kari and Lina, four things to get through, and a Start button", "Et møte som heter Pricing page, med Kari og Lina, fire punkter og en Start-knapp"), [
            (t("Make a list", "Lag en liste"), t("Press <b>New meeting</b> and type the title, then your items. <kbd>Ctrl</kbd> <kbd>Enter</kbd> puts a box in front of a line.", "Trykk <b>New meeting</b>, og skriv tittelen og punktene. <kbd>Ctrl</kbd> <kbd>Enter</kbd> setter en boks foran linjen.")),
            (t("Add who's coming", "Legg til hvem som kommer"), t("Type their names with commas between, or start from your calendar, and they're there. If you're all around one table, turn on <b>Everyone is in the room</b>.", "Skriv navnene med komma mellom, eller start fra kalenderen, så står de der. Sitter dere rundt samme bord, slår du på <b>Everyone is in the room</b>.")),
            (t("Carry on from last time", "Fortsett fra sist"), t("On the home screen, press <b>+</b> beside the last meeting first. What was left open comes with you.", "Trykk <b>+</b> ved det forrige møtet på startsiden først. Det som sto åpent, blir med.")),
            (t("Say so, then start", "Si fra, og start"), t("Tell everyone you're taking notes, and press <b>Start</b>. Elg doesn't listen before that.", "Si til alle at du tar notater, og trykk <b>Start</b>. Elg lytter ikke før det.")),
        ]),
        (t("during", "under"), t("During: talk, and glance at the list", "Under: snakk, og kast et blikk på listen"), "during",
         t("The same meeting under way: Kari and Lina have each brought up an item, and the item being talked about is lit", "Det samme møtet i gang: Kari og Lina har tatt opp hvert sitt punkt, og punktet det snakkes om, lyser"), [
            (t("See what you've covered", "Se hva dere har vært innom"), t("When an item comes up, Elg notes who and when beside it. It can miss one.", "Når et punkt kommer opp, skriver Elg hvem og når ved siden av. Den kan gå glipp av et.")),
            (t("Name a new voice", "Sett navn på en ny stemme"), t("Click <b>Who's this?</b> and choose the name. Elg knows them the next time.", "Klikk <b>Who's this?</b> og velg navnet. Neste gang kjenner Elg stemmen igjen.")),
            (t("Find what you agreed before", "Finn det dere ble enige om sist"), t("<b>Look up</b> searches your notes while the others wait, and <kbd>Enter</kbd> puts the line into this meeting.", "<b>Look up</b> søker i notatene dine mens de andre venter. <kbd>Enter</kbd> setter linjen inn i dette møtet.")),
            (t("Sum up before you hang up", "Oppsummer før dere legger på"), t("<b>Summary</b> lists the decisions, action items, and open questions so far. Read them out while everyone is still there.", "<b>Summary</b> viser beslutninger, oppgaver og åpne spørsmål så langt. Les dem høyt mens alle ennå er der.")),
        ]),
        (t("after", "etter"), t("Afterwards: read it while you remember it", "Etterpå: les det mens du husker det"), "after",
         t("The notes from the meeting: two decisions, and an action item each for Lina and Me", "Notatene fra møtet: to beslutninger, og en oppgave hver til Lina og Me"), [
            (t("Press Stop", "Trykk Stop"), t("The notes are ready in about a minute after a short meeting, and in a few minutes after a long one.", "Notatene er klare rundt et minutt etter et kort møte, og noen minutter etter et langt.")),
            (t("Check them", "Sjekk dem"), t("Elg can get things wrong. <b>Transcript</b> shows what was actually said, and by whom.", "Elg kan ta feil. <b>Transcript</b> viser hva som faktisk ble sagt, og av hvem.")),
            (t("Correct a name once", "Rett et navn én gang"), t("Choose <b>Correct a word</b> under <b>Actions</b>. It's corrected throughout the meeting, and Elg gets it right the next time.", "Velg <b>Correct a word</b> under <b>Actions</b>. Det rettes i hele møtet, og neste gang får Elg det til.")),
            (t("Use them anywhere", "Bruk dem hvor du vil"), t("The notes are an ordinary file in your own folder. Open them in Obsidian, or paste them into an email.", "Notatene er en vanlig fil i din egen mappe. Åpne dem i Obsidian, eller lim dem inn i en e-post.")),
        ]),
        (t("later", "senere"), t("Later: find what you agreed", "Senere: finn det dere ble enige om"), "later",
         t("The home screen: what is still to do, the people you meet, and the earlier meetings", "Startsiden: det som gjenstår, personene du møter, og de tidligere møtene"), [
            (t("See what's still to do", "Se hva som gjenstår"), t("Open action items from every meeting are gathered on the home screen, with yours at the top.", "Åpne oppgaver fra alle møtene er samlet på startsiden, med dine øverst.")),
            (t("Search for a word or a name", "Søk etter et ord eller et navn"), t("<b>Search</b> finds the meeting even if it was only said, and never written down.", "<b>Search</b> finner møtet også når det bare ble sagt, og aldri skrevet ned.")),
            (t("Meet again", "Møtes igjen"), t("<b>Follow-up</b> starts the next meeting with the same people and what was left open.", "<b>Follow-up</b> starter neste møte med de samme personene og det som sto åpent.")),
            (t("Keep the good answers", "Ta vare på de gode svarene"), t('Do people ask you the same things every week? Keep your answers in <a href="/answers/">questions and answers</a>.', 'Får du de samme spørsmålene hver uke? Ta vare på svarene i <a href="/no/svar/">spørsmål og svar</a>.')),
        ]),
    ]
    today = release()["version"]
    ahead = since("0.5.0", "", t(f" This guide is for the next version: in {today} you can't correct a word yet, and the home screen doesn't show what's still to do.",
                                 f" Veiledningen gjelder neste versjon: i {today} kan du ikke rette et ord ennå, og startsiden viser ikke hva som gjenstår."))
    body = page_head(t("How to use Elg", "Slik bruker du Elg"),
                     t("One meeting, from the list you write beforehand to the answer you need three weeks later.", "Ett møte, fra listen du skriver på forhånd til svaret du trenger tre uker senere."),
                     "guide", t("Elg showing a fox and a hedgehog a page in a big book", "Elgen viser en rev og et pinnsvin en side i en stor bok")) + f"""
<p class="guide-note">{t('New here? <a href="/download/">Download Elg</a> and open it. It asks where your notes should live and what you speak in meetings, and you can hold the first one before the download has finished.', 'Ny her? <a href="/no/last-ned/">Last ned Elg</a> og åpne den. Den spør hvor notatene skal ligge og hva dere snakker i møtene, og du kan holde det første før nedlastingen er ferdig.')}{ahead}</p>
<ol class="guide">{"".join(part(*p) for p in parts)}</ol>
<p class="fine guide-note">{t("The meeting is made up, and the pictures are from Linux. On Mac and Windows the buttons are along the top. On a Mac, use <kbd>⌘</kbd> instead of <kbd>Ctrl</kbd>.", "Møtet er oppdiktet, og bildene er fra Linux. Knappene står her med de engelske navnene, som på bildene. På Mac og Windows ligger knappene øverst. På Mac bruker du <kbd>⌘</kbd> i stedet for <kbd>Ctrl</kbd>. På Linux kan Elg også vises på norsk.")}</p>
<section class="more wide" id="{t("shortcuts", "hurtigtaster")}">
  <h2>{t("Shortcuts", "Hurtigtaster")}</h2>
  {table([t("What", "Hva"), "Linux, Windows", "Mac"], [
    [t("New meeting", "Nytt møte"), "Ctrl N", "⌘ N"],
    [t("Tick or untick the line", "Kryss av eller fjern krysset"), "Ctrl Enter", "⌘ Return"],
    [t("Show the transcript", "Vis transkripsjonen"), "Ctrl T", "⌘ T"],
    [t("Summary so far", "Sammendrag så langt"), "Ctrl M", "⌘ M"],
    [t("Look up in your notes", "Slå opp i notatene dine"), "Ctrl Shift Space", "⌘ Shift Space"],
    *since("0.5.0", [[t("Add what was said", "Legg til det som ble sagt"), "Ctrl Shift Enter", "⌘ Shift Return"]], []),
    [t("Start from an existing note", "Start fra et notat du har"), "Ctrl L", "⌘ L"],
    [t("Start and stop", "Start og stopp"), "Ctrl Shift S", "⌘ Shift S"],
    [t("Undo a stop", "Angre stoppen"), "Ctrl Z", "⌘ Z"],
    [t("Move a list item in or out", "Rykk et listepunkt inn eller ut"), "Tab, Shift Tab", "Tab, Shift Tab"],
    [t("Find the answer to what was just asked", "Finn svaret på det som nettopp ble spurt om"), "Ctrl Shift A", "⌘ Shift A"],
    [t("Show all commands", "Vis alle kommandoer"), "Ctrl Shift P", "⌘ Shift P"],
  ])}
  <p class="fine table-note">{t("You can find any command by typing: open <b>Show all commands</b> and write what you want to do. To set your own shortcuts, choose <b>Change the shortcuts</b> there, which opens a file for you to write them in.", "Du finner alle kommandoer ved å skrive: åpne <b>Show all commands</b> og skriv det du vil gjøre. Vil du ha egne hurtigtaster, velger du <b>Change the shortcuts</b> der. Da åpnes en fil der du skriver dem.")}</p>
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("If the computer crashes", "Hvis maskinen krasjer"), t("Open Elg again, and the meeting is there. Every keystroke is saved as you type.", "Åpne Elg igjen, så er møtet der. Hvert tastetrykk lagres mens du skriver.")),
    (t("To make Elg forget", "Hvis Elg skal glemme noe"), t("Every voice and every word you have corrected has a <b>Forget</b> button in Settings, under <b>What Elg remembers</b>.", "Hver stemme og hvert ord du har rettet, har en <b>Forget</b>-knapp i Settings, under <b>What Elg remembers</b>.")),
    (t("Your own keys", "Dine egne taster"), t("Settings has the keys of VS Code, Vim, and Emacs, under <b>Keys in the notes</b>.", "I Settings finner du tastene fra VS Code, Vim og Emacs, under <b>Keys in the notes</b>.")),
    (t("Elg in Norwegian", "Elg på norsk"), t("On Linux, choose Norsk bokmål in Settings, under <b>Elg's language</b>. Mac and Windows will follow.", "På Linux velger du Norsk bokmål i Settings, under <b>Elg's language</b>. Mac og Windows kommer etter.")),
    (t("Every setting", "Alle innstillinger"), t('The <a href="https://github.com/mmichelli/elg/blob/main/docs/guide.md">detailed guide</a> on GitHub covers the rest: calendars, cloud services and files.', 'Den <a href="https://github.com/mmichelli/elg/blob/main/docs/guide.md">detaljerte veiledningen</a> på GitHub (på engelsk) har resten: kalendere, skytjenester og filer.')),
  ])}
</section>""" + closing(lang)
    return body


PAGES = {"home": home, "agenda": agenda, "languages": languages, "notes": notes, "private": private, "download": download, "answers": answers,
         "uses": uses, "assistant": assistant, "guide": guide, "summaries": summaries, "faq": faq, "credits": credits, "terms": terms, "ethics": ethics}

def forward(lang, page, to):
    path = os.path.join(ROOT, SLUG[lang][page], "index.html")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(f'<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0; url={url(lang, to)}"><link rel="canonical" href="{SITE}{url(lang, to)}"><title>Elg</title><a href="{url(lang, to)}">Elg</a>\n')


if __name__ == "__main__":
    if "--newest" in sys.argv:
        ask_for_newest()
    for lang in ("en", "no"):
        forward(lang, "why", "home")
        forward(lang, "how", "guide")
        for page, make in PAGES.items():
            path = os.path.join(ROOT, SLUG[lang][page], "index.html")
            os.makedirs(os.path.dirname(path), exist_ok=True)
            open(path, "w").write(shell(lang, page, make(lang)))
            print("wrote", os.path.relpath(path, ROOT))
    pages = "".join(f"  <url><loc>{SITE}{url(lang, page)}</loc></url>\n" for lang in ("en", "no") for page in PAGES)
    open(os.path.join(ROOT, "sitemap.xml"), "w").write(f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{pages}</urlset>\n')
    # Instructions for an assistant that installs and looks after Elg.
    shutil.copy(os.path.join(HERE, "llms.txt"), os.path.join(ROOT, "llms.txt"))
    open(os.path.join(ROOT, "robots.txt"), "w").write(f"User-agent: *\nAllow: /\nSitemap: {SITE}/sitemap.xml\n")
