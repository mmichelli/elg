#!/usr/bin/env bash
# For CI screenshots: fill a data folder and vault with a pretend meeting.
#   ci-seed.sh SERVICE DEMO_ENGINE DATA_DIR VAULT saved|open
# "saved" leaves one saved meeting; "open" leaves a meeting in progress.
set -euo pipefail
SERVICE="$1"; ENGINE="$2"; DATA="$3"; VAULT="$4"; STAGE="$5"
mkdir -p "$DATA" "$VAULT/Prep"
printf '## Agenda\n- pricing tiers\n- migration email\n' > "$VAULT/Prep/Pricing agenda.md"
# An earlier meeting with questions in it, one of them answered before and one still open.
mkdir -p "$VAULT/Meetings/Transcripts" "$VAULT/Q&A"
printf '# Customer call\n\n2026-01-08 · 12 min\n\nPeople: [[Kari]], [[Lina]]\n\nTranscript: [[2026-01-08 Customer call transcript]]\n\n## Notes\n\n- [x] notice period\n- [ ] sign-on\n    - [ ] ask Lina which providers they use today, and whether the people who only read need it as well\n1. [ ] the contract\n- prices\n    - from January\n' > "$VAULT/Meetings/2026-01-08 Customer call.md"
printf '# Customer call – transcript\n\nNotes: [[2026-01-08 Customer call]]\n\n## Transcript\n\n**Kari** (02:10): How long is the notice period?\n\n**Lina** (02:14): Three months, from the first of the next month.\n\n**Kari** (05:02): Do you support single sign-on?\n\n**Kari** (07:40): Can we host it ourselves?\n' > "$VAULT/Meetings/Transcripts/2026-01-08 Customer call transcript.md"
printf -- '---\nquestions:\n  - Can we host it ourselves?\n---\n\nYes, from the Team plan and up.\n' > "$VAULT/Q&A/Self-hosting.md"
printf '## Is there a trial?\n' > "$VAULT/Q&A/Pricing.md"
# Yesterday's, with a long name, and things to do of one line and of two.
DAY=$(date -d yesterday +%F 2>/dev/null || date -v-1d +%F)
NAME="Customer call with Nordvik about the renewal"
printf '# %s\n\n%s · 40 min\n\nPeople: [[Kari]]\n\n## Notes\n\n### Action items\n\n- [ ] Me: send the new terms\n- [ ] Me: ask Tomas how many of their licences are used at all, and whether Bergen has its own contract\n- [ ] Kari: book a room for January\n' "$NAME" "$DAY" > "$VAULT/Meetings/$DAY $NAME.md"
j() { printf '%s\n' "$1"; }
esc() { printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'; }
{
  j "{\"id\":1,\"cmd\":\"open\",\"data_dir\":\"$(esc "$DATA")\",\"vault\":\"$(esc "$VAULT")\",\"engine\":\"$(esc "$ENGINE")\t--fast\"}"
  if [ "$STAGE" = saved ]; then
    j '{"id":2,"cmd":"start","title":"Pricing sync","now":true}'
    j '{"id":3,"cmd":"add_people","name":"Anna, Tomas"}'
    j '{"id":4,"cmd":"set_notes","text":"# Pricing\n\n- **Tiers** go live before the holidays\n- ask about the *12-month* minimum\n- [ ] annual discount\n- [x] migration email ✓ Tomas 01:53\n- [ ] enterprise tier 💬 Me 01:11\n"}'
    sleep 4
    j '{"id":5,"cmd":"name_speaking","name":"Tomas"}'
    j '{"id":6,"cmd":"stop"}'
    j '{"id":7,"cmd":"save"}'
  else
    j '{"id":2,"cmd":"start","title":"Launch review","now":true}'
    j '{"id":3,"cmd":"add_people","name":"Anna, Tomas, Ida"}'
    j '{"id":4,"cmd":"set_notes","text":"## Launch\n\n- check the **pricing page** copy\n- [[Pricing agenda]]\n"}'
    sleep 4
  fi
  sleep 1
} | "$SERVICE" > /dev/null
echo "seeded ($STAGE)"
