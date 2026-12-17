#!/usr/bin/env bash
# For CI screenshots: fill a data folder and vault with a pretend meeting.
#   ci-seed.sh SERVICE DEMO_ENGINE DATA_DIR VAULT saved|open
# "saved" leaves one saved meeting; "open" leaves a meeting in progress.
set -euo pipefail
SERVICE="$1"; ENGINE="$2"; DATA="$3"; VAULT="$4"; STAGE="$5"
mkdir -p "$DATA" "$VAULT/Prep"
printf '## Agenda\n- pricing tiers\n- migration email\n' > "$VAULT/Prep/Pricing agenda.md"
j() { printf '%s\n' "$1"; }
esc() { printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'; }
{
  j "{\"id\":1,\"cmd\":\"open\",\"data_dir\":\"$(esc "$DATA")\",\"vault\":\"$(esc "$VAULT")\",\"engine\":\"$(esc "$ENGINE")\t--fast\"}"
  if [ "$STAGE" = saved ]; then
    j '{"id":2,"cmd":"start","title":"Pricing sync","now":true}'
    j '{"id":3,"cmd":"add_people","name":"Anna, Tomas"}'
    j '{"id":4,"cmd":"set_notes","text":"# Pricing\n\n- **Tiers** go live before the holidays\n- ask about the *12-month* minimum\n"}'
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
