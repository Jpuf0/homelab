# Writes rig.prom for the node exporter to pick up. Runs every 15 seconds.
key=$(cat /var/lib/secrets/llama-api-key)
api() { curl -s -m 8 "http://127.0.0.1:8080$1" -H "Authorization: Bearer $key" "${@:2}"; }

{
  # llama-server: its own metrics, labelled with whichever model is loaded
  model=$(api /models | jq -r 'first(.data[] | select(.status.value == "loaded") | .id) // empty' 2>/dev/null || true)
  if [ -n "$model" ]; then
    echo 'llama_model_loaded{model="'"$model"'"} 1'
    api /metrics --get --data-urlencode "model=$model" -d autoload=false |
      awk -v model="$model" '/^llamacpp:[a-z_]+ / { print $1 "{model=\"" model "\"} " $2 }' || true
  fi

  # GPUs the motherboard can see, whether or not the driver can use them
  seen=0
  for device in /sys/bus/pci/devices/*; do
    [ "$(cat "$device/vendor" "$device/class" | tr '\n' ' ')" = "0x10de 0x030000 " ] && seen=$((seen + 1))
  done
  echo "rig_gpus_detected $seen"

  # Connection errors between each GPU and the motherboard. These should stay at 0.
  timeout 10 nvidia-smi -q | awk '
    /^GPU / { gpu = tolower(substr($2, 10)) }
    /Replays Since Reset/ { print "rig_gpu_link_errors{bus=\"" gpu "\"} " $NF }' || true

  # Motherboard voltages, read straight from its IT8686E sensor chip (read only)
  row=$(isadump -y 0xa45 0xa46 | sed -n 's/^20: //p' || true)
  if [ -n "$row" ]; then
    read -r _ v33 v12 v5 _ <<<"$row"
    echo "rig_volts{rail=\"3.3V\"} $(awk "BEGIN { print $((16#$v33)) * 0.01985 }")"
    echo "rig_volts{rail=\"12V\"} $(awk "BEGIN { print $((16#$v12)) * 0.072 }")"
    echo "rig_volts{rail=\"5V\"} $(awk "BEGIN { print $((16#$v5)) * 0.03 }")"
  fi
} >rig.prom.new
mv rig.prom.new rig.prom # swap it in whole, so nothing reads a half-written file
