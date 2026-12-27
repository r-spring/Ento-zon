#!/usr/bin/env bash
# rehearse.sh: a job that stands in for the long build. It checks what the real jobs rely on, for a few cents.

set -euo pipefail

echo "user $(id -un), $(nproc) processors"
for tool in gcc git gawk jq zstd /usr/bin/time; do command -v "$tool"; done
grep -qw avx2 /proc/cpuinfo && echo "has AVX2"
curl -sfI https://github.com/anthropics/rattle > /dev/null && echo "reaches GitHub"
if curl -s --max-time 5 -H 'Metadata-Flavor: Google' \
  http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/token | grep -q access_token; then
  echo "error: a job can read the machine's key" >&2
  exit 1
fi
echo "can't read the machine's key"

head -c 50000000 /dev/urandom > "$RESULTS/sample"
sleep 45
echo "the stand-in is done"
