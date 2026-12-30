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
status() { api /models | jq -r --arg m "$1" 'first(.data[] | select(.id == $m) | .status) // {} | if .failed then "failed" else .value // "missing" end'; }
body() { jq -n --arg model "$1" '{model: $model}'; }
need_name() {
  if [ -z "${1:-}" ]; then
    echo "Which model? Try: model list" >&2
    exit 1
  fi
}

# How far along a download is, from llama-server's live event feed
progress() {
  { timeout 5 curl -sN "http://127.0.0.1:8080/models/sse" -H "Authorization: Bearer $key" || true; } |
    sed -un 's/^data: //p' |
    jq -rn --unbuffered --arg m "$1" 'first(inputs | select(.model == $m and .event == "download_progress"))
      | .data.progress | (map(.done) | add) as $done | (map(.total) | add) as $total
      | "\($done / 1e9 * 10 | round / 10) of \($total / 1e9 * 10 | round / 10)GB (\($done * 100 / $total | floor)%)"' 2>/dev/null || true
}

# Follow a download. Ctrl+C only stops watching, the download carries on.
watch_download() {
  while true; do
    case "$(status "$1")" in
      downloading) printf '\r%s     ' "$(progress "$1")" ;;
      unloaded | loaded | loading) printf '\nDownloaded.\n'; return ;;
      *) printf '\nThe download stopped. Run the same command again to carry on.\n' >&2; return 1 ;;
    esac
    sleep 2
  done
}

case "${1:-}" in
  list)
    api "/models?reload=1" | jq -r '.data[] | [.id, (if .status.failed then "failed" else .status.value end)] | @tsv' |
      sort | column -t -s $'\t' -N MODEL,STATUS
    df -h /var/cache | awk 'NR == 2 { print "\n" $4 " free on the SSD" }'
    ;;
  get)
    need_name "${2:-}"
    if [ "$(status "$2")" != downloading ]; then
      api /models -d "$(body "$2")" >/dev/null
      sleep 2
    fi
    echo "You can press Ctrl+C, and it will carry on downloading."
    watch_download "$2"
    ;;
  load)
    need_name "${2:-}"
    api /models/load -d "$(body "$2")" >/dev/null
    echo "Loading $2. Big models take a few minutes."
    sleep 1
    while [ "$(status "$2")" = loading ]; do sleep 2; done
    echo "$2 is now: $(status "$2")"
    ;;
  unload)
    need_name "${2:-}"
    api /models/unload -d "$(body "$2")" >/dev/null && echo "Unloaded $2"
    ;;
  delete)
    need_name "${2:-}"
    api "/models?model=$(jq -rn --arg m "$2" '$m | @uri')" -X DELETE >/dev/null && echo "Deleted $2"
    ;;
  *)
    cat <<'HELP'
Manage the models on this machine. Only one is loaded at a time.

  model list            show every model and which one is loaded
  model get <name>      download one from Hugging Face
  model load <name>     load it, unloading the current one
  model unload <name>   free the GPUs
  model delete <name>   delete it from the SSD

Names look like unsloth/Qwen3-8B-GGUF:Q4_K_M. Look for GGUF models on
https://huggingface.co/models?library=gguf
HELP
    ;;
esac
