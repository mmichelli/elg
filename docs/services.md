# Having somebody else do the work

Speech is turned into text, and the notes are written, on your own computer. You can
hand either job to a service you choose, under **Settings → Who does the work** (**AI models** on a Mac and on Windows).
Both are *This computer* until you change them.

## Having a service transcribe

**Meetings are transcribed by** is *This computer* unless you change it. The other choice is **OpenAI or
similar**: any service with OpenAI's transcription protocol
(`/v1/audio/transcriptions`). Give the model's name (for OpenAI, for example
`gpt-4o-transcribe` or `whisper-1`), an API key, and an address if it is not
OpenAI itself. An address on your own machine (`http://localhost:…`) needs no
key and sends nothing off the computer. Nor does one on another of your own
computers in your [Tailscale](https://tailscale.com) network (`http://100.…` or
a `….ts.net` name), which Tailscale encrypts: a bigger computer at home can
transcribe for a small laptop. Any other address must start with `https://`.

What is sent, and when: while Elg is listening, each piece of
speech (a sentence or so, yours and the other people's) is sent to the
service when it has been said, and the text comes back into the transcript.
No recording is kept here: if the service or your computer falls behind, sound
that waits is [encrypted on your disk](guide.md#when-the-computer-falls-behind)
until it has been sent. What the service keeps is up to the service. If you list one
language in *Languages spoken*, the service is told it.

What stays on your computer: finding where speech is, cancelling echo, and
telling voices apart, so who-said-what and remembered voices work the same.
Those need two small models (about 30 MB); the large speech models are not
needed, but they are worth having. When the service doesn't answer within five
seconds, they take over: Elg tells you once, transcribes on this computer, and
asks the service again every half a minute. Without them the transcript says
what is missing (`[5 s of speech not transcribed: …]`) rather than dropping it
silently. The home screen says that speech is being sent while this is on.

The key is kept like the notes service's, in a file of its own
(`speech-key`) that only your user account can read.

Finding the answers to [questions of your own](guide.md) happens on this computer,
whichever you choose here and below.

## Having a service write the notes

If you would rather not run a language model on your computer, **Notes are written
by** offers three other choices. Speech is
still transcribed on your computer whichever you pick, and audio is never sent.

- **Claude (Anthropic API).** Needs an API key from the
  [Claude Console](https://platform.claude.com). The model is
  `claude-opus-5-5` unless you name another (for example `claude-haiku-5-5`,
  which is much cheaper and fine for most meetings). If the model declines a
  request, Anthropic lets another of its models answer instead.
- **OpenAI or similar.** Needs the model's name and an API key.
  With an address it is any service that speaks the same chat protocol,
  including one on your own machine: Ollama (`http://localhost:11434/v1`),
  LM Studio or `llama-server` need no key, send nothing off the computer, and
  are a way to use a model of your own choosing. The same goes for one on
  another of your computers in your Tailscale network.
- **A command of my own.** Any program that reads the request on its standard
  input and prints the notes. `claude -p` (Claude Code) is one, and is how to
  use a Claude subscription rather than an API key. Give the full path if
  the app does not find the program. On Linux it is not in the menu until you
  have given one: type it under **More**, the last row of Settings, in *A command
  of my own writes the notes*, and it writes the notes from then on. The model
  Claude writes with is under **More** too.

A chat subscription (Claude Pro, ChatGPT Plus) does not include API access;
the first two choices need an API key, which is billed by use.

Whoever writes the notes, Elg reads them before they go into the file. A line
is left out when it has a figure nobody said (as a figure or in words), gives
a task to somebody who was not in the meeting, or says that somebody did or
said something when nobody by that name was mentioned. The note then ends with
how many lines were left out. This catches what was plainly never in the
meeting; it does not prove the rest, so the transcript is still the record.
A meeting with fewer than forty words said and typed gets no written notes:
there is too little to write from, and what was said is in the transcript.

What is sent, and when: only when a meeting's notes are written (after it is
saved, and when you choose **Write the notes again**), the service gets that meeting's
title, date, people, your notes and the transcript lines you did not drop.
Nothing else is sent, at any time: no audio, no other meeting, nothing from
your vault. A line dropped with × during the meeting is kept struck out in the
transcript file and is not sent. The note says who wrote it. The home screen
says so while a service is chosen. If the service refuses (a wrong key, no
connection), the app says why, and the meeting keeps Elg's own summary, picked from the transcript.

The key is kept in the app's data folder in a file of its own (`writer-key`),
readable only by your user account, not in the system keychain. It is handed
to the system's `curl` on its standard input, so it is never on a command
line. On Linux, a computer without `curl` cannot reach a service that writes
the notes: Elg says so, with the command that gets `curl`, when the notes are
to be written, when Settings closes and in **Check Elg**. It does not use
`wget` for this, which takes a key only on its command line or from a file. Typing a new key replaces it; to forget it, delete the file.
