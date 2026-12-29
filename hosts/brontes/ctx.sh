dir=/var/lib/llama-cpp/contexts
key=$(cat /var/lib/secrets/llama-api-key)

api() {
  local out
  out=$(curl -sS "http://127.0.0.1:8080$1" -H "Authorization: Bearer $key" \
    -H "Content-Type: application/json" "${@:2}")
  if message=$(jq -er '.error.message?' <<<"$out" 2>/dev/null); then
    echo "llama-server said: $message" >&2
    exit 1
  fi
  echo "$out"
}

need_name() {
  if [[ ! "${1:-}" =~ ^[A-Za-z0-9_-]+$ ]]; then
    echo "Give it a name made of letters, numbers, - or _" >&2
    exit 1
  fi
}

case "${1:-}" in
  save)
    need_name "${2:-}"
    # Default to the chat that was used last
    slot=${3:-$(api /slots | jq '[.[] | select(.n_prompt_tokens > 0)] | max_by(.id_task).id')}
    if [ "$slot" = null ]; then
      echo "Every slot is empty, so there's nothing to save." >&2
      exit 1
    fi
    api "/slots/$slot?action=save" -d "{\"filename\":\"$2.bin\"}" |
      jq -r --arg name "$2" '"Saved slot \(.id_slot) as \($name): \(.n_saved) tokens, \(.n_written / 1048576 | floor)MB"'
    ;;
  load)
    need_name "${2:-}"
    if [ ! -f "$dir/$2.bin" ]; then
      echo "There's no saved chat called $2. Try: ctx list" >&2
      exit 1
    fi
    # Default to an empty slot, or else the idle one that was used longest ago
    slot=${3:-$(api /slots | jq 'map(select(.is_processing | not)) | min_by(if (.n_prompt_tokens // 0) == 0 then -1 else .id_task end).id')}
    api "/slots/$slot?action=restore" -d "{\"filename\":\"$2.bin\"}" |
      jq -r --arg name "$2" '"Loaded \($name) into slot \(.id_slot): \(.n_restored) tokens"'
    ;;
  list)
    find "$dir" -name '*.bin' -printf '%f\t%kK\t%TY-%Tm-%Td %TH:%TM\n' | sed 's/\.bin\t/\t/' | sort |
      numfmt --from=iec --to=iec --field=2 --delimiter=$'\t' | column -t -s $'\t' -N NAME,SIZE,SAVED
    ;;
  delete)
    need_name "${2:-}"
    rm -- "$dir/$2.bin" && echo "Deleted $2"
    ;;
  *)
    cat <<'HELP'
Save a chat's context to the SSD, and load it back later without re-reading it.

  ctx save <name> [slot]   save a chat (default: the one used last)
  ctx load <name> [slot]   load it back (default: an empty slot)
  ctx list                 show saved chats
  ctx delete <name>        delete one

Slot numbers are the ones on the argus dashboard.
HELP
    ;;
esac
