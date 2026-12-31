# See tidy.nix for the settings. Runs as agent, so it can only delete the models' own files.
cd /home/agent
mkdir -p keep
now=$(date +%s)

free_gb() { df --output=avail -BG . | tail -n 1 | tr -dc 0-9; }
low() { [ "$(free_gb)" -lt "$LOW_SPACE_GB" ]; }

# Everything at the top of the home folder except ~/keep, longest untouched first.
# Each line is: <when anything inside last changed> <name>
by_age() {
  find . -mindepth 1 -maxdepth 1 ! -name keep -print0 |
    while IFS= read -r -d "" item; do
      changed=$(find "$item" -printf '%C@\n' 2>/dev/null | sort -n | tail -n 1)
      printf '%s %s\0' "${changed%.*}" "$item"
    done | sort -zn
}

delete() {
  echo "Deleting $1: $2"
  chmod -R u+w -- "$1" 2>/dev/null || true
  rm -rf -- "$1"
}

# ZFS takes a few seconds to count deleted files as free space. Without waiting, it would
# still look full, and we'd delete far too much.
wait_for_space() {
  sync
  sleep 10
}

mapfile -d "" -t items < <(by_age)
for entry in "${items[@]}"; do
  read -r changed item <<<"$entry"
  days=$(((now - changed) / 86400))
  if [ "$days" -ge "$MAX_AGE_DAYS" ]; then
    delete "$item" "untouched for $days days"
    wait_for_space
  fi
done

if low; then
  echo "Only $(free_gb)GB free, so clearing out borrowed packages"
  nix store gc 2>&1 | tail -n 1
  wait_for_space
fi

# Still low? Hidden folders first, as they're nearly all caches, then the oldest projects.
# Leave anything from the last day, as it's probably still being worked on.
for kind in cache project; do
  for entry in "${items[@]}"; do
    read -r changed item <<<"$entry"
    case "$item" in ./.*) this=cache ;; *) this=project ;; esac
    today=$((now - changed < 86400))
    if low && [ -e "$item" ] && [ "$this" = "$kind" ] && { [ "$kind" = cache ] || [ "$today" = 0 ]; }; then
      delete "$item" "running out of space"
      wait_for_space
    fi
  done
done

if low; then
  echo "Still only $(free_gb)GB free, but everything left is from today or in ~/keep"
fi
