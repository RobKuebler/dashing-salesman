#!/usr/bin/env bash
# Microseconds per local kick (with the route kick before it if there are long edges) of two commits on symmetric round
# trips. Both run in turn, three times, on one core; the fastest counts. Nothing else may run at the same time.
#
#   time_per_kick.sh BEFORE AFTER WORKDIR FILE.tsp ...
#
# Each file is solved as coordinates and as a matrix of about 3,000 of its cities, in fixed-kicks mode, and both commits
# have to return the same tours. KICKS (default 100000) sets the length and CORE (default 2) the core. WORKDIR should not
# be in /tmp. PROFILE= gives debug builds, to try the script.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
before=$1 after=$2 work=$(mkdir -p "$3" && cd "$3" && pwd)
shift 3
export FILES="$*" KICKS=${KICKS:-100000}
declare -A commit=([before]=$before [after]=$after)
for v in before after; do
  rm -rf "${work:?}/$v" && mkdir "$work/$v" && git -C "$here/../../.." archive "${commit[$v]}" | tar x -C "$work/$v"
  cp "$here/time_per_kick.rs" "$work/$v/dashing-salesman/src/tests/"
  echo "mod time_per_kick;" >> "$work/$v/dashing-salesman/src/tests/mod.rs"
  (cd "$work/$v" && CARGO_TARGET_DIR="$work/target-$v" cargo test -j1 ${PROFILE---release} --locked -p dashing-salesman \
     --lib --no-run --message-format=json) | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4 > "$work/$v.path"
done
rm -f "$work/times.txt"
for round in 1 2 3; do for v in before after; do
  taskset -c "${CORE:-2}" "$(cat "$work/$v.path")" --ignored --nocapture time_per_kick |
    grep -o 'TIME .*' | sed "s/^TIME/$v/" | tee -a "$work/times.txt" >&2
done; done
python3 -I - "$work/times.txt" <<'P'
import sys
best, tours = {}, {}
for line in open(sys.argv[1]):
    version, file, kind, tour, time = line.split()
    key = (file, kind)
    tours.setdefault(key, set()).add(tour)
    best[version, key] = min(best.get((version, key), 1e99), float(time))
print("\ninstance, kind, microseconds before, after, difference, same tour")
for key in tours:
    a, b = best["before", key], best["after", key]
    print(*key, f"{a:.2f} {b:.2f} {100 * (b / a - 1):+.1f}%", len(tours[key]) == 1)
P
