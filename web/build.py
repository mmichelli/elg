#!/usr/bin/env python3
"""Builds the website (site/) in English and Norwegian.

    python3 web/build.py

Every page is written twice, once per language, from the same pieces, so the
two never drift apart.  Edit here, not in site/*.html.
"""
import os
import shutil

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site")
V = "26"  # bump when style.css or demo.js changes, so browsers fetch them again
REL = "https://github.com/mmichelli/elg/releases/latest/download/"

SLUG = {
    "en": {"home": "", "agenda": "agenda/", "languages": "languages/", "notes": "notes/", "private": "private/", "download": "download/",
           "uses": "use-cases/", "how": "how-it-works/", "why": "why/", "faq": "faq/", "credits": "credits/", "terms": "terms/", "ethics": "ethics/", "assistant": "assistant/", "answers": "answers/", "guide": "guide/", "summaries": "summaries/"},
    "no": {"summaries": "no/sammendrag/", "home": "no/", "agenda": "no/agenda/", "languages": "no/sprak/", "notes": "no/notater/", "private": "no/personvern/", "download": "no/last-ned/",
           "uses": "no/bruk/", "how": "no/slik-virker-det/", "why": "no/hvorfor/", "faq": "no/sporsmal/", "credits": "no/takk/", "terms": "no/vilkar/", "ethics": "no/etikk/", "assistant": "no/assistent/", "answers": "no/svar/", "guide": "no/veiledning/"},
}
NAV = {"en": [("uses", "Use cases"), ("guide", "Guide"), ("assistant", "MCP"), ("private", "Privacy"), ("faq", "Questions")],
       "no": [("uses", "Bruk"), ("guide", "Veiledning"), ("assistant", "MCP"), ("private", "Personvern"), ("faq", "Spørsmål")]}
JOBS = {"en": [("agenda", "Get through the agenda"), ("languages", "Meetings in two languages"), ("notes", "Notes beside your own"), ("private", "No bot in the call"), ("answers", "Have the answer ready"), ("assistant", "Ask Claude about your meetings")],
        "no": [("agenda", "Rekk gjennom agendaen"), ("languages", "Møt på to språk"), ("notes", "Notater med notatene dine"), ("private", "Ingen robot i møtet"), ("answers", "Ha svaret klart"), ("assistant", "Spør Claude om møtene")]}
CHECK = '<svg viewBox="0 0 16 16"><path d="M3 8.5l3.2 3.2L13 5"/></svg>'


# What search results, browser tabs and shared links say: title, description,
# and the headline on the share picture.  The title starts with what the
# visitor is looking for.
META = {
    "en": {
        "home": ("Elg: the meeting notepad that keeps your place in the agenda", "A free meeting notepad for Mac, Windows and Linux. Bring your agenda, and Elg notes beside each item when you reached it and who was speaking. It works in English, Norwegian or both, on your own computer.", "Talk through your agenda. Elg keeps your place."),
        "agenda": ("A meeting agenda that shows where you are | Elg", "Write the agenda as a checklist and talk as you normally would. As the conversation reaches each item, Elg notes the time and who was speaking, and leaves the ticking to you. Free, and it runs on your own computer.", "The agenda that keeps up with you"),
        "languages": ("Meeting transcripts in Norwegian and English | Elg", "When a meeting moves between Norwegian and English, Elg writes each line in the language it was spoken in. Norwegian is transcribed with the National Library's speech model.", "Norwegian, English, or both at once"),
        "notes": ("Meeting notes straight into Obsidian | Elg", "Every meeting becomes a plain Markdown note in your Obsidian vault. The people are linked, and the time beside each agenda item takes you to the line where it came up.", "Your meetings, already in Obsidian"),
        "private": ("Meeting notes without a bot in the call | Elg", "Elg does its listening on your own laptop. No bot joins the call, the audio is not kept, and nothing is sent anywhere unless you switch on a cloud service yourself.", "No bot in the call. Nothing in the cloud."),
        "assistant": ("Ask Claude about your meetings with MCP | Elg", "Elg comes with an MCP server. Connect Claude, or a model on your own computer, and you can ask what was decided, find a meeting or start the next one.", "Ask your assistant what was decided"),
        "answers": ("Answers that appear when someone asks | Elg", "Keep the questions people ask you in a folder, with their answers. When one comes up in a meeting, Elg puts the answer in front of you.", "The answer, while they're still asking"),
        "uses": ("Use cases: team meetings, client calls, boards | Elg", "What brings people to Elg and the meetings they use it for: weekly team meetings, one-to-ones, client calls, board meetings and interviews, along with the places where it is the wrong tool.", "Where people use Elg"),
        "how": ("How Elg works: before, during, and after a meeting", "Start from your calendar, talk while Elg writes the transcript and keeps track of where you are in the agenda, and find the notes in your vault afterwards. A meeting with Elg, step by step.", "How a meeting goes with Elg"),
        "guide": ("How to use Elg: a guide with screenshots", "How to set up Elg, run a meeting from a checklist, read the notes afterwards and find them again, step by step, with pictures of the app and every shortcut.", "How to use Elg, step by step"),
        "download": ("Download Elg for Mac, Windows, and Linux", "Free, open source and with no account to create. Download Elg for Apple silicon Macs, Windows or Linux, and find out what it needs and how to get started.", "Download Elg. It's free."),
        "faq": ("Questions about Elg: Teams, Zoom, audio, and privacy", "Does it work with Teams, Zoom and Google Meet? Is the audio saved? Can I use it at work? Short answers to the things people ask first about Elg.", "Questions people ask about Elg"),
        "ethics": ("Taking meeting notes fairly: consent and the law | Elg", "Ask first, stop when it isn't appropriate, and share nothing without consent. Practical advice on using a meeting note-taker, with what the law says in Norway, the EU and the US.", "Taking notes fairly"),
        "credits": ("Credits: the models and libraries behind Elg", "The speech models, language models, libraries and datasets Elg is built on, who made them, and the licence each one comes with.", "Credits"),
        "summaries": ("How Elg sums up a meeting, and how to change it | Elg", "While a meeting is under way, Elg quotes it, and once it is saved, Elg writes the notes on your own computer. Here is how each step works, what you can change and where to send ideas.", "How Elg sums up a meeting"),
        "terms": ("Terms of use | Elg", "Elg's terms in plain English: the MIT licence, the absence of any warranty, the models' licences, your data, and telling people that you are taking notes.", "Terms of use"),
    },
    "no": {
        "home": ("Elg: møteblokken som følger med i agendaen", "En gratis møteblokk for Mac, Windows og Linux. Ta med agendaen, så noterer Elg hvem som snakket og når dere kom til hvert punkt. Norsk, engelsk eller begge, på din egen maskin.", "Snakk dere gjennom agendaen. Elg følger med."),
        "agenda": ("En møteagenda som viser hvor dere er | Elg", "Skriv agendaen som en sjekkliste og snakk som vanlig. Elg skriver ved hvert punkt hvem som snakket og når dere kom til det. Du krysser av selv. Gratis, på din egen maskin.", "Agendaen som henger med"),
        "languages": ("Transkribering av møter på norsk og engelsk | Elg", "Når møtet veksler mellom norsk og engelsk, skriver Elg hver linje på språket den ble sagt på. Norsk bruker Nasjonalbibliotekets talemodell.", "Norsk, engelsk eller begge deler"),
        "notes": ("Møtenotater rett i Obsidian | Elg", "Hvert møte blir et vanlig Markdown-notat i Obsidian-hvelvet ditt, med personene lenket. Tidspunktet ved hvert punkt peker til linjen der det kom opp.", "Møtene dine, allerede i Obsidian"),
        "private": ("Møtenotater uten robot i møtet | Elg", "Elg lytter på din egen maskin. Ingen robot blir med i møtet, lyden lagres ikke, og ingenting sendes noe sted med mindre du selv slår på en skytjeneste.", "Ingen robot i møtet. Ingenting i skyen."),
        "assistant": ("Spør Claude om møtene dine, med MCP | Elg", "Elg har en egen MCP-server. Koble til Claude eller en lokal modell, og spør hva dere bestemte, finn et møte eller start det neste.", "Spør assistenten hva dere bestemte"),
        "answers": ("Svar som dukker opp når noen spør | Elg", "Samle spørsmålene du får i en mappe, sammen med svarene. Når ett av dem kommer opp i et møte, viser Elg deg svaret.", "Svaret, mens de ennå spør"),
        "uses": ("Bruk: teammøter, kundemøter og styremøter | Elg", "Hva som får folk til å prøve Elg, og møtene de bruker den i: teammøter, medarbeidersamtaler, kundemøter, styremøter og intervjuer. Og når den ikke passer.", "Hvor folk bruker Elg"),
        "how": ("Slik virker Elg: før, under og etter møtet", "Start fra kalenderen, snakk mens Elg skriver transkripsjonen og noterer hvor dere er i agendaen, og finn notatene i hvelvet etterpå. Et møte med Elg, steg for steg.", "Slik går et møte med Elg"),
        "guide": ("Slik bruker du Elg: veiledning med skjermbilder", "Sett opp Elg, kjør et møte med sjekkliste, les notatene etterpå og finn dem igjen. Steg for steg, med bilder av appen og alle hurtigtastene.", "Slik bruker du Elg, steg for steg"),
        "download": ("Last ned Elg for Mac, Windows og Linux", "Gratis og åpen kildekode, uten konto. Last ned Elg for Mac med Apple silicon, Windows eller Linux, og se hva den trenger og hvordan du kommer i gang.", "Last ned Elg. Den er gratis."),
        "faq": ("Spørsmål om Elg: Teams, Zoom, lyd og personvern", "Virker den med Teams, Zoom og Google Meet? Lagres lyden? Kan jeg bruke den på jobben? Korte svar på det folk spør om først.", "Det folk spør om Elg"),
        "ethics": ("Møtenotater på en ryddig måte: samtykke og lov | Elg", "Spør først, stopp når det ikke passer, og ikke del uten samtykke. Praktiske råd om å bruke et notatverktøy i møter, med reglene i Norge, EU og USA.", "Ta notater på en ryddig måte"),
        "credits": ("Takk til: modellene og bibliotekene bak Elg", "Talemodellene, språkmodellene, bibliotekene og datasettene Elg er bygget på, hvem som laget dem, og hvilken lisens hver av dem har.", "Takk til"),
        "summaries": ("Slik oppsummerer Elg et møte, og slik endrer du det | Elg", "Elg siterer møtet mens det pågår og skriver notatene på din egen maskin når det er lagret. Se hvordan hvert steg virker, hva du kan endre og hvor du sender idéer.", "Slik oppsummerer Elg et møte"),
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
<link rel="preload" href="/fonts/space-grotesk-700.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/style.css?v={V}">
</head>
<body>

<header class="bar">
  <a class="brand" href="{url(lang, 'home')}"><img src="/img/elg-mark.svg?v=3" alt="" width="40" height="40"><span>Elg</span></a>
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
  <div class="footer-cols">
    <div><p class="footer-h">{t("What Elg is for", "Hva Elg er til")}</p>{"".join(f'<a href="{url(lang, p)}">{n}</a>' for p, n in JOBS[lang])}</div>
    <div><p class="footer-h">Elg</p>{"".join(f'<a href="{url(lang, p)}">{n}</a>' for p, n in NAV[lang])}<a href="{url(lang, 'how')}">{t("How it works", "Slik virker det")}</a><a href="{url(lang, 'summaries')}">{t("Summaries", "Sammendrag")}</a><a href="{url(lang, 'download')}">{t("Download", "Last ned")}</a></div>
    <div><p class="footer-h">{t("Fine print", "Det med liten skrift")}</p><a href="{url(lang, 'credits')}">{t("Credits", "Takk til")}</a><a href="{url(lang, 'ethics')}">{t("Taking notes fairly", "Ta notater ryddig")}</a><a href="{url(lang, 'terms')}">{t("Terms", "Vilkår")}</a><a href="https://github.com/mmichelli/elg">{t("Source", "Kildekode")}</a></div>
  </div>
  <p class="fine">{t("Elg is free and open source under the MIT licence. This site sets no cookies and runs no analytics.", "Elg er gratis og åpen kildekode, med MIT-lisens. Dette nettstedet setter ingen informasjonskapsler og har ingen sporing.")}</p>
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
    <p class="fine">{t('A short pricing meeting, played back. Each 💬 is what Elg actually wrote, misses included, and the ticking is left to you.', 'Et kort prismøte, spilt av. 💬 er det Elg skrev, bommene også. Boksene krysser du av selv.')} <a href="https://github.com/mmichelli/elg/tree/main/site/demo">{t('How we made this', 'Slik laget vi dette')}</a></p>
    <button class="replay" id="replay" type="button">{t('Replay', 'Spill av igjen')}</button>
  </div>
</section>"""


def mini(lang):
    t = (lambda en, no: en if lang == "en" else no)
    rows = [(t("Who covers support in July", "Hvem tar support i juli"), "Kari 04:12"),
            (t("New office chairs", "Nye kontorstoler"), "Ola 09:40"),
            (t("Summer party date", "Dato for sommerfesten"), None)]
    li = "".join(f'<li class="noted"><span class="box"></span>{a}<span class="when">💬 {w}</span></li>' if w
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
    <figcaption class="fine">{t("An example: the exact wording depends on which assistant you use.", "Et eksempel. Ordene avhenger av assistenten du bruker.")}</figcaption>
  </figure>"""


def answer_panel(lang):
    """A question is asked on the call, and the answer comes up."""
    t = (lambda en, no: en if lang == "en" else no)
    return f"""<figure class="panel answer" role="img" aria-label="{t('Kari asks whether they could run it themselves, and Elg brings up the answer from the Q&amp;A folder', 'Kari spør om de kan kjøre det selv, og svaret fra spørsmålsmappen dukker opp i Elg')}">
    <ul class="heard">
      <li><b>Sam</b><span>{t("The price looks fine to us.", "Prisen ser grei ut for oss.")}</span></li>
      <li><b>Kari</b><span>{t("Could we run it on our own servers, though?", "Men kan vi kjøre det på våre egne servere?")}</span></li>
    </ul>
    <div class="came-up">
      <p class="q">{t("Can we host it ourselves?", "Kan vi drifte det selv?")}</p>
      <p>{t("Yes, from the Team plan and up. Setting it up takes about a day, and we help with the first one.", "Ja, fra Team-planen og oppover. Det tar omtrent en dag å sette opp, og vi hjelper til første gang.")}</p>
      <p class="do"><span>{t("Open", "Åpne")}</span><span>{t("Link", "Lenke")}</span><span>×</span></p>
    </div>
  </figure>"""


def qa_file(lang):
    """One question and its answer, as a file in the vault."""
    t = (lambda en, no: en if lang == "en" else no)
    return f"""<figure class="panel qa-file" role="img" aria-label="{t('A file in the Q&amp;A folder, with the question in three wordings and the answer below', 'En fil i spørsmålsmappen, med spørsmålet på tre måter og svaret under')}">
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
        (t("Do you support single sign-on?", "Støtter dere felles pålogging?"), t("Nobody answered. Write the answer, or add it as an open question.", "Ingen svarte. Skriv svaret, eller legg det til som et åpent spørsmål."), t("Answer", "Svar")),
        (t("Can we host it ourselves?", "Kan vi drifte det selv?"), t("Already in your Q&amp;A.", "Ligger allerede i mappen."), t("Open", "Åpne")),
    ]
    lis = "".join(f"<li><div><b>{q}</b><p>{p}</p></div><span class=\"do-one\">{b}</span></li>" for q, p, b in rows)
    return f"""<figure class="panel after">
    <p class="panel-title">{t("Questions from this meeting", "Spørsmål fra dette møtet")}</p>
    <ul>{lis}</ul>
  </figure>"""


def platforms(lang):
    t = (lambda en, no: en if lang == "en" else no)
    return f"""<ul class="platforms">
    <li data-os="mac"><a class="button" href="{REL}Elg.dmg">Mac</a><span class="fine">{t("macOS 14.6 or later, Apple silicon. Drag Elg to Applications.", "macOS 14.6 eller nyere, Apple silicon. Dra Elg til Programmer.")}</span></li>
    <li data-os="windows"><a class="button" href="{REL}Elg-Setup.exe">Windows</a><span class="fine">{t("Installs for your account only, with no administrator rights needed.", "Installeres bare for deg, uten administrator.")}</span></li>
    <li data-os="linux"><a class="button" href="{REL}elg-linux-x86_64.tar.gz">Linux</a><span class="fine">{t("x86-64. Unpack it and run <code>install.sh</code>. It needs GTK 4 and libadwaita, and takes on your desktop theme.", "x86-64. Pakk ut og kjør <code>install.sh</code>. Trenger GTK 4 og libadwaita, og følger temaet ditt.")}</span></li>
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


def more(lang, page, label):
    return f'<p class="more-link"><a href="{url(lang, page)}">{label}</a></p>'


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
    <p class="get"><a class="button" id="get" href="{url(lang, 'download')}">{t("Download Elg", "Last ned Elg")}</a><a href="{url(lang, 'download')}">{t("Mac, Windows and Linux", "Mac, Windows og Linux")}</a></p>
    <ul class="promise">
      <li><strong>{t("Free.", "Gratis.")}</strong> {t("No account, no subscription.", "Ingen konto, intet abonnement.")}</li>
      <li><strong>{t("On your computer.", "På din maskin.")}</strong> {t("Meetings never leave it unless you say so.", "Møtene forlater den aldri uten at du sier det.")}</li>
      <li><strong>{t("Open source.", "Åpen kildekode.")}</strong> {t("Anyone can check what it does.", "Hvem som helst kan sjekke hva den gjør.")}</li>
    </ul>
  </div>
</section>"""


# ---- The pages. ------------------------------------------------------------

def home(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = f"""<section class="hero">
  <div class="hero-text">
    <div class="hero-copy">
    <h1>{t("Talk through your agenda. Elg keeps your&nbsp;place.", "Snakk dere gjennom agendaen. Elg følger&nbsp;med.")}</h1>
      <p class="lede">{t("Write down what you need to get through. Elg listens with you, and beside each item it notes when you reached it and who was speaking. The ticking is left to you.", "Skriv ned det dere skal gjennom. Elg lytter med og skriver ved hvert punkt hvem som snakket og når dere kom til det. Du krysser av selv.")}</p>
      <p class="get"><a class="button get-here" href="{url(lang, 'download')}">{t("Download Elg", "Last ned Elg")}</a><span class="fine">{t("Free, and it runs on your own computer.", "Gratis. Kjører på din egen maskin.")}</span></p>
    </div>
    {scene("cabin", t('Elg the moose at a desk with a paper agenda and a pen, on a video call with a fox, a hare, and an owl', 'Elgen ved et skrivebord med en papiragenda og en penn, i en videosamtale med en rev, en hare og en ugle'), eager=True)}
  </div>
</section>

<section class="watch">
  <p class="watch-quote">{t("“I've got five things to get through in half an hour.”", "«Vi har fem ting å rekke på en halvtime.»")}</p>
  <div class="stage">{replay(lang)}</div>
  {more(lang, 'agenda', t('How the agenda works', 'Slik virker agendaen'))}
</section>

<section class="entry navy">
  <div class="entry-text">
    {pose("languages", "")}
    <h2>{t("Half the meeting is in Norwegian.", "Halve møtet er på engelsk.")}</h2>
    <p>{t('So is the transcript. Each line is written in the language it was spoken in, and a stray "ok" won\'t throw it.', 'Det blir transkripsjonen også. Hver linje skrives på språket den ble sagt på, og et kjapt «ok» bringer den ikke ut av kurs.')}</p>
    {more(lang, 'languages', t('Languages and voices', 'Språk og stemmer'))}
  </div>
  {lang_panel(lang)}
</section>

<section class="entry flip">
  <div class="entry-text">
    {pose("notes", "")}
    <h2>{t("I want my meeting notes with the rest of my notes.", "Jeg vil ha notatene der resten av notatene mine er.")}</h2>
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
    <p>{t("Ask Claude. Elg comes with an MCP server, so the assistant you already use can look things up in your meetings. A model running on your own computer will do as well.", "Spør Claude. Elg har en egen MCP-server, så assistenten du allerede bruker kan slå opp i møtene dine. En modell på din egen maskin virker også.")}</p>
    {more(lang, 'assistant', t('Connect it over MCP', 'Koble til med MCP'))}
  </div>
  {chat_panel(lang)}
</section>

<section class="entry flip">
  <div class="entry-text">
    <h2>{t("They always ask me that, and I never have the answer to hand.", "De spør alltid om det, og jeg har aldri svaret for hånden.")}</h2>
    <p>{t("Keep your questions and answers in a folder. When someone asks one of them in a meeting, a single quiet line shows you how the answer begins.", "Samle spørsmål og svar i en mappe. Når noen stiller ett av dem i et møte, viser én stille linje deg starten på svaret.")}</p>
    {more(lang, 'answers', t('How the answers work', 'Slik virker svarene'))}
  </div>
  {answer_panel(lang)}
</section>

<section class="more wide">
  <h2>{t("Made for the meetings you already have", "Laget for møtene du allerede har")}</h2>
  {cards([
    (t("The weekly team meeting", "Det ukentlige teammøtet"), t("The same agenda every week, with last week's decisions and action items already in your notes.", "Samme agenda hver uke, med forrige ukes beslutninger og oppgaver allerede i notatene.")),
    (t("Client calls", "Kundemøter"), t("No bot joins the client's call, and you leave knowing who promised what.", "Ingen robot blir med i kundens møte, og du går derfra med hvem som lovet hva.")),
    (t("Board meetings", "Styremøter"), t("Each item shows who was speaking and when you reached it, which gives you a head start on the minutes.", "Ved hver sak står det hvem som snakket og når dere kom til den. En start på protokollen.")),
    (t("Around one table", "Rundt ett bord"), t("Everyone is in one room, with a single laptop in the middle of the table. Elg tells the voices apart.", "Alle i samme rom, én maskin midt på bordet. Elg skiller stemmene fra hverandre.")),
  ], "cards four")}
  {more(lang, 'uses', t('All use cases', 'Alle bruksområder'))}
</section>
""" + closing(lang)
    return body


def agenda(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("The agenda that keeps up with you", "Agendaen som henger med"),
                     t("Write the agenda as a checklist and talk as you normally would. As the conversation reaches each item, Elg notes beside it the time and who was speaking.",
                       "Skriv agendaen som en sjekkliste. Snakk som dere pleier. Elg skriver ved hvert punkt når dere kom til det, og hvem som snakket."), "agenda", t("Elg with a pen at a big paper agenda while a hedgehog holds a spare pen", "Elgen med en penn ved en stor papiragenda mens et pinnsvin holder en ekstra penn")) + job(t("When I've got five things to cover in half an hour, I want to see how far we've got and what's still ahead, so the last item doesn't get two rushed minutes.", "Når vi har fem ting å rekke på en halvtime, vil jeg se hvor langt vi har kommet og hva som står igjen, så det siste punktet ikke får to stressede minutter.")) + f"""
<section class="wide-demo stage">{replay(lang)}</section>
<section class="steps">
  <h2>{t("How a meeting runs", "Slik går det for seg")}</h2>
  <ol>
    <li><h3>{t("Before the call", "Før møtet")}</h3><p>{t("Type the agenda, one item to a line. If you start from your calendar, the title and the people are filled in for you.", "Skriv agendaen, ett punkt per linje. Starter du fra kalenderen, er tittel og deltakere fylt ut.")}</p></li>
    <li><h3>{t("While you talk", "Mens dere snakker")}</h3><p>{t("When the conversation reaches an item, Elg writes beside it who was speaking and when, like this: <code>💬 Lena 00:34</code>. You tick the box once it's done.", "Når dere kommer til et punkt, skriver Elg ved siden av hvem som snakket og når, slik: <code>💬 Lena 00:34</code>. Du krysser av når det er ferdig.")}</p></li>
    <li><h3>{t("Afterwards", "Etterpå")}</h3><p>{t("In the saved note, the time beside an item takes you to that moment in the transcript.", "I det lagrede notatet tar tidspunktet ved et punkt deg til det øyeblikket i transkripsjonen.")}</p></li>
  </ol>
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("You do the ticking", "Du krysser av"), t("Elg never ticks a box. Click it, or press Ctrl+Enter (⌘Return on a Mac) on the line.", "Elg krysser aldri av en boks. Klikk på den, eller trykk Ctrl+Enter (⌘Retur på Mac) på linjen.")),
    (t("It misses a few", "Den får ikke med seg alt"), t("Tested on real conversations, it caught about two items in three, sometimes a little early or late. It struggles when every item is on the same subject.", "I testene våre på ekte samtaler fikk den med seg omtrent to av tre punkter, og den kan være tidlig eller sen. Den gjør det dårlig når alle punktene handler om det samme.")),
    (t("Not while you type", "Ikke mens du skriver"), t("The mark never appears on the line you are typing. It waits until you have moved on.", "Merket havner aldri på linjen du skriver på. Det venter til du går videre.")),
    (t("Only the first time", "Bare første gang"), t("Elg records the first moment the conversation reached an item. Returning to it later changes nothing.", "Elg tar vare på det første øyeblikket dere kom til et punkt. Kommer dere tilbake til det senere, endres ingenting.")),
    (t("Decisions, actions, questions", "Beslutninger, oppgaver, spørsmål"), t("Lines in which something is decided or someone is given a task are picked out for the notes, even when they aren't on the agenda.", "Replikker som avgjør noe eller deler ut en oppgave plukkes ut til notatene, også når de ikke står på agendaen.")),
    (t("Follow-ups", "Oppfølging"), t("Start a follow-up meeting and the decisions and action items from last time are already in your notes.", "Start et oppfølgingsmøte, så ligger beslutninger og oppgaver fra sist allerede i notatene.")),
    (t("The keys you're used to", "Tastene du er vant til"), t("In Settings, choose Standard, VS Code, Vim or Emacs keys for the notepad. In every one of them, Tab and Shift+Tab move a list item in and back out.", "Velg Standard, VS Code, Vim eller Emacs for notatblokken i Settings. Tab og Shift+Tab rykker et listepunkt inn og ut i alle sammen.")),
  ])}
</section>""" + closing(lang)
    return body


def languages(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Norwegian, English, or both at once", "Norsk, engelsk eller begge deler"),
                     t("Each line is written in the language it was spoken in, even when people switch halfway through a meeting.",
                       "Hver linje skrives på språket den ble sagt på, også når folk bytter midt i møtet."), "languages", t("Elg taking notes between a puffin with a Norwegian flag and a robin with a British one, both talking at once", "Elgen noterer mellom en lunde med norsk flagg og en rødstrupe med britisk, som snakker samtidig")) + job(t("When a meeting drifts between Norwegian and English, I want a transcript I can read, rather than one that forces everything into a single language.", "Når møtet glir mellom norsk og engelsk, vil jeg ha en transkripsjon jeg kan lese, ikke en som tvinger alt inn i ett språk.")) + f"""
<section class="entry navy">
  <div class="entry-text">
    <h2>{t("Switching languages is fine", "Det går fint å bytte")}</h2>
    <p>{t("You tell Elg which languages your meetings are held in. It checks each stretch of speech and chooses only among those, so a mixed meeting is not written down in the wrong language.", "Du forteller Elg hvilke språk møtene dine bruker. Den sjekker hver bit tale og velger bare blant dem, så et blandet møte ikke havner på feil språk.")}</p>
  </div>
  {lang_panel(lang)}
</section>
<section class="more">
  <h2>{t("Under the hood", "Under panseret")}</h2>
  {facts([
    (t("Norwegian from the National Library", "Norsk fra Nasjonalbiblioteket"), t("Norwegian is handled by NB-Whisper, which the National Library trained on Norwegians actually talking.", "Norsk går til NB-Whisper, trent av Nasjonalbiblioteket på nordmenn som faktisk snakker.")),
    (t("25 European languages", "25 europeiske språk"), t("English and 24 other languages are handled by Parakeet, a fast speech model that runs well on an ordinary laptop.", "Engelsk og 24 andre går til Parakeet, en rask talemodell som går fint på en vanlig bærbar.")),
    (t("A laugh won't change the language", "En latter bytter ikke språk"), t("Elg moves a speaker to another language only when it is sure, so a laugh or a quick \"ok\" leaves things as they were.", "En taler bytter bare språk når Elg er sikker, så en latter eller et kort «ok» blir der det er.")),
    (t("Close behind", "Tett på"), t("Each line appears a couple of seconds after it is spoken, rather than at the end of the meeting.", "Replikkene dukker opp et par sekunder etter at de er sagt, ikke etter møtet.")),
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
    (t("People pages", "Personsider"), t("Everyone in a meeting becomes a link, so in Obsidian each person's page lists the meetings they attended.", "Alle i et møte er en lenke, så i Obsidian viser hver persons side møtene de var med i.")),
    (t("A summary that only quotes", "Et sammendrag som bare siterer"), t("The key points are lines people actually said, with who said each one and when. You can ask for it at any time, even in the middle of a meeting.", "Hovedpunktene er replikker folk faktisk sa, med hvem og når. Be om det når som helst, også midt i møtet.")),
    (t("Written notes, on your laptop", "Skrevne notater, på maskinen din"), t("After the meeting, a small language model on your computer writes proper notes from the transcript. A short meeting takes about a minute, and a long one a few minutes. ", "Etter møtet skriver en liten språkmodell ordentlige notater fra transkripsjonen, på maskinen din. Det tar rundt et minutt for et kort møte, noen minutter for et langt. ") + a(url(lang, "summaries"), t("How they're written, and how to change it", "Slik skrives de, og slik endrer du det")) + "."),
    (t("Any folder will do", "Alle mapper fungerer"), t("Obsidian is the nicest way to read them, but they are plain Markdown files that any editor can open.", "Obsidian er den fineste måten å lese dem på, men det er vanlige Markdown-filer. Alle redigeringsprogrammer går.")),
    (t("For your assistant", "For assistenten din"), t("Claude, or a model on your own computer, can look things up in your meetings. ", "Claude, eller en modell på din egen maskin, kan slå opp i møtene dine. ") + a(url(lang, "assistant"), t("How that works", "Slik fungerer det")) + "."),
  ])}
</section>""" + closing(lang)
    return body


def private(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("No bot in the call. Nothing in the cloud.", "Ingen robot i møtet. Ingenting i skyen."),
                     t("Elg listens on your own laptop, writes everything down there, and does not keep the audio.",
                       "Elg lytter på din egen maskin, skriver alt der, og lagrer ikke lyden."), "private", t("Elg in an armchair with a laptop, while a magpie tries to look in through the window", "Elgen i en lenestol med en bærbar, mens en skjære prøver å kikke inn gjennom vinduet")) + job(t("When my company or my client won't allow a note-taker on the call, I still want a record, without sending the meeting anywhere.", "Når jobben eller kunden ikke tillater notatroboter i møtet, vil jeg likevel ha et referat, uten å sende møtet noe sted.")) + f"""
<section class="entry antler">
  <div class="entry-text">
    <h2>{t("Nobody else sees it", "Ingen andre ser det")}</h2>
    <p>{t("It hears your microphone and whatever your computer plays, just as you do. Nobody receives an invitation from a bot, and there is no account to sign up for.", "Den hører mikrofonen din og det maskinen spiller av, akkurat som du. Ingen får invitasjon fra en robot, og det finnes ingen konto å registrere seg for.")}</p>
  </div>
  {desk_panel(lang)}
</section>
<section class="more">
  <h2>{t("The details", "Detaljene")}</h2>
  {facts([
    (t("Audio stays in memory", "Lyden blir i minnet"), t("Sound is held only until it's turned into text. It's never written to disk.", "Lyden holdes bare til den er gjort om til tekst. Den skrives aldri til disk.")),
    (t("Barely any network", "Nettet, knapt"), t("Elg goes online to download its models, and once a day to ask GitHub whether there is a newer version. That request carries nothing of yours, and you can turn it off in Settings. Otherwise it works offline.", "Elg går på nett for å laste ned modellene, og én gang om dagen for å spørre GitHub om det finnes en nyere versjon. Spørsmålet tar ikke med noe av ditt, og du kan slå det av i Innstillinger. Ellers virker den uten nett.")),
    (t("The cloud is your choice", "Skyen er ditt valg"), t("You can have a service do the transcribing or write the notes. It stays off until you switch it on, and the home screen tells you whenever it is on.", "Du kan la en tjeneste ta transkriberingen eller notatene. Det er av til du slår det på, og hjemskjermen sier fra så lenge det er på.")),
    (t("Runs alongside your call", "Går ved siden av samtalen"), t("It is built to run alongside Zoom, Teams or Google Meet on an ordinary laptop without slowing the call down.", "Den er laget for å gå ved siden av Zoom, Teams eller Google Meet på en vanlig bærbar uten å gjøre samtalen treg.")),
    (t("Open source", "Åpen kildekode"), t("Every line of Elg is on GitHub, so anyone can check what it does.", "Hver linje i Elg ligger på GitHub, så hvem som helst kan sjekke hva den gjør.")),
  ])}
</section>
<section class="more">
  <h2>{t("What you're entitled to", "Det du har krav på")}</h2>
  {facts([
    (t("Your meetings are yours", "Møtene er dine"), t("They are files on your computer. Delete them, move them or open them in any program you like.", "Det er filer på maskinen din. Slett dem, flytt dem, åpne dem i hva du vil.")),
    (t("No account, no charge", "Ingen konto, ingen pris"), t("There's nothing to sign up for and nothing to pay.", "Det er ingenting å registrere seg for og ingenting å betale.")),
    (t("You can check for yourself", "Du kan sjekke"), t("The source is open, so anyone can see what Elg does with what it hears.", "Kildekoden er åpen, så hvem som helst kan se hva Elg gjør med det den hører.")),
    (t("The boxes are yours", "Boksene er dine"), t("Elg never ticks a box for you. It only notes when the conversation reached an item.", "Elg krysser aldri av for deg. Den noterer bare når dere kom til et punkt.")),
  ])}
</section>""" + closing(lang)
    return body


def assistant(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Ask your assistant what was decided", "Spør assistenten hva dere bestemte"),
                     t("Elg includes an MCP server, which lets Claude, or a model running on your own computer, search and read your meetings.", "Elg har en egen MCP-server, så Claude, eller en modell på din egen maskin, kan slå opp i møtene dine."),
                     "assistant", t("Elg at its desk while a squirrel with a satchel brings over a notebook", "Elgen ved skrivebordet mens et ekorn med veske henter en notatbok")) + job(t("When someone asks what we agreed three weeks ago, I would rather ask once and get the answer than dig through six sets of notes.", "Når noen spør hva vi ble enige om for tre uker siden, vil jeg spørre én gang og få svaret, ikke åpne seks notater.")) + f"""
<section class="entry navy">
  <div class="entry-text">
    <h2>{t("You don't need to remember which meeting it was", "Den finner møtet for deg")}</h2>
    <p>{t("Ask about a person, a meeting title or something that was said. The assistant finds the meeting, reads its notes or transcript, and answers from what it finds there.", "Spør etter person, tittel eller det som ble sagt. Assistenten leser notatene eller transkripsjonen og svarer ut fra dem.")}</p>
  </div>
  {chat_panel(lang)}
</section>
<section class="more">
  <h2>{t("What you can ask it to do", "Hva den kan gjøre")}</h2>
  {facts([
    (t("Find a meeting", "Finne og lese"), t("It can list meetings by person or by title, open a meeting's notes or transcript, and search your whole vault.", "Liste møter etter person eller tittel, lese notater eller transkripsjon, og søke i hvelvet.")),
    (t("Start and stop a meeting", "Starte og stoppe"), t("It can start a meeting in the Elg app, as long as the app is open, and stop it again. Elg's window shows when it is listening, but telling the other people in the meeting is still up to you.", "Starte et møte i appen når den er åpen, og stoppe det. Vinduet viser at Elg lytter. Du må fortsatt si fra til folk.")),
    (t("Write the summary", "Skrive sammendraget"), t("Ask it to summarise a meeting and it writes the decisions, the action items and the open questions into the note, each with the words from the meeting it is based on. Elg rejects any point whose words cannot be found in the meeting, and never touches your own notes or the transcript.", "Be den oppsummere et møte. Den lagrer beslutningene, oppgavene og det som ble stående åpent i notatet, hver med ordene den bygger på. Elg avviser dem som ikke har ordene sine i møtet, og lar dine egne notater og transkripsjonen være.")),
    (t("Check the summary", "Tre ting til som Elg sjekker"), t("Elg checks three more things. A decision cannot be based on something that was only asked as a question. A number or a date must appear in the line it quotes. And an action item must belong to someone who was at the meeting. If any check fails, nothing is saved, and the assistant is told what to correct.", "En beslutning kan ikke bygge på et spørsmål. Et tall eller en dato må stå i linjen den siterer. En oppgave må være til noen som var i møtet. Feiler én av dem, lagres ingenting, og assistenten får vite hva som må rettes.")),
    (t("Pick up from last time", "Huske forrige gang"), t("It also reads the previous meeting, and tells you which of its action items came up again and which nobody mentioned. Anything it adds from outside the meeting goes under a heading of its own, so you can always tell what was said from what it already knew.", "Den leser også møtet før, og viser hvilke oppgaver derfra som kom opp igjen og hvilke ingen nevnte. Det den legger til utenfra står under egen overskrift, så du ser forskjell på det som ble sagt og det den visste.")),
    (t("Use your own templates", "Følge malene dine"), t("Write a note describing how a particular kind of meeting should be summarised, and put it in your vault's <code>Templates</code> folder. Any meeting with that note's name in its title, such as \"One-to-one with Lena\", will be summarised that way. Decisions and action items are still checked against the meeting.", "Skriv et notat om hvordan en type møte skal oppsummeres, og legg det i mappen <code>Templates</code> i hvelvet. Et møte med notatets navn i tittelen, som «One-to-one with Lena», oppsummeres slik. Beslutninger og oppgaver sjekkes fortsatt mot møtet.")),
    (t("Tidy up", "Rydde"), t("It can put a name to a speaker for the whole of a meeting, have the notes rewritten, or forget a voice altogether.", "Sette navn på en taler gjennom hele møtet, få notatene skrevet på nytt, eller glemme en stemme.")),
    (t("Change settings", "Endre innstillinger"), t("It can change the languages, the microphone, whether Elg tells voices apart, and whether it offers to take notes when a call starts.", "Språk, mikrofon, å skille stemmer, og tilbudet om å ta notater når en samtale starter.")),
    (t("Change how Elg looks", "Endre hvordan Elg ser ut"), t("Ask for larger text, a narrower column, or a different typeface or colour, and the open app changes within a second or two. For now, this only works on Linux.", "Større tekst, smalere spalte, en annen skrift eller farge. Spør, og appen følger etter på et sekund eller to. Foreløpig på Linux.")),
  ])}
</section>
<section class="more">
  <h2>{t("Worth knowing before you rely on it", "Verdt å tenke på")}</h2>
  {facts([
    (t("A cloud assistant sends what it reads", "Den leser det du lar den lese"), t("When a cloud assistant such as Claude looks something up or writes a summary, the meeting it reads is sent to its provider. For meetings that must not leave your computer, use a model that runs on it. Lines you have removed from a transcript are never passed on.", "Når en assistent i skyen, som Claude, slår opp noe eller skriver et sammendrag, går møtet den leser til leverandøren. For møter som må bli hjemme, bruk en modell på din egen maskin. Linjer du har fjernet fra transkripsjonen blir aldri gitt videre.")),
    (t("A quotation is not a guarantee", "Et sitat er ingen garanti"), t("The quotation proves that something was said, and the checks will catch a wrong number or a question dressed up as a decision. What they cannot judge is whether a point fairly reflects what people meant, so read a summary before you send it on.", "Sitatet viser at noe ble sagt, og sjekkene fanger et feil tall eller et spørsmål som er gjort til en beslutning. De kan ikke si om punktet gjengir riktig det som var ment. Les sammendraget før du sender det videre.")),
    (t("Four settings only you can change", "Fire ting bare du kan sette"), t("The assistant cannot set an API key, a service's address, the calendar or a command to run. A transcript holds whatever anyone in the meeting said, and nobody should be able to talk your assistant into sending your meetings somewhere new.", "En API-nøkkel, adressen til en tjeneste, kalenderen og en kommando som skal kjøres. En transkripsjon er det noen sa, og ingen skal kunne snakke assistenten din til å sende møtene til en ny adresse.")),
    (t("It only uses services you have set up", "En tjeneste du har satt opp"), t("If you have already set up a cloud service in Settings, the assistant can switch to it. If you have not, there is nothing for it to switch to.", "Har du satt opp en skytjeneste i innstillingene, kan assistenten bytte til den. Har du ikke det, finnes det ingenting å bytte til.")),
  ])}
</section>
<section class="more wide">
  <h2>{t("Letting it set Elg up", "La den sette opp Elg")}</h2>
  <p>{t('An assistant that can run commands, such as Claude Code, can install Elg, check it, and fix it for you. Tell it: <code>Set up Elg on this computer, following elg.michelli.no/llms.txt</code>. <a href="/llms.txt">That page</a> is written for assistants. It points them to <code>elg doctor</code>, which checks everything and says how to fix each problem, and to <code>elg config</code> for the settings. It asks you before anything large is downloaded or anything leaves your computer.', 'En assistent som kan kjøre kommandoer, som Claude Code, kan installere Elg, sjekke den og rette det som er galt. Si: <code>Sett opp Elg på denne maskinen etter elg.michelli.no/llms.txt</code>. <a href="/llms.txt">Den siden</a> er skrevet for assistenter. Den viser dem til <code>elg doctor</code>, som sjekker alt og sier hvordan hvert problem løses, og til <code>elg config</code> for innstillingene. Den spør deg før noe stort lastes ned eller noe forlater maskinen.')}</p>
</section>
<section class="more wide">
  <h2>{t("Connecting it", "Koble den til")}</h2>
  <p class="connect-lede">{t("Open Elg once first, so that it knows where your notes are kept. Then, if you use Claude Code, run:", "Åpne Elg én gang først, så den vet hvor notatene er. Deretter, med Claude Code:")}</p>
  <dl class="connect">
    <div><dt>Linux</dt><dd><code>claude mcp add elg -- elg-mcp</code></dd></div>
    <div><dt>Mac</dt><dd><code>claude mcp add elg -- /Applications/Elg.app/Contents/MacOS/elg-mcp</code></dd></div>
    <div><dt>Windows</dt><dd>{t("Use the same command, with the full path to <code>elg-mcp.exe</code> in the Elg folder.", "Samme kommando, med full sti til <code>elg-mcp.exe</code> i Elg-mappen.")}</dd></div>
  </dl>
  <p class="fine table-note">{t('Any client that supports MCP will work, including the Claude desktop app and LM Studio: give it the same program as its command. There is more in the <a href="https://github.com/mmichelli/elg/blob/main/docs/assistant.md">user guide</a>.', 'Alle klienter som snakker MCP virker, som Claude-appen eller LM Studio: gi dem det samme programmet som kommando. Mer i <a href="https://github.com/mmichelli/elg/blob/main/docs/assistant.md">brukerveiledningen</a> (på engelsk).')}</p>
</section>""" + closing(lang)
    return body


def download(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("Download Elg", "Last ned Elg"),
                     t("Free for Mac, Windows and Linux.", "Gratis for Mac, Windows og Linux."), "download", t("Elg picking up a parcel at the cabin door as a hare hops off through the snow", "Elgen henter en pakke i hyttedøren mens en hare hopper av gårde i snøen")) + f"""
<section class="download">{platforms(lang)}
  <div class="open-anyway">
    <p>{t("<b>If your Mac says it can't check Elg,</b> that is because Elg isn't yet signed by Apple. Close the warning, go to System Settings, then Privacy &amp; Security, and choose <b>Open Anyway</b>.", "<b>Sier Mac-en at den ikke kan kontrollere Elg?</b> Elg er ikke signert av Apple ennå. Lukk advarselen, gå til Systeminnstillinger, Personvern og sikkerhet, og velg <b>Åpne likevel</b>.")}</p>
    <p>{t("<b>If Windows says it has protected your PC,</b> that is because Elg isn't yet code-signed. Choose <b>More info</b>, then <b>Run anyway</b>.", "<b>Sier Windows at den beskyttet PC-en?</b> Elg er ikke kodesignert ennå. Velg <b>Mer informasjon</b>, og så <b>Kjør likevel</b>.")}</p>
  </div>
</section>
<section class="steps">
  <h2>{t("Getting started", "Kom i gang")}</h2>
  <ol>
    <li><h3>{t("Give your notes a home", "Gi notatene et hjem")}</h3><p>{t("The first time you open Elg, it offers a folder in your documents. If you keep an Obsidian vault, choose that instead.", "Første gang du åpner Elg, tilbyr den en mappe blant dokumentene dine. Har du et Obsidian-hvelv, velger du det i stedet.")}</p></li>
    <li><h3>{t("Fetch something to listen with", "Hent noe å lytte med")}</h3><p>{t("A one-off download of 4.4 GB, best not attempted on hotel wi-fi. The first 720 MB are speech, and once they are in you can hold a meeting. Say a few words to Elg while you wait, and it will tell you whether it hears you.", "En engangsnedlasting på 4,4 GB, kanskje ikke på hotell-wifi. De første 720 MB er tale, og når de er på plass, kan du holde et møte. Si noen ord til Elg mens du venter, så sier den om den hører deg.")}</p></li>
    <li><h3>{t("Choose your languages", "Velg språk")}</h3><p>{t("In Settings, list the languages your meetings are held in. English and Norwegian make a good start.", "I Innstillinger lister du språkene møtene dine bruker. Norsk og engelsk er en god start.")}</p></li>
    <li><h3>{t("Start a meeting", "Start et møte")}</h3><p>{t("Type the agenda, then talk. When Zoom, Teams or Google Meet starts, Elg offers to take notes.", "Skriv agendaen og snakk. Når Zoom, Teams eller Google Meet starter, tilbyr Elg å ta notater.")}</p></li>
  </ol>
</section>
<section class="more">
  <h2>{t("What it needs", "Hva den trenger")}</h2>
  {facts([
    (t("Disk", "Lagring"), t("About 5 GB for the models: speech and languages, 575 MB for the checklist and questions, and 3.1 GB for notes.", "Rundt 5 GB til modellene: tale og språk, 575 MB til sjekkliste og spørsmål, og 3,1 GB til notater.")),
    (t("Memory", "Minne"), t("The notes are written after the meeting and need up to about 5.5 GB of memory while that happens. A computer that can't spare so much still records, transcribes and sums up, and Elg offers to have the notes written instead by a provider of your choice or by your own assistant.", "Notatene skrives etter møtet og trenger opptil rundt 5,5 GB mens de skrives. En datamaskin som ikke har så mye å gi, tar likevel opp, transkriberer og oppsummerer; da tilbyr Elg å la en tjeneste du velger eller din egen assistent skrive notatene.")),
    (t("Mac", "Mac"), t("Apple silicon (M1 or later). The notes are written on the graphics chip, while speech is turned into text on the processor, which proved faster in our tests.", "Apple silicon (M1 eller nyere). Notatene skrives på grafikkbrikken. Talen gjøres om til tekst på prosessoren, som var raskere da vi målte.")),
    (t("Help", "Hjelp"), t('The <a href="/guide/">guide</a> shows you how to use it. Questions and bug reports belong in <a href="https://github.com/mmichelli/elg/issues">GitHub issues</a>.', '<a href="/no/veiledning/">Veiledningen</a> viser hvordan du bruker den. Spørsmål og feil legger du i <a href="https://github.com/mmichelli/elg/issues">GitHub issues</a>.')),
  ])}
</section>"""
    return body


def answers(lang):
    t = (lambda en, no: en if lang == "en" else no)
    body = page_head(t("The answer, while they're still asking", "Svaret, mens de ennå spør"),
                     t("Keep the questions people ask you in a folder, with their answers. When one of them comes up in a meeting, so does its answer.",
                       "Samle spørsmålene du får i en mappe, sammen med svarene. Når ett av dem kommer opp i et møte, gjør svaret det også."), "faq", t("Elg behind a shop counter, listening to a hedgehog with a question", "Elgen bak en disk, mens et pinnsvin spør om noe")) + job(t("When someone asks me something I've answered before, I want the answer in front of me, so I don't have to say I'll get back to them.", "Når noen spør om noe jeg har svart på før, vil jeg ha svaret foran meg, så jeg slipper å si at jeg må komme tilbake til det.")) + f"""
<section class="entry">
  <div class="entry-text">
    <h2>{t("In the meeting", "I møtet")}</h2>
    <p>{t("Kari asks a question you have an answer to. A single quiet line appears above the bar at the bottom of Elg, showing the question and the beginning of the answer. <b>Open</b> shows the whole note, <b>Link</b> puts a link to it in your notes, and × closes it. If you leave it alone, it disappears after a minute.", "Kari spør om noe du har et svar på. Én stille linje dukker opp over linjen nederst i Elg: spørsmålet og starten på svaret. <b>Open</b> viser hele notatet, <b>Link</b> legger en lenke til det i notatene dine, og × lukker den. Lar du den stå, er den borte etter et minutt.")}</p>
  </div>
  {answer_panel(lang)}
</section>
<section class="entry flip">
  <div class="entry-text">
    <h2>{t("When it's over", "Når møtet er ferdig")}</h2>
    <p>{t("The end screen lists the questions that were asked and what was said in reply. Tidy the wording and add the ones worth keeping, so that they are ready for next time. You decide what goes in.", "Sluttskjermen viser spørsmålene som ble stilt, med det som ble svart. Rett på ordene og legg til de som er verdt å ta vare på, så er de klare til neste gang. Du velger hva som skal med.")}</p>
  </div>
  {afterwards_panel(lang)}
</section>
<section class="entry">
  <div class="entry-text">
    <h2>{t("A folder of ordinary files", "En mappe med vanlige filer")}</h2>
    <p>{t("Each answer is a Markdown note in the <b>Q&amp;A</b> folder, next to <b>Meetings</b>, and the note's title is the question. If people ask it in several ways, write each wording on its own <code>question:</code> line at the top, in any language. Short answers can share a file, with each question as a heading.", "Hvert svar er et Markdown-notat i mappen <b>Q&amp;A</b>, ved siden av <b>Meetings</b>. Spørsmålet er tittelen på notatet. Stiller folk det på flere måter, skriver du hver av dem på en <code>question:</code>-linje øverst, på hvilket språk du vil. Korte svar kan dele en fil, med hvert spørsmål som overskrift.")}</p>
  </div>
  {qa_file(lang)}
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("It keeps quiet", "Den holder seg i bakgrunnen"), t("It shows one answer at a time, only when the match is strong, and never the same answer twice in one meeting. It never moves your notes or takes over the keyboard.", "Ett svar om gangen, bare når treffet er sterkt, og hvert svar høyst én gang i et møte. Den flytter aldri notatene dine og tar aldri tastaturet.")),
    (t("Ask when it stays silent", "Spør når den tier"), t("The line only appears when Elg is sure. If someone puts the question in words other than yours, press Ctrl Shift A (⌘ Shift A on a Mac). Elg waits until they have finished asking, then lists up to three answers that fit what was just said.", "Linjen kommer bare når den er sikker. Spør noen med andre ord enn dine, trykker du Ctrl Shift A (⌘ Shift A på Mac). Elg venter til de har spurt ferdig, og viser så opptil tre svar som passer til det som nettopp ble sagt.")),
    (t("Only from this folder", "Bare fra denne mappen"), t("Nothing else in your vault comes up unprompted, though you can still look anything up with a keystroke.", "Ingenting annet i hvelvet dukker opp av seg selv. Du kan fortsatt slå opp hva du vil med en tast.")),
    (t("Use a folder you already have", "Bruk en mappe du har"), t("Elg looks in a folder called Q&amp;A, next to Meetings, but you can choose a different one in Settings.", "Elg bruker en mappe som heter Q&amp;A, ved siden av Meetings. Du kan velge en annen mappe i Settings.")),
    (t("Questions without an answer", "Spørsmål uten svar"), t("Add a question nobody could answer, and it waits on the home screen until you have found out.", "Legg til et spørsmål ingen kunne svare på, så venter det på startskjermen til du har funnet det ut.")),
    (t("How old an answer is", "Hvor gammelt er svaret?"), t("Elg shows when an answer was last changed, so you notice last year's price before you quote it aloud.", "Elg viser når svaret sist ble endret, så du oppdager fjorårets pris før du sier den høyt.")),
    (t("On your computer", "På maskinen din"), t("Questions are matched to answers on your laptop, like everything else.", "Å finne svaret som passer til spørsmålet skjer på maskinen din, som alt annet.")),
  ])}
</section>""" + closing(lang)
    return body


def cards(items, cls="cards"):
    """Short blocks: a heading, a line or two, and optional small print."""
    out = []
    for it in items:
        h, p = it[0], it[1]
        extra = f'<p class="card-foot">{it[2]}</p>' if len(it) > 2 and it[2] else ""
        out.append(f"<div><h3>{h}</h3><p>{p}</p>{extra}</div>")
    return f'<div class="{cls}">' + "".join(out) + "</div>"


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
         t("A transcript with a name on every line, and quotations you can trust because they are what was said.", "En transkripsjon med navn på hver linje, og sitater du kan stole på fordi det var det som ble sagt."),
         t("Voices, quoted summary", "Stemmer, siterende sammendrag")),
        (t("International teams", "Internasjonale team"),
         t("Half the team speaks Norwegian and half English, and people switch between them. Each line is written in the language it was spoken in.", "Halve teamet snakker norsk, halve engelsk, og folk bytter. Hver linje kommer ut på sitt eget språk."),
         t("Two languages", "To språk")),
        (t("Around one table", "Rundt ett bord"),
         t("Everyone is in one room, with a single laptop on the table. Turn on \"Everyone is in the room\" before you start the meeting, and Elg tells the voices apart. You name each voice once.", "Alle i samme rom og én maskin på bordet. Slå på «Everyone is in the room» før du starter møtet, så skiller Elg stemmene. Gi hver stemme navn én gang."),
         t("In the room", "I rommet")),
        (t("Stand-ups", "Morgenmøter"),
         t("Fifteen minutes, three questions each. The action items are picked out for you.", "Et kvarter, tre spørsmål hver. Oppgavene plukkes ut for deg."),
         t("Action items", "Oppgaver")),
    ]
    reasons = [
        (t("“We never get to the last item.”", "«Vi rekker aldri det siste punktet.»"),
         t("You run the meeting, and you can see how far you've got and what is left while there is still time.", "Du leder møtet. Du ser hvor langt dere har kommet og hva som gjenstår mens det ennå er tid."), "agenda", t("The agenda", "Agendaen")),
        (t("“These tools are hopeless at Norwegian.”", "«Disse verktøyene er håpløse på norsk.»"),
         t("Your team speaks Norwegian, or Norwegian and English in the same breath. Each line is written in the language it was spoken in.", "Dere snakker norsk, eller norsk og engelsk om hverandre. Hver linje kommer ut på sitt eget språk."), "languages", t("Two languages", "To språk")),
        (t("“I want my meetings in my vault.”", "«Jeg vil ha møtene i hvelvet mitt.»"),
         t("You live in Obsidian. The meeting is a note there from the first minute, with links to the people.", "Du lever i Obsidian. Møtet er et notat der fra første stund, med lenker til personene."), "notes", "Obsidian"),
        (t("“We don't allow bots in our calls.”", "«Vi slipper ikke roboter inn i møtene.»"),
         t("You work with clients, or somewhere that is careful about these things. Nothing joins the call and nothing leaves your laptop.", "Du jobber med kunder, eller et sted som er nøye på det. Ingenting blir med i møtet, og ingenting forlater maskinen."), "private", t("Privacy", "Personvern")),
        (t("“What did we decide with Anna?”", "«Hva bestemte vi med Anna?»"),
         t("You already ask an assistant about everything else. Let it look through your meetings as well.", "Du spør allerede en assistent om alt annet. La den slå opp i møtene også."), "assistant", t("Your assistant", "Assistenten")),
        (t("“Let me get back to you on that.”", "«Det må jeg komme tilbake til.»"),
         t("You work in sales, support or onboarding, and hear the same questions every week. Keep the answers in a folder and they come up when someone asks.", "Du selger, gir støtte eller lærer opp folk, og får de samme spørsmålene hver uke. Samle svarene i en mappe, så dukker de opp når noen spør."), "answers", t("Questions and answers", "Spørsmål og svar")),
        (t("“Is there one made for Linux?”", "«Finnes det en laget for Linux?»"),
         t("There is a native GTK app that takes on your desktop's theme, alongside the Mac and Windows versions.", "En ekte GTK-app som følger temaet på skrivebordet ditt, ved siden av Mac- og Windows-versjonene."), "download", t("Download", "Last ned")),
    ]
    body = page_head(t("Where people use Elg", "Hvor folk bruker Elg"),
                     t("Elg suits any meeting with a list of things to get through.", "Alle møter med en liste over ting dere skal gjennom."), "uses", t("Elg in a meeting with a fox, a hare, and a hedgehog on a stack of books", "Elgen i møte med en rev, en hare og et pinnsvin på en stabel bøker")) + f"""
<section class="more wide">
  <h2>{t("What brings people here", "Det som får folk hit")}</h2>
  {rows([(q, p, a(url(lang, pg), f)) for q, p, pg, f in reasons])}
</section>
<section class="more wide">
  <h2>{t("The meetings they use it for", "Møtene de bruker den i")}</h2>
  {rows([(h, p, a(url(lang, pg), f)) for (h, p, f), pg in zip(items, ["agenda", "private", "private", "agenda", "languages", "how", "languages", "how", "agenda"])])}
</section>
<section class="more">
  <h2>{t("Where it is the wrong tool", "Når den ikke passer")}</h2>
  {facts([
    (t("A loud room or a big hall", "Et støyende rom eller en stor sal"), t("Elg can tell apart the voices around one table. In a large hall, or when people talk over each other, it mixes them up.", "Elg skiller stemmene rundt ett bord. I en stor sal, eller når folk snakker i munnen på hverandre, blander den dem.")),
    (t("An agenda on a single subject", "En agenda om én ting"), t("Elg recognises an item by what the conversation is about, so when every item is on the same subject, it cannot tell them apart.", "Elg finner et punkt ut fra hva dere snakker om. Når alle punktene handler om det samme, klarer den ikke å skille dem.")),
    (t("Word-perfect minutes", "Ordrett protokoll"), t("The transcript is good but not flawless. For anything with legal weight, someone still has to read it through.", "Transkripsjonen er god, men ikke feilfri. Til noe juridisk må noen fortsatt lese gjennom.")),
    (t("Intel Macs", "Intel-Mac"), t("The Mac version needs Apple silicon.", "Mac-versjonen krever Apple silicon.")),
  ])}
</section>""" + closing(lang)
    return body


def faq(lang):
    t = (lambda en, no: en if lang == "en" else no)
    qa = [
        (t("Does it work with Teams, Zoom and Meet?", "Virker den med Teams, Zoom og Meet?"),
         t("Yes. Elg listens to your microphone and to whatever your computer plays, so it works with any calling app, including those that run in a browser.", "Ja. Elg lytter til mikrofonen din og til det maskinen spiller av, så alle samtaleprogrammer virker, også i nettleseren.")),
        (t("Do I need to be online?", "Må jeg være på nett?"),
         t("Only once, to download the models. After that Elg works offline. When it can, it asks GitHub once a day whether there is a newer version, and the home screen tells you if there is. If you give it a calendar address, it reads that as well.", "Bare én gang, for å laste ned modellene. Etter det virker Elg uten nett. Når den kan, spør den GitHub én gang om dagen om det finnes en nyere versjon, og hjemskjermen sier fra om det gjør det. Gir du den en kalenderadresse, leser den den også.")),
        (t("How do I update?", "Hvordan oppdaterer jeg?"),
         t("When the home screen says a newer version is available, press Update now. Elg downloads it, checks that we signed it, installs it once no meeting is open, and then restarts. Nothing of yours is changed. If the installation fails, the old version is left as it was and the home screen points you here. You can also download the new version from this site and install it over the old one.", "Når hjemskjermen sier at en nyere versjon er ute, trykker du Oppdater nå. Elg laster den ned, sjekker at vi har signert den, og installerer den når ingen møter er åpne, før den starter igjen. Ingenting av ditt endres. Hvis installasjonen ikke går gjennom, blir den gamle versjonen stående som den var, og hjemskjermen sender deg hit. Du kan også laste den ned fra denne siden og installere den over den gamle.")),
        (t("Is the audio saved?", "Lagres lyden?"),
         t("No. It is held in memory until it has been turned into text, and then discarded.", "Nei. Den holdes i minnet til den er gjort om til tekst, og så forkastes den.")),
        (t("Where do my meetings end up?", "Hvor havner møtene mine?"),
         t("In your vault, in a Meetings folder: one note per meeting, with the transcript in a Transcripts folder beside it.", "I hvelvet ditt, i en Meetings-mappe: ett notat per møte, med transkripsjonen i en Transcripts-mappe ved siden av.")),
        (t("Which languages does it understand?", "Hvilke språk forstår den?"),
         t("It understands Norwegian, English and 23 other European languages well, and others less accurately.", "Norsk, engelsk og 23 andre europeiske språk godt. Andre språk virker, men mindre nøyaktig.")),
        (t("It keeps getting a name wrong. What can I do?", "Den hører et navn feil hver gang. Hva gjør jeg?"),
         t("Open the meeting and choose Correct a word. Write what Elg heard and what it should be. The name is corrected throughout that meeting, and whenever Elg hears it the same way again.", "Åpne møtet og velg Correct a word. Skriv hva Elg hørte, og hva det skal være. Da blir navnet riktig i hele møtet, og hver gang Elg hører det på samme måte igjen.")),
        (t("How do I make it forget a voice?", "Hvordan får jeg den til å glemme en stemme?"),
         t("Settings lists every voice Elg remembers, each with a Forget button.", "Innstillinger viser alle stemmene Elg husker, hver med en Glem-knapp.")),
        (t("Will it slow down my call?", "Gjør den samtalen treg?"),
         t("It is built to run alongside a call on an ordinary laptop, and the notes are written after the meeting, once the call is over.", "Den er laget for å gå ved siden av en samtale på en vanlig bærbar. Notatene skrives etter møtet, når samtalen er ferdig.")),
        (t("Can I use it at work?", "Kan jeg bruke den på jobben?"),
         t('Yes, in a company of any size. The app and its models are open for work use. See the ' + a(url('en', 'terms'), 'terms') + '.',
           'Ja, i selskaper av alle størrelser. Appen og modellene er åpne for bruk på jobb. Se ' + a(url('no', 'terms'), 'vilkår') + '.')),
        (t("Should I tell people I'm using it?", "Bør jeg si fra at jeg bruker den?"),
         t("Yes. Tell everyone in the meeting that you are taking notes with Elg. Depending on where you are, the law may require it.", "Ja. Si fra til alle i møtet at du tar notater med Elg. Der du er, kan loven kreve det.")),
        (t("Who makes it?", "Hvem lager den?"),
         t("It is a hobby project from Norway, built in the open on " + a("https://github.com/mmichelli/elg", "GitHub") + ", where bug reports and ideas are welcome.", "Et hobbyprosjekt fra Norge, laget åpent på " + a("https://github.com/mmichelli/elg", "GitHub") + ". Feil og ideer tas imot med takk der.")),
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
                     t("These are the terms in plain English. The licences themselves are the binding text.", "Med vanlige ord. Lisensene selv er den bindende teksten.")) + f"""
<section class="more wide">{facts([
    (t("The app is MIT-licensed", "Appen har MIT-lisens"),
     t('You may use, change and share it, at home or at work. The full wording is in the <a href="https://github.com/mmichelli/elg/blob/main/LICENSE">MIT licence</a>.', 'Bruk den, endre den, del den, hjemme eller på jobben. Hele teksten er <a href="https://github.com/mmichelli/elg/blob/main/LICENSE">MIT-lisensen</a>.')),
    (t("No warranty", "Ingen garanti"),
     t("Elg is a hobby project, provided as is. A transcript, or a mark beside an item, can be wrong, so check anything that matters.", "Elg er et hobbyprosjekt, gitt som det er. En transkripsjon eller et merke ved et punkt kan være feil. Sjekk det som betyr noe.")),
    (t("The models have their own licences", "Modellene har egne lisenser"),
     t('Each is open for any use, at home or at work, under its own licence. See the ' + a(url('en', 'credits'), 'credits') + '.',
       'Alle er åpne for all bruk, hjemme eller på jobben, hver under sin egen lisens. Se ' + a(url('no', 'credits'), 'takk til') + '.')),
    (t("Tell people you're taking notes", "Si fra at du tar notater"),
     t("You are responsible for how you use Elg. Let everyone in the meeting know. In Norway and much of Europe, recording or transcribing other people can require their consent.",
       "Du har ansvaret for hvordan du bruker Elg. Si fra til alle i møtet. I Norge og store deler av Europa kan opptak eller transkribering av andre kreve samtykke.")),
    (t("Your data", "Dine data"),
     t("Meetings stay on your computer. If you switch on a cloud service, whatever you send it is covered by that service's terms.", "Møtene blir på maskinen din. Slår du på en skytjeneste, gjelder den tjenestens vilkår for det du sender.")),
    (t("This website", "Dette nettstedet"),
     t("This site sets no cookies and runs no analytics. It is hosted on GitHub Pages, which keeps its own server logs.", "Ingen informasjonskapsler og ingen sporing. Det ligger på GitHub Pages, som har sine egne serverlogger.")),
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
           "En personlig sak, et helsespørsmål, noe som sies uoffisielt: stopp, og start igjen når dere er tilbake på agendaen."),
         t("In Elg, press Stop and nothing after that point is heard. You have a few seconds to press Resume before the meeting is saved, and if you do, the note and the transcript record when the pause began and ended. × removes a line from the notes.", "I Elg trykker du Stopp, og ingenting etter det blir hørt. Du har noen sekunder på å trykke Fortsett før møtet lagres, og gjør du det, står det i notatet og transkripsjonen når pausen begynte og sluttet. × tar en linje ut av notatene.")),
        (t("Share notes only with the room's consent", "Del notater bare når rommet sier ja"),
         t("The people in the meeting decide who else may read what they said. Send the notes to those who were there, and ask before you pass them any further.",
           "De som var i møtet bestemmer hvem andre som får lese det de sa. Send til dem som var der, og spør før du sender videre."),
         t("In Elg, the notes are a file on your computer, and they stay there until you share them.", "I Elg: notatene er en fil på maskinen din, og de blir der til du deler dem.")),
        (t("Keep the transcript to yourself", "Behold transkripsjonen selv"),
         t("A word-for-word transcript holds half-sentences and asides nobody meant to put on record. Share the summary and the decisions instead.",
           "En ordrett transkripsjon har halve setninger og sidebemerkninger ingen mente skulle stå skrevet. Del sammendraget og beslutningene i stedet."),
         t("In Elg, the summary and the agenda are kept apart from the transcript.", "I Elg: sammendraget og agendaen står for seg, atskilt fra transkripsjonen.")),
        (t("Forget voices you shouldn't keep", "Glem stemmer du ikke bør beholde"),
         t("A named voice lets Elg recognise someone the next time. Name a voice only with that person's agreement, and forget it when they leave or ask you to.",
           "En navngitt stemme lar Elg kjenne igjen noen neste gang. Gi en stemme navn bare når personen sier ja, og glem den når de slutter eller ber om det."),
         t("In Elg, go to Settings, then What Elg remembers, and press Forget.", "I Elg: Settings, What Elg remembers, Forget.")),
    ])
    harder = facts([
        (t("People who can't easily say no", "Folk som vanskelig kan si nei"),
         t("Someone you manage, a job candidate, a patient or a client in difficulty may find it hard to refuse, so their yes counts for little. Think twice, or take notes by hand.",
           "Noen du er leder for, en jobbsøker, en pasient, en kunde i en vanskelig situasjon. Et ja fra dem er svakt. Tenk deg om, eller skriv for hånd.")),
        (t("Sensitive meetings", "Sensitive møter"),
         t("These include health, HR and disciplinary meetings, legal advice, union business and therapy. Leave Elg switched off unless your organisation has considered it and approved.",
           "Helse, personalsaker og disiplinærmøter, juridiske råd, fagforeningssaker, terapi. La Elg være av, med mindre virksomheten din har vurdert det og sagt ja.")),
        (t("Check before you act", "Sjekk før du handler"),
         t("A name on the wrong line puts words in someone's mouth, so read who said what. The mark beside an item shows when it came up. It does not show that anyone agreed.",
           "Et navn på feil linje legger ord i munnen på noen. Les hvem som sa hva. Merket ved et punkt sier når det kom opp. Det sier ikke at noen ble enige.")),
        (t("Copies are copies", "Kopier er kopier"),
         t("A synced folder, a cloud transcription service and an AI assistant that reads your meetings all pass the text to someone else. Choose them deliberately, and keep sensitive meetings on your own computer.",
           "En synkronisert mappe, en transkripsjonstjeneste i skyen eller en KI-assistent som leser møtene dine, gir alle teksten til noen andre. Velg dem med vilje, og hold sensitive møter lokalt.")),
        (t("At work, check the rules", "På jobben: sjekk reglene"),
         t("Datatilsynet, the Norwegian data protection authority, sees many breaches in which staff transcribe meetings with tools their employer has not approved, so ask first. An employer rolling Elg out needs a legitimate reason, must consult employee representatives and tell staff in advance, and must never use it to monitor or rate people.",
           "Datatilsynet ser mange avvik der ansatte transkriberer møter med verktøy arbeidsgiveren ikke har godkjent. Spør først. Arbeidsgivere som tar i bruk Elg trenger en saklig grunn, må drøfte det med tillitsvalgte og si fra på forhånd, og må aldri bruke det til å overvåke eller vurdere folk.")),
        (t("Only meetings you are part of", "Bare møter du er med i"),
         t("Never use Elg to capture a conversation you are not part of. In Norway, that can be a criminal offence.",
           "Bruk aldri Elg til å fange opp en samtale du ikke er med i. I Norge kan det være straffbart.")),
    ])
    law = table([t("Where", "Hvor"), t("What it means for you", "Hva det betyr for deg")], [
        (t("Norway", "Norge"), t("Recording a conversation between other people, or a closed meeting you are not attending, is a criminal offence (", "Å ta opp en samtale mellom andre, eller et lukket møte du ikke er med i, er straffbart (") + L("https://lovdata.no/lov/2005-05-20-28/§205", "straffeloven § 205") + t("). Datatilsynet's view is that recording a meeting is usually not private use, so you should tell people and obtain their agreement beforehand (", "). Datatilsynet sier at opptak av møter som regel ikke er privat bruk, så du bør si fra og få samtykke på forhånd (") + L("https://www.datatilsynet.no/personvern-pa-ulike-omrader/overvaking-og-sporing/lydopptak/privatpersoners-lydopptak/", "Datatilsynet") + ")."),
        (t("EU and EEA", "EU og EØS"), t("A transcript is personal data, so ", "En transkripsjon er personopplysninger, så ") + L("https://eur-lex.europa.eu/eli/reg/2016/679/oj", "GDPR") + t(" applies to anything beyond purely private use. Tell people, keep only what you need, and delete it when asked.", " gjelder utenfor rent privat bruk: si fra, behold bare det du trenger, og slett når noen ber om det.")),
        (t("Voices", "Stemmer"), t("A voice used to recognise a person is biometric data. The ", "En stemme som brukes til å kjenne igjen en person er biometriske opplysninger. ") + L("https://www.edpb.europa.eu/system/files/2021-07/edpb_guidelines_202102_on_vva_v2.0_adopted_en.pdf", t("European Data Protection Board", "Personvernrådet i EU")) + t(" says this requires the person's explicit consent.", " sier at det krever personens uttrykkelige samtykke.")),
        (t("EU AI Act", "EUs KI-forordning"), t("AI that reads people's emotions at work or in school is banned (", "KI som leser følelser på jobb eller i skolen er forbudt (") + L("https://ai-act-service-desk.ec.europa.eu/en/ai-act/article-5", t("article 5", "artikkel 5")) + t("). Elg has no mood or sentiment features, and never will.", "). Elg har ingen funksjoner for humør eller stemning, og får det ikke.")),
        (t("United States", "USA"), t("Some states, California among them, require everyone's consent before a private conversation is recorded. Illinois treats voiceprints as biometric data. Follow the strictest rule that applies to anyone on the call.", "Noen delstater, som California, krever samtykke fra alle for å ta opp en privat samtale. Illinois regner stemmeavtrykk som biometriske opplysninger. Følg den strengeste regelen blant dem som er med.")),
    ])
    design = facts([
        (t("No sound is kept", "Ingen lyd blir lagret"), t("Audio exists only while Elg turns it into text, and it is never saved as a file.", "Lyden finnes bare mens Elg gjør den om til tekst. Den lagres aldri som fil.")),
        (t("No bot joins", "Ingen robot blir med"), t("Nobody is surprised by an extra guest on the call, which makes it your job to tell them, so do.", "Ingen blir overrasket av en ekstra gjest i møtet. Da er det din jobb å si fra, så gjør det.")),
        (t("Nothing trains a model", "Ingenting trener en modell"), t("What's said in your meetings never leaves your computer to train anything.", "Det som sies i møtene dine forlater aldri maskinen din for å trene noe.")),
        (t("Voices kept only when you name them", "Stemmer bare når du gir navn"), t("Elg tells voices apart within a meeting. It keeps a voice for next time only when you name it.", "Elg skiller stemmer innenfor et møte. Den tar vare på en stemme til neste gang bare når du gir den et navn.")),
    ])
    body = page_head(t("Taking notes fairly", "Ta notater på en ryddig måte"),
                     t("Elg writes down what other people say. Here is how to use it in a way they would be glad of.", "Elg skriver ned det andre sier. Slik gjør du det så de er glade for at du gjorde det."), "ethics", t("Elg with the headphones off and the notebook closed, listening to a fox", "Elgen med hodetelefonene av og notatboken lukket, mens den lytter til en rev")) + f"""
<section class="more wide"><h2>{t("Five rules", "Fem regler")}</h2>{rules}</section>
<section class="more"><h2>{t("The harder cases", "De vanskelige tilfellene")}</h2>{harder}</section>
<section class="more wide"><h2>{t("The law, in brief", "Hva loven sier, kort")}</h2>{law}
<p class="card-foot">{t("This summary is meant to help you think things through and is not legal advice. When it matters, ask someone who knows your situation.", "Dette er et sammendrag til hjelp, ikke juridisk rådgivning. Når det betyr noe, spør noen som kjenner situasjonen din.")}</p></section>
<section class="more"><h2>{t("What Elg does by design", "Hva Elg gjør med vilje")}</h2>{design}</section>""" + closing(lang)
    return body


def how(lang):
    t = (lambda en, no: en if lang == "en" else no)
    def phase(title, items, cls=""):
        return f'<section class="phase{cls}"><h2>{title}</h2>{facts(items)}</section>'
    body = page_head(t("How a meeting goes with Elg", "Slik går et møte med Elg"),
                     t("Before, during and after, in the order you will come to them.", "Før, under og etter, i den rekkefølgen du møter det."), "how", t("Elg listening in on a video call and writing in a notebook", "Elgen lytter til en videosamtale og skriver i en notatbok")) + f"""
  {phase(t("Before", "Før"), [
    (t("Start from the calendar", "Start fra kalenderen"), t("The meeting's title and the people in it are filled in for you. When Zoom, Teams or Google Meet takes the microphone, Elg offers to take notes.", "Møtets tittel og deltakere er fylt ut. Når Zoom, Teams eller Google Meet tar mikrofonen, tilbyr Elg å ta notater.")),
    (t("Write the agenda", "Skriv agendaen"), t("Write one item to a line. A follow-up meeting starts with the decisions and action items from last time already in place.", "Ett punkt per linje. Et oppfølgingsmøte starter med beslutningene og oppgavene fra sist.")),
    (t("Type the way you're used to", "Skriv slik du er vant til"), t("The notepad can use Standard, VS Code, Vim or Emacs keys. You can find any command by typing its name: press Ctrl+Shift+P, or ⇧⌘P on a Mac.", "Notatblokken kan bruke Standard, VS Code, Vim eller Emacs-taster. Alle kommandoer finner du ved å skrive: Ctrl+Shift+P, eller ⇧⌘P på Mac.")),
  ])}
  {phase(t("During", "Under"), [
    (t("The transcript keeps up", "Transkripsjonen henger med"), t("Each line appears a couple of seconds after it is spoken, in the language it was spoken in.", "Replikkene dukker opp et par sekunder etter at de er sagt, hver på sitt språk.")),
    (t("Elg notes where you are", "Elg noterer hvor dere er"), t("When the conversation reaches an agenda item, Elg writes beside it who was speaking and when. It never ticks the box: that is left to you.", "Når dere kommer til et punkt på agendaen, skriver Elg ved siden av hvem som snakket og når. Den krysser aldri av boksen. Det gjør du.")),
    (t("An answer you already have", "Et svar du allerede har"), t("When someone asks a question that is in your Q&amp;A folder, a single quiet line appears with the beginning of the answer. ", "Når noen stiller et spørsmål du har i Q&amp;A-mappen, dukker én stille linje opp med starten på svaret. ") + a(url(lang, "answers"), t("How the answers work", "Slik virker svarene")) + "."),
    (t("Voices get names", "Stemmer får navn"), t("Elg takes your microphone to be you. Name a voice on the call once, and Elg will recognise it by itself the next time.", "Mikrofonen din er deg. Gi en stemme i samtalen et navn én gang, så kjenner Elg den igjen selv neste gang.")),
    (t("A summary at any time", "Sammendrag når som helst"), t("Ask in the middle of a meeting and you get the key lines so far, quoted, with who said them and when.", "Be om det midt i møtet og få de viktigste replikkene så langt, sitert, med hvem og når.")),
  ], " night")}
  {phase(t("After", "Etter"), [
    (t("A note in your vault", "Et notat i hvelvet"), t("It holds the agenda with the time each item came up, the people as links, and the decisions and action items, with the transcript beside it.", "Agendaen med tidspunktet hvert punkt kom opp, personene som lenker, beslutninger og oppgaver, og transkripsjonen ved siden av.")),
    (t("Written notes", "Skrevne notater"), t("A small language model on your laptop writes proper notes from the transcript. This takes about a minute for a short meeting and a few minutes for a long one.", "En liten språkmodell på maskinen din skriver ordentlige notater fra transkripsjonen: rundt et minutt for et kort møte, noen minutter for et langt.")),
    (t("A name heard wrongly", "Et navn hørt feil"), t("Correct it once, and it is right throughout the transcript and the notes, and in the meetings that follow. What you typed is left alone.", "Rett det én gang, så er det riktig i hele transkripsjonen og i notatene, og i møtene som kommer. Det du skrev selv, blir stående.")),
    (t("Questions worth keeping", "Spørsmål verdt å ta vare på"), t("The end screen lists the questions that were asked. Add the ones you want to the Q&amp;A folder.", "Sluttskjermen viser spørsmålene som ble stilt. Legg de du vil ha, i Q&amp;A-mappen.")),
    (t("Find it later", "Finn det igjen"), t("Each person's page lists their meetings, and the time beside an agenda item links to that moment in the transcript.", "Hver persons side viser møtene deres, og tidspunktet ved et punkt lenker til det øyeblikket i transkripsjonen.")),
  ])}
<section class="entry flip">
  <div class="entry-text">
    <h2>{t("Who said what", "Hvem sa hva")}</h2>
    <p>{t("Elg tells everyone on the call apart by voice. Name someone once, and the next time Elg will put their name to what they say about a second and a half after they start talking.", "Alle i samtalen skilles fra hverandre på stemmen. Gi noen et navn én gang, så setter Elg navnet deres på halvannet sekund etter at de begynner å snakke neste gang.")}</p>
  </div>
  <figure class="panel people" aria-hidden="true">
    <p class="panel-title">{t('In this meeting', 'I dette møtet')}</p>
    <ul class="chips"><li class="me">{t('Me', 'Meg')}</li><li class="talking">Kari</li><li>Sam</li><li>Ola</li><li class="new">+</li></ul>
    <p class="fine chips-note">{t('Kari is talking. Elg recognised her voice from last week.', 'Kari snakker. Elg kjente igjen stemmen hennes fra forrige uke.')}</p>
  </figure>
</section>""" + closing(lang)
    return body


def summaries(lang):
    t = (lambda en, no: en if lang == "en" else no)
    idea = "https://github.com/mmichelli/elg/issues/new?title=" + t("Notes%3A%20", "Notater%3A%20")
    body = page_head(t("How Elg sums up a meeting", "Slik oppsummerer Elg et møte"),
                     t("While the meeting is under way, Elg quotes it, and once it is saved, Elg writes the notes on your own computer. If you want a fuller summary, your assistant can write one. Every step can be changed, and nothing leaves your computer unless you choose a service that sends it.",
                       "Elg siterer møtet mens det pågår og skriver notatene på din egen maskin når det er lagret. Vil du ha et fyldigere sammendrag, kan assistenten din skrive det. Alt kan endres, og ingenting forlater maskinen med mindre du selv velger en tjeneste som sender det.")) + f"""
<section class="phase">
  <h2>{t("How it works", "Slik virker det")}</h2>
  {facts([
    (t("While you talk", "Mens dere snakker"), t("Ctrl M (⌘M on a Mac) shows the key points, decisions, action items and open questions so far. Every line is quoted from the transcript with who said it and when, and no language model is involved, so it cannot report anything that nobody said.", "Ctrl M (⌘M på Mac) viser hovedpunktene, beslutningene, oppgavene og de åpne spørsmålene så langt. Hver linje er sitert fra transkripsjonen med hvem som sa den og når, og ingen språkmodell er involvert, så den kan ikke si noe ingen sa.")),
    (t("Once the meeting is saved", "Når møtet er lagret"), t("A small language model on your computer writes the notes from the agenda, what you typed and the transcript. Your own notes are kept word for word under <em>My notes</em>, and the transcript is saved beside the note. A short meeting takes about a minute, and a long one a few minutes.", "En liten språkmodell på maskinen din skriver notatene ut fra agendaen, det du skrev og transkripsjonen. Dine egne notater beholdes ord for ord under <em>Mine notater</em>, og transkripsjonen lagres ved siden av notatet. Et kort møte tar omtrent et minutt, et langt noen få.")),
    (t("Before anything is saved", "Før noe lagres"), t("Elg removes any line that gives a figure nobody said, hands a task to someone who was not there, or names someone nobody mentioned, and the note records how many lines were removed. This catches invention rather than every error, which is why the transcript is always a click away.", "Elg fjerner enhver linje som oppgir et tall ingen sa, gir en oppgave til noen som ikke var med, eller nevner noen ingen snakket om, og notatet sier hvor mange linjer som ble fjernet. Det fanger det som er diktet opp, ikke alle feil, og derfor er transkripsjonen alltid ett klikk unna.")),
    (t("Pauses are on the record", "Pauser står i referatet"), t("When you stop and then carry on, Elg marks the place in the transcript and records at the top of the note when the pause began and ended. Whoever writes the notes is told about the pause, so no point is stitched together across the gap. A crash leaves the same mark.", "Når du stopper og fortsetter, markerer Elg stedet i transkripsjonen og skriver øverst i notatet når pausen begynte og sluttet. Den som skriver notatene, får vite om den, så ingen punkter sys sammen over hullet, og et krasj etterlater det samme merket.")),
    (t("Short meetings", "Korte møter"), t("If a meeting comes to fewer than forty words, spoken and typed together, Elg writes no notes, because the transcript already says all there is to say.", "Under førti ord, sagt og skrevet til sammen, skriver Elg ingen notater, for da sier transkripsjonen allerede alt som er å si.")),
    (t("In Norwegian", "På norsk"), t("A single model writes in every language. Elg addresses it in the language the meeting was held in, so a Norwegian meeting gets Norwegian notes under Norwegian headings, with room for every decision and action item.", "Én modell skriver alle språk. Elg spør den på språket møtet ble holdt på, så et norsk møte får norske notater, med norske overskrifter og plass til hver beslutning og oppgave.")),
  ])}
</section>
<section class="more">
  <h2>{t("What you can change", "Hva du kan endre")}</h2>
  {rows([
    (t("Who writes the notes", "Hvem som skriver notatene"), t("You choose under <em>Settings → AI models → Notes are written by</em>. <em>This computer</em> is the default; the alternatives are <em>Claude (Anthropic API)</em>, <em>OpenAI, or a service like it</em>, and <em>A command of my own</em>. On a computer without the capacity to write them itself, Elg says so and offers a provider, or your own assistant through Elg's MCP server; it does not fall back on a weaker model.", "Du velger under <em>Innstillinger → KI-modeller → Notatene skrives av</em>. <em>Denne datamaskinen</em> er standard; alternativene er <em>Claude (Anthropic API)</em>, <em>OpenAI, eller en lignende tjeneste</em> og <em>En egen kommando</em>. På en datamaskin som er for liten til å skrive dem selv, sier Elg fra og tilbyr en tjeneste, eller din egen assistent gjennom Elgs MCP-server; ingen svakere modell stiller i stedet."),
     t("Point it at Ollama, LM Studio or llama-server on localhost, and you can use any model without anything leaving the machine.", "Pek den mot Ollama, LM Studio eller llama-server på localhost, så kan du bruke hvilken modell du vil uten at noe forlater maskinen.")),
    (t("What the note-writer is given", "Hva skriveren ser"), t("A provider receives the title, the date, the people, your notes and the transcript of that one meeting. Lines you struck out with × during the meeting are never used or sent.", "En leverandør får tittelen, datoen, personene, notatene dine og transkripsjonen fra det ene møtet. Replikker du strøk med × under møtet, blir aldri brukt eller sendt."),
     t("Audio is never sent.", "Lyd sendes aldri.")),
    (t("Languages", "Språk"), t("<em>Languages spoken</em> in Settings decides which models are downloaded and which of them writes each meeting.", "<em>Språk som snakkes</em> i Innstillinger avgjør hvilke modeller som lastes ned, og hvilken av dem som skriver hvert møte."),
     t("If you leave it empty, Elg accepts any language.", "Står feltet tomt, godtar Elg alle språk.")),
    (t("Templates", "Maler"), t("A note in the <code>Templates</code> folder of your vault describes, in your own words, how a kind of meeting should be summed up: the headings, what to look for and how long it should be. Any meeting whose title contains the template's name is summed up that way.", "Et notat i mappen <code>Templates</code> i hvelvet ditt beskriver med dine egne ord hvordan en type møte skal oppsummeres: overskriftene, hva det skal se etter og hvor langt det skal være. Alle møter med malens navn i tittelen oppsummeres slik."),
     t("Templates apply only to summaries written by your assistant, not to the notes written on your computer.", "Maler gjelder bare sammendrag fra assistenten din, ikke notatene som skrives på maskinen din.")),
  ])}
</section>
<section class="phase night">
  <h2>{t("In the app", "I appen")}</h2>
  {facts([
    (t("Summary so far", "Sammendrag så langt"), t("Press Ctrl M, or ⌘M on a Mac, at any point in the meeting; just before you hang up is a good moment.", "Trykk Ctrl M, eller ⌘M på Mac, når som helst i møtet; rett før dere legger på er et godt tidspunkt.")),
    (t("Write the notes again", "Skriv notatene på nytt"), t("You will find this under <em>Actions</em> on a saved meeting. It is worth doing after you rename a speaker, and any task you have ticked stays ticked.", "Dette ligger under <em>Handlinger</em> på et lagret møte, og er verdt å gjøre etter at du har gitt en taler nytt navn. Oppgaver du har krysset av, forblir avkrysset.")),
    (t("Rename a speaker", "Gi en taler nytt navn"), t("This is also under <em>Actions</em>, and changes the name in both the note and the transcript.", "Dette ligger også under <em>Handlinger</em>, og endrer navnet både i notatet og i transkripsjonen.")),
    (t("Check a line", "Sjekk en linje"), t("Every time in the note links to that moment in the transcript, and <em>Transcript</em> on a saved meeting shows the whole of it.", "Hvert tidspunkt i notatet lenker til det øyeblikket i transkripsjonen, og <em>Transkripsjon</em> på et lagret møte viser hele.")),
    (t("Ask your assistant", "Spør assistenten din"), t("Ask for <em>Summarise a meeting</em>, or <em>Summarise as …</em> to use one of your templates. Each decision and action item must quote the meeting, and Elg has to find the quotation before it saves a word. ", "Be om <em>Summarise a meeting</em>, eller <em>Summarise as …</em> for å bruke en av malene dine. Hver beslutning og oppgave må sitere møtet, og Elg finner sitatet før noe lagres. ") + a(url(lang, "assistant"), t("How that works", "Slik fungerer det")) + "."),
    (t("Edit it yourself", "Rediger selv"), t("The note is an ordinary Markdown file in your vault, so you can change it in Obsidian or any other editor.", "Notatet er en vanlig Markdown-fil i hvelvet ditt, så du kan endre det i Obsidian eller et hvilket som helst annet redigeringsprogram.")),
  ])}
</section>
<section class="entry">
  <div class="entry-text">
    <h2>{t("Ideas welcome", "Idéer er velkomne")}</h2>
    <p>{t("We are testing better written notes, with a heading for each agenda item and short points beneath it, every task with its owner and the moment it was agreed, and the small model that does all this best on an ordinary laptop. None of it is decided yet, so this is a good moment to tell us what you need.", "Vi prøver ut bedre skrevne notater: en overskrift for hvert punkt på agendaen med korte punkter under, hver oppgave med hvem som har den og når den ble avtalt, og den lille modellen som gjør dette best på en vanlig bærbar. Ingenting av dette er bestemt, så nå er et godt tidspunkt å si hva du trenger.")}</p>
    <p>{t("If your notes keep missing something, be it a heading you always want, a kind of meeting Elg handles badly or a model that works well for you, open an issue on GitHub. Please make up an example rather than pasting in a real meeting.", "Mangler notatene dine noe, enten det er en overskrift du alltid vil ha, en type møte Elg håndterer dårlig eller en modell som fungerer godt for deg, så opprett en sak på GitHub. Finn gjerne på et eksempel i stedet for å lime inn et ekte møte.")}</p>
    <p class="get"><a class="button" href="{idea}">{t("Share an idea", "Del en idé")}</a><a href="https://github.com/mmichelli/elg/issues">{t("Read what others have suggested", "Les hva andre har foreslått")}</a></p>
  </div>
</section>""" + closing(lang)
    return body


def guide(lang):
    t = (lambda en, no: en if lang == "en" else no)

    def step(n, name, title, text, shot, alt):
        paragraphs = "".join(f"<p>{x}</p>" for x in text)
        return (f'<li id="{name}"><div class="guide-text"><h2><span>{n}</span>{title}</h2>{paragraphs}</div>'
                f'<figure class="shot"><a href="/img/guide/{shot}.webp?v=5"><img src="/img/guide/{shot}.webp?v=5" alt="{alt}" width="1470" height="1020" loading="lazy"></a></figure></li>')

    steps = [
        (t("set-up", "oppsett"), t("Set it up once", "Sett den opp én gang"), [
            t("Elg opens with a first agenda of three items: a folder for your notes, a download of 4.4 GB, and a quick sound check. You can hold a meeting as soon as the speech model has arrived, which is the first 720 MB. Its notes are written when the rest arrives.", "Elg åpner med en første agenda på tre punkter: en mappe til notatene, en nedlasting på 4,4 GB og en rask lydprøve. Du kan holde et møte så snart talemodellen er lastet ned, og det er de første 720 MB. Notatene blir skrevet når resten er her."),
            t("In <b>Settings</b>, enter the languages your meetings are held in: <code>en, no</code>. If you are meeting around one table, turn on <b>Everyone is in the room</b> for that meeting before you press Start. The next meeting will start the same way.", "I <b>Settings</b> skriver du språkene møtene dine bruker: <code>en, no</code>. Sitter dere rundt samme bord? Slå på <b>Everyone is in the room</b> på møtet før du trykker Start. Neste møte starter likt."),
        ], "settings", t("Elg's settings: languages, microphone and switches", "Innstillingene i Elg: språk, mikrofon og brytere")),
        (t("start", "start"), t("Start a meeting", "Start et møte"), [
            t("Press <b>New meeting</b>. When Zoom, Teams or Google Meet takes the microphone, Elg asks whether you want notes.", "Trykk <b>New meeting</b>. Når Zoom, Teams eller Google Meet tar mikrofonen, spør Elg om du vil ha notater."),
            t("If you are carrying on from last time, press <b>+</b> on the earlier meetings first, and their decisions and action items come with you.", "Fortsetter dere fra sist? Trykk <b>+</b> på de tidligere møtene først. Beslutningene og oppgavene derfra blir med."),
            t("Nothing is recorded yet. Elg waits until you press <b>Start</b>.", "Ingenting tas opp ennå. Elg venter til du trykker <b>Start</b>."),
        ], "home", t("The home screen with earlier meetings and the people in them", "Startsiden med tidligere møter og personene i dem")),
        (t("agenda", "agenda"), t("Write what you need to get through", "Skriv det dere skal gjennom"), [
            t("Start each line with <code>- [ ]</code>, or write the line and press <kbd>Ctrl</kbd> <kbd>Enter</kbd>.", "Start hver linje med <code>- [ ]</code>, eller skriv linjen og trykk <kbd>Ctrl</kbd> <kbd>Enter</kbd>."),
            t("Add people with <b>+</b>, several at once if you separate them with commas. Your own microphone is always Me.", "Legg til personene med <b>+</b>, gjerne flere med komma mellom. Din egen mikrofon er alltid Me."),
            t("When everyone has arrived, tell them you're taking notes and press <b>Start</b>.", "Når alle er på plass, sier du fra at du tar notater og trykker <b>Start</b>."),
        ], "agenda", t("A meeting with Tomas and Anna and four agenda items, waiting for Start", "Et møte med Tomas og Anna og fire punkter på agendaen, som venter på Start")),
        (t("notes", "notater"), t("Keep your own notes", "Ta dine egne notater"), [
            t("It's a notepad, so type whatever you'd write down anyway: a line under an item, a heading, a to-do of your own.", "Det er en notatblokk, så skriv det du ellers ville notert: en linje under et punkt, en overskrift, en egen oppgave."),
            t("<code>##</code> makes a heading, <code>-</code> a bullet and <code>**</code> bold text. The symbols disappear when you move on to the next line.", "<code>##</code> gir en overskrift, <code>-</code> et kulepunkt og <code>**</code> fet skrift. Tegnene forsvinner når du går til neste linje."),
        ], "notes", t("The agenda with a note under the first item, and two to-dos under the heading For me", "Agendaen med et notat under det første punktet, og to oppgaver under overskriften For me")),
        (t("talk", "snakk"), t("Talk as usual", "Snakk som vanlig"), [
            t("When the conversation reaches an item, Elg writes beside it who was speaking and when. Here, three of the four items have a mark, and the last was missed.", "Når dere kommer til et punkt, skriver Elg ved siden av hvem som snakket og når. Her har tre av de fire punktene fått det, og det siste ble ikke fanget opp."),
            t("Elg never ticks a box. Press <kbd>Ctrl</kbd> <kbd>Enter</kbd> on the line when the item is done, or, on Linux, click the box. Elg doesn't catch every item, and it can be early or late.", "Elg krysser aldri av en boks. Trykk <kbd>Ctrl</kbd> <kbd>Enter</kbd> på linjen når punktet er ferdig, eller klikk på boksen på Linux. Den får ikke med seg alle punktene, og den kan være tidlig eller sen."),
            t("A name lights up while that person is talking. If it's a new voice, click the right name once, and Elg will know them the next time.", "Navnet lyser mens personen snakker. Er stemmen ny, klikker du på riktig navn én gang, så kjenner Elg den igjen neste gang."),
        ], "ticked", t("Three agenda items marked 💬 with who spoke and when, their boxes still unticked, a to-do ticked by hand, and, above the bar, the answer to a question that has just been asked", "Tre punkter med 💬, hvem som snakket og når, med boksene fortsatt åpne, en oppgave krysset av for hånd, og over linjen nederst svaret på et spørsmål som nettopp ble stilt")),
        (t("transcript", "transkripsjon"), t("See what has just been said", "Se hva som nettopp ble sagt"), [
            t("<b>Transcript</b> opens beside your notes, a couple of seconds behind the conversation.", "<b>Transcript</b> åpner seg ved siden av notatene, et par sekunder etter samtalen."),
            t("Beside the red dot, <b>You</b> and <b>Call</b> show which side Elg hears. If one of you is missing, it says so while there is still time to find the right microphone.", "Ved siden av den røde prikken viser <b>You</b> og <b>Call</b> hvilken side Elg hører. Mangler en av dere, sier den fra mens det ennå er tid til å finne riktig mikrofon."),
        ], "transcript", t("The transcript beside the notes, with who said what and when", "Transkripsjonen ved siden av notatene, med hvem som sa hva og når")),
        (t("summary", "sammendrag"), t("Sum up before you hang up", "Oppsummer før dere legger på"), [
            t("<b>Summary</b> picks out the decisions, action items and open questions so far. They are quotations, so nothing is made up.", "<b>Summary</b> plukker ut beslutninger, oppgaver og åpne spørsmål så langt. Det er sitater, så ingenting er diktet opp."),
            t("Press <b>×</b> on a line to keep it out of the saved note.", "Trykk <b>×</b> på en linje for å holde den utenfor det lagrede notatet."),
        ], "summary", t("The summary with key points, decisions, and action items", "Sammendraget med hovedpunkter, beslutninger og oppgaver")),
        (t("stop", "stopp"), t("Stop", "Stopp"), [
            t("Press <b>Stop</b>. You have a few seconds to change your mind with <b>Resume</b>, and then the meeting is saved.", "Trykk <b>Stop</b>. Du har noen sekunder på å ombestemme deg med <b>Resume</b>, og så lagres møtet."),
        ], "stopped", t("A stopped meeting, not saved yet, with Resume and Save now", "Et stoppet møte som ikke er lagret ennå, med Resume og Save now")),
        (t("read", "les"), t("Read the notes and check them", "Les notatene, og sjekk dem"), [
            t("A small language model writes them on your computer, which takes about a minute for a short meeting and a few minutes for a long one. You will find them in your vault, in the <b>Meetings</b> folder, with your own notes and a link to the transcript.", "En liten språkmodell skriver dem på maskinen din: rundt et minutt for et kort møte, noen minutter for et langt. De ligger i hvelvet, i mappen <b>Meetings</b>, med dine egne notater og en lenke til transkripsjonen."),
            t("The model can get things wrong, so read the notes through, with the transcript one click away.", "Den kan ta feil. Les gjennom, med transkripsjonen ett klikk unna."),
            t("If a voice has no name, Elg asks who it was and shows you something they said. Give the name once, and it goes into the transcript and the notes. <b>Follow-up</b> starts the next meeting.", "Har en stemme ikke fått navn, spør Elg hvem det var og viser noe personen sa. Skriv navnet én gang, så står det i transkripsjonen og i notatene. <b>Follow-up</b> starter det neste møtet."),
            t("If Elg heard a name or a word wrongly, choose <b>Correct a word</b> under <b>Actions</b>. It is changed throughout the meeting, and in later meetings too unless you say otherwise.", "Hørte Elg et navn eller et ord feil, velger du <b>Correct a word</b> under <b>Actions</b>. Det rettes i hele møtet, og i senere møter også om du ikke sier noe annet."),
        ], "saved", t("The saved meeting with written notes and links to the people and the transcript", "Det lagrede møtet med skrevne notater og lenker til personene og transkripsjonen")),
        (t("work", "arbeid"), t("Work with your notes", "Arbeid videre med notatene"), [
            t("What you typed is further down, under <b>My notes</b>. Tick off what is done, correct a line or add one; it is all saved to the file as you go.", "Det du skrev, står lenger ned, under <b>Mine notater</b>. Kryss av det som er ferdig, rett en linje eller legg til en. Alt lagres i filen underveis."),
            t("The time beside an item takes you to that moment in the transcript. <b>Open</b> opens the note in whichever app your computer uses for Markdown files, which is Obsidian if that is the one you use.", "Tidspunktet ved et punkt peker til det øyeblikket i transkripsjonen. <b>Open</b> åpner notatet i programmet maskinen din bruker til Markdown-filer: Obsidian, hvis det er det."),
        ], "mine", t("My notes in the saved meeting: agenda items with 💬 and a time that links to the transcript, one ticked by hand, and a new line at the end", "Mine notater i det lagrede møtet: punkter med 💬 og et tidspunkt som lenker til transkripsjonen, ett krysset av for hånd, og en ny linje til slutt")),
        (t("questions", "svar"), t("Keep the answers", "Ta vare på svarene"), [
            t("<b>Questions and answers</b>, under <b>Actions</b>, lists what was asked in the meeting and what was said in reply. Correct the answer, press <b>Add</b>, and it is there for next time.", "<b>Questions and answers</b>, under <b>Actions</b>, viser hva det ble spurt om i møtet, og hva som ble svart. Rett på svaret og trykk <b>Add</b>, så har du det neste gang."),
            t("During the meeting, a question you already have an answer to brings up a single line above the bar at the bottom, with <b>Open</b> and <b>Link</b>. There is one in the picture under Talk as usual.", "Under møtet får et spørsmål du allerede har svar på, fram én linje over linjen nederst, med <b>Open</b> og <b>Link</b>. Du ser en på bildet under Snakk som vanlig."),
            t("If no line comes up, press Ctrl Shift A (⌘ Shift A), even while they are still asking. Elg waits for the whole question and lists the answers that fit.", "Kom det ingen linje? Trykk Ctrl Shift A (⌘ Shift A), også mens de ennå spør. Elg venter på hele spørsmålet og viser svarene som passer."),
            t("If nobody knew, add the question without an answer. It waits on the home screen until you have one.", "Var det ingen som visste det? Legg til spørsmålet uten svar. Det venter på startsiden til du har et."),
            t("They are files in the <b>Q&amp;A</b> folder of your vault. Read more about <a href=\"/answers/\">questions and answers</a>.", "De er filer i mappen <b>Q&amp;A</b> i hvelvet. Mer om <a href=\"/no/svar/\">spørsmål og svar</a>."),
        ], "questions", t("Three questions from the meeting: two with what was said in answer, and one nobody answered", "Tre spørsmål fra møtet: to med det som ble svart, og ett ingen svarte på")),
        (t("find", "finn"), t("Find it again", "Finn det igjen"), [
            t("<b>Look up</b> searches your whole vault, even in the middle of a meeting, and <kbd>Enter</kbd> puts the line into your notes.", "<b>Look up</b> søker i hele hvelvet, også midt i et møte. <kbd>Enter</kbd> setter linjen inn i notatene dine."),
            t("<b>Still to do</b>, on the home screen, gathers the action items nobody has ticked, with your own at the top. Tick one there and it is ticked in the note.", "<b>Still to do</b> på startsiden samler oppgavene ingen har krysset av, med dine egne øverst. Kryss av der, så er det krysset av i notatet."),
            t("On the home screen, click a person to see the meetings you've had with them.", "På startsiden klikker du på en person for å se møtene dere har hatt."),
        ], "lookup", t("A search for “discount” in the middle of a meeting finds two notes", "Et søk på discount midt i et møte finner to notater")),
    ]
    index = "".join(f'<li><a href="#{name}">{title}</a></li>' for name, title, *_ in steps)
    body = page_head(t("How to use Elg", "Slik bruker du Elg"),
                     t("One meeting from start to finish, with pictures of the app.", "Ett møte fra start til slutt, med bilder av appen."),
                     "guide", t("Elg showing a fox and a hedgehog a page in a big book", "Elgen viser en rev og et pinnsvin en side i en stor bok")) + f"""
<nav class="guide-index" aria-label="{t('In this guide', 'I denne veiledningen')}"><ol>{index}</ol></nav>
<p class="fine guide-note">{t("The pictures show the Linux app in a made-up meeting. The Mac and Windows apps have the same buttons, but show a box as <code>- [ ]</code>.", "Bildene er fra Linux-appen, i et oppdiktet møte. Appene for Mac og Windows har de samme knappene, og viser en boks som <code>- [ ]</code>. Selve appen er på engelsk.")}</p>
<ol class="guide">{"".join(step(n, *s) for n, s in enumerate(steps, 1))}</ol>
<section class="more wide" id="{t("shortcuts", "hurtigtaster")}">
  <h2>{t("Shortcuts", "Hurtigtaster")}</h2>
  {table([t("What", "Hva"), "Linux, Windows", "Mac"], [
    [t("New meeting", "Nytt møte"), "Ctrl N", "⌘ N"],
    [t("Tick or untick the line", "Kryss av eller fjern krysset"), "Ctrl Enter", "⌘ Return"],
    [t("Show the transcript", "Vis transkripsjonen"), "Ctrl T", "⌘ T"],
    [t("Summary so far", "Sammendrag så langt"), "Ctrl M", "⌘ M"],
    [t("Look up in your vault", "Søk i hvelvet"), "Ctrl Shift Space", "⌘ Shift Space"],
    [t("Start from an existing note", "Start fra et notat du har"), "Ctrl L", "⌘ L"],
    [t("Name the person talking", "Sett navn på den som snakker"), "Ctrl 1–9", "⌘ 1–9"],
    [t("Start and stop", "Start, og stopp"), "Ctrl Shift S", "⌘ Shift S"],
    [t("Undo a stop", "Angre stoppen"), "Ctrl Z", "⌘ Z"],
    [t("Move a list item in or out", "Rykk et listepunkt inn, og ut"), "Tab, Shift Tab", "Tab, Shift Tab"],
    [t("Open the answer that came up", "Åpne svaret som dukket opp"), "Ctrl Shift O", "⌘ Shift O"],
    [t("Link the answer in your notes", "Lenk svaret i notatene"), "Ctrl Shift L", "⌘ Shift L"],
    [t("Find the answer to what was just asked", "Finn svaret på det som nettopp ble spurt om"), "Ctrl Shift A", "⌘ Shift A"],
    [t("Show all commands", "Vis alle kommandoer"), "Ctrl Shift P", "⌘ Shift P"],
  ])}
  <p class="fine table-note">{t("You can find any command by typing: open <b>Show all commands</b> and write what you want to do. To set your own keys, choose <b>Change the keys</b> there, which opens a keymap file for you to write them in.", "Alle kommandoer finner du ved å skrive: åpne <b>Show all commands</b> og skriv det du vil gjøre. Vil du ha egne taster, velger du <b>Change the keys</b> der. Da åpnes en keymap-fil der du skriver dem.")}</p>
</section>
<section class="more">
  <h2>{t("Good to know", "Greit å vite")}</h2>
  {facts([
    (t("If the computer crashes", "Hvis maskinen krasjer"), t("Every keystroke is saved as you type, so when you open Elg again the meeting is still there. If you close Elg during a recording, it asks first.", "Hvert tastetrykk lagres mens du skriver. Åpne Elg igjen, så er møtet der. Lukker du Elg under et opptak, spør den først.")),
    (t("Notes in Norwegian", "Notater på norsk"), t("There is nothing more to download. The model that writes the notes also writes Norwegian, and Elg addresses it in Norwegian when the meeting was held in Norwegian.", "Ingenting mer å laste ned. Modellen som skriver notatene, skriver norsk også, og Elg spør den på norsk når møtet ble holdt på norsk.")),
    (t("Vim, Emacs or VS Code keys", "Vim-, Emacs- eller VS Code-taster"), t("In Settings, under <b>Keys in the notes</b>, choose Standard, VS Code, Vim or Emacs. Vim shows which mode you are in, and <kbd>:</kbd> opens the commands; in Emacs, <kbd>Alt</kbd> <kbd>X</kbd> does the same.", "I Settings, under <b>Keys in the notes</b>, velger du Standard, VS Code, Vim eller Emacs. Vim viser hvilken modus du er i, og <kbd>:</kbd> åpner kommandoene. I Emacs gjør <kbd>Alt</kbd> <kbd>X</kbd> det.")),
    (t("Words as someone speaks", "Ord mens noen snakker"), t("With the transcript open, the words appear in grey a few seconds after they are spoken. The finished line then replaces them, and only that line is saved. Norwegian lines appear once the speaker has finished.", "Når transkripsjonen er åpen, ser du ordene i grått noen sekunder etter at de er sagt. Den ferdige linjen tar plassen deres, og bare den lagres. Norske linjer kommer når personen er ferdig med å snakke.")),
    (t("Elg in Norwegian", "Elg på norsk"), t("On Linux, Elg switches to Norwegian by itself when your computer is set to Norwegian, or you can choose Norsk bokmål in Settings, under <b>Language of the interface</b>. The Mac and Windows apps will follow.", "På Linux snakker Elg norsk av seg selv når maskinen gjør det, eller du velger Norsk bokmål i Settings, under <b>Language of the interface</b>. Mac- og Windows-appene kommer etter. Knappene heter her det de heter i den engelske appen.")),
    (t("Colours", "Farger"), t("In Settings, under <b>Colours</b>, choose between Elg's own colours and your computer's.", "I Settings, under <b>Colours</b>, velger du Elgs egne eller maskinens.")),
    (t("Forget a voice or a word", "Glem en stemme eller et ord"), t("In Settings, under <b>What Elg remembers</b>, each voice, and each word you corrected, has a <b>Forget</b> button.", "I Settings, under <b>What Elg remembers</b>, har hver stemme og hvert ord du har rettet, en <b>Forget</b>-knapp.")),
    (t("Every setting", "Alle innstillinger"), t('The <a href="https://github.com/mmichelli/elg/blob/main/docs/guide.md">detailed guide</a> on GitHub covers the rest: calendars, cloud services and files.', 'Den <a href="https://github.com/mmichelli/elg/blob/main/docs/guide.md">detaljerte veiledningen</a> på GitHub (på engelsk) har resten: kalendere, skytjenester og filer.')),
  ])}
</section>""" + closing(lang)
    return body


PAGES = {"home": home, "agenda": agenda, "languages": languages, "notes": notes, "private": private, "download": download, "answers": answers,
         "uses": uses, "how": how, "assistant": assistant, "guide": guide, "summaries": summaries, "faq": faq, "credits": credits, "terms": terms, "ethics": ethics}

def forward(lang, page, to):
    path = os.path.join(ROOT, SLUG[lang][page], "index.html")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(f'<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0; url={url(lang, to)}"><link rel="canonical" href="{SITE}{url(lang, to)}"><title>Elg</title><a href="{url(lang, to)}">Elg</a>\n')


if __name__ == "__main__":
    for lang in ("en", "no"):
        forward(lang, "why", "home")
        for page, make in PAGES.items():
            path = os.path.join(ROOT, SLUG[lang][page], "index.html")
            os.makedirs(os.path.dirname(path), exist_ok=True)
            open(path, "w").write(shell(lang, page, make(lang)))
            print("wrote", os.path.relpath(path, ROOT))
    pages = "".join(f"  <url><loc>{SITE}{url(lang, page)}</loc></url>\n" for lang in ("en", "no") for page in PAGES)
    open(os.path.join(ROOT, "sitemap.xml"), "w").write(f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{pages}</urlset>\n')
    # Instructions for an assistant that installs and looks after Elg.
    shutil.copy(os.path.join(os.path.dirname(__file__), "llms.txt"), os.path.join(ROOT, "llms.txt"))
    open(os.path.join(ROOT, "robots.txt"), "w").write(f"User-agent: *\nAllow: /\nSitemap: {SITE}/sitemap.xml\n")
