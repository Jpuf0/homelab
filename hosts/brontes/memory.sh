# Turn the file into one fact per line, like "brontes: Runs NixOS"
facts() {
  jq -r 'if .type == "relation" then "\(.from) \(.relationType) \(.to)"
    elif (.observations | length) == 0 then .name
    else .name as $name | .observations[] | "\($name): \(.)" end' 2>/dev/null
}
# How it was in some version. There's no file yet in the very first one.
saved() { git show "$1:$(basename "$FILE")" 2>/dev/null || true; }

# Put a version back without changing who owns the file
replace() {
  cat "$1" >"$FILE"
  rm "$1"
}

case "${1:-show}" in
  show)
    everything=$(cat "$FILE" 2>/dev/null | facts)
    echo "${everything:-Nothing yet.}"
    ;;

  edit)
    new=$(mktemp)
    cat "$FILE" >"$new" 2>/dev/null || true
    nano "$new"
    if ! jq -es 'all(.[]; (.type == "entity" and .name and (.observations | type) == "array")
        or (.type == "relation" and .from and .to and .relationType))' "$new" >/dev/null; then
      echo "That isn't quite right, so nothing has changed. Your version is in $new" >&2
      exit 1
    fi
    replace "$new"
    echo "Saved. New chats will use it."
    ;;

  history)
    git log --format='%n%C(yellow)%h%C(reset) %ad%n%b' --date=format:'%d %b %H:%M' "${@:2}"
    ;;

  undo)
    # Go back to how it was before the last change, or before the one you name
    version="${2:-HEAD}"
    if ! git rev-parse -q --verify "$version^" >/dev/null 2>&1; then
      echo "There's nothing to undo. See: memory history" >&2
      exit 1
    fi
    old=$(mktemp)
    saved "$version^" >"$old"
    echo "This will change:"
    diff <(facts <"$FILE" | sort) <(facts <"$old" | sort) | grep '^[<>]' | sed 's/^</-/; s/^>/+/' || true
    replace "$old"
    echo "Done. Run it again to change your mind."
    ;;

  record) # run by memory-history.service
    save() { git -c user.name=memory -c user.email=memory@brontes commit -q "$@"; }
    cd "$GIT_WORK_TREE"
    if [ ! -d "$GIT_DIR/objects" ]; then
      git init -q
      save --allow-empty -m "Start"
    fi
    git add "$FILE"
    git diff --cached --quiet && exit 0
    changes=$(diff <(saved HEAD | facts | sort) <(facts <"$FILE" | sort) | grep '^[<>]' | sed 's/^</-/; s/^>/+/' || true)
    save -m "Memory changed" -m "$changes"
    ;;

  *)
    cat <<'HELP'
See and change what the models remember.

  memory                show everything
  memory edit           change it by hand
  memory history        every change, newest first
  memory undo [id]      go back to before the last change, or before that one
HELP
    ;;
esac
