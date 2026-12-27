#!/usr/bin/env bash
# machine.sh: what a rented machine does from its first second to its last. start.ps1 gives it to Google as the
# startup script, so it runs as root and needs nothing from the computer that rented it.
#
# It runs each script that appears in the bucket under in/NAME, copies logs and results to out/NAME, and then
# deletes itself: when in/NAME/finish appears, or when nothing has run for a while. Google's timer is the backup.

set -uo pipefail
export PATH=$PATH:/snap/bin

attribute() { curl -sf -H 'Metadata-Flavor: Google' "http://metadata.google.internal/computeMetadata/v1/$1"; }
name=$(attribute instance/name)
zone=$(basename "$(attribute instance/zone)")
project=$(attribute project/project-id)
bucket=$(attribute instance/attributes/bucket)
idle_minutes=$(attribute instance/attributes/idle-minutes)
work=/work
out=gs://$bucket/out/$name

mkdir -p "$work"/{in,logs,done,results}
useradd --create-home --shell /bin/bash builder
chown builder "$work" "$work"/{logs,done,results}

# The jobs run code that was downloaded. They can't ask for this machine's key to the project.
iptables -A OUTPUT -d 169.254.169.254 -p tcp --dport 80 -m owner --uid-owner builder -j REJECT

say() { echo "$(date -u +%H:%M:%S) $*" | tee -a "$work/logs/machine.log"; }

copy() { gcloud storage rsync --recursive --quiet "$1" "$2" > /dev/null 2> "$work/copy.err" || { say "a copy failed"; tail -n 3 "$work/copy.err"; }; }

status() {
  {
    date -u +'%F %T UTC'
    echo "up $(cut -d. -f1 /proc/uptime) s, load $(cut -d' ' -f1-3 /proc/loadavg)"
    free -g | awk '/^Mem/ { print "memory: " $3 " of " $2 " GiB used" }'
    df -BG --output=used,size / | awk 'NR == 2 { print "disk: " $1 " of " $2 " used" }'
    echo "running:$(running)"
    for it in "$work"/done/*; do [ -e "$it" ] && echo "ended: $(basename "$it") with $(cat "$it")"; done
  } > "$work/logs/status"
}

running() {
  local script job
  for script in "$work"/in/*.sh; do
    [ -e "$script" ] || continue
    job=$(basename "$script" .sh)
    [ -e "$work/logs/$job.log" ] && [ ! -e "$work/done/$job" ] && printf ' %s' "$job"
  done
}

start_new() {
  local script job
  for script in "$work"/in/*.sh; do
    [ -e "$script" ] || continue
    job=$(basename "$script" .sh)
    [ -e "$work/logs/$job.log" ] && continue
    say "starting $job"
    sudo -u builder touch "$work/logs/$job.log"
    (
      sudo -u builder -H env IN="$work/in" RESULTS="$work/results" bash "$script" >> "$work/logs/$job.log" 2>&1
      echo $? > "$work/done/$job"
    ) &
  done
}

# join lets its owner's other devices sign in as `builder` over Tailscale, once a single-use key appears in the
# bucket as join/NAME/key. The key is deleted before it is used. Without one, nothing here is reachable.
# Nothing that runs as `builder` can start a connection to those devices, since it may be downloaded code.
join() {
  [ -e /root/joined ] && return
  (umask 077 && gcloud storage cp --quiet "gs://$bucket/join/$name/key" /root/key 2> /dev/null) || return
  gcloud storage rm --quiet "gs://$bucket/join/$name/key" 2> /dev/null
  touch /root/joined
  iptables -A OUTPUT -d 100.64.0.0/10 -m conntrack --ctstate NEW -m owner --uid-owner builder -j REJECT &&
    ip6tables -A OUTPUT -d fd7a:115c:a1e0::/48 -m conntrack --ctstate NEW -m owner --uid-owner builder -j REJECT &&
    curl -fsSL https://pkgs.tailscale.com/stable/ubuntu/noble.noarmor.gpg -o /usr/share/keyrings/tailscale-archive-keyring.gpg &&
    curl -fsSL https://pkgs.tailscale.com/stable/ubuntu/noble.tailscale-keyring.list -o /etc/apt/sources.list.d/tailscale.list &&
    { apt-get update -q && apt-get install -yq tailscale; } >> "$work/logs/packages.log" 2>&1 &&
    tailscale up --auth-key=file:/root/key --hostname="$name" --ssh --accept-routes=false --accept-dns=false > /dev/null 2>&1 &&
    say "joined the owner's network" || say "couldn't join the owner's network"
  rm -f /root/key
}

# Whether somebody is signed in. The machine stays up for them, until Google's timer.
has_visitor() { pgrep -f 'tailscaled be-child' > /dev/null; }

say "installing packages"
export DEBIAN_FRONTEND=noninteractive
{ apt-get update -q && apt-get install -yq --no-install-recommends build-essential git gawk jq time unzip zip zstd python3; } \
  > "$work/logs/packages.log" 2>&1 || say "the packages failed"

say "ready"
idle_since=$SECONDS
while [ ! -e "$work/in/finish" ] || has_visitor; do
  copy "gs://$bucket/in/$name" "$work/in"
  chmod -R a+rX "$work/in"
  start_new
  join
  if [ -n "$(running)" ] || has_visitor; then idle_since=$SECONDS; fi
  status
  copy "$work/logs" "$out/logs"
  copy "$work/results" "$out/results"
  if ((SECONDS - idle_since > idle_minutes * 60)); then say "nothing has run for $idle_minutes minutes"; break; fi
  sleep 10
done

# The last copies. `complete` comes after all of them, so its presence says that nothing is missing.
say "copying the last results"
status
(cd "$work/results" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0r sha256sum > SHA256SUMS)
if gcloud storage rsync --recursive --quiet "$work/results" "$out/results" && copy "$work/logs" "$out/logs"; then
  echo complete | gcloud storage cp --quiet - "$out/complete"
fi

for ((try = 1; try <= 20; try++)); do
  token=$(attribute instance/service-accounts/default/token | jq -r .access_token)
  curl -sf -X DELETE -H "Authorization: Bearer $token" \
    "https://compute.googleapis.com/compute/v1/projects/$project/zones/$zone/instances/$name" > /dev/null && break
  sleep 15
done
