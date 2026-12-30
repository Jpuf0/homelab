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

# Saved chats only work with the model that made them, so everything uses the loaded one
loaded_model() {
  local id
  id=$(api /models | jq -r 'first(.data[] | select(.status.value == "loaded") | .id) // empty')
  if [ -z "$id" ]; then
    echo "No model is loaded. Try: model list" >&2
    exit 1
  fi
  echo "$id"
}
slots() { api "/slots?autoload=false&model=$(jq -rn --arg m "$1" '$m | @uri')"; }
body() { jq -n --arg model "$1" --arg name "$2" '{model: $model, filename: "\($name).bin"}'; }

need_name() {
  if [[ ! "${1:-}" =~ ^[A-Za-z0-9_-]+$ ]]; then
    echo "Give it a name made of letters, numbers, - or _" >&2
    exit 1
  fi
}

case "${1:-}" in
  save)
    need_name "${2:-}"
    model=$(loaded_model)
    # Default to the chat that was used last
    slot=${3:-$(slots "$model" | jq '[.[] | select(.n_prompt_tokens > 0)] | max_by(.id_task).id')}
    if [ "$slot" = null ]; then
      echo "Every slot is empty, so there's nothing to save." >&2
      exit 1
    fi
    api "/slots/$slot?action=save" -d "$(body "$model" "$2")" |
      jq -r --arg name "$2" '"Saved slot \(.id_slot) as \($name): \(.n_saved) tokens, \(.n_written / 1048576 | floor)MB"'
    ;;
  load)
    need_name "${2:-}"
    if [ ! -f "$dir/$2.bin" ]; then
      echo "There's no saved chat called $2. Try: ctx list" >&2
      exit 1
    fi
    model=$(loaded_model)
    # Default to an empty slot, or else the idle one that was used longest ago
    slot=${3:-$(slots "$model" | jq 'map(select(.is_processing | not)) | min_by(if (.n_prompt_tokens // 0) == 0 then -1 else .id_task end).id')}
    api "/slots/$slot?action=restore" -d "$(body "$model" "$2")" |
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
