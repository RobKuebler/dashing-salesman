#!/usr/bin/env bash
# Rebuild the benchmark folder `work/` (Git-ignored). Then: work/venv/bin/python bench.py pilot|run|report
#
# Licences: LKH is for academic and non-commercial use, Concorde (linkern) for academic research.
# Obtain them only if that covers your use. Never commit or ship them, or the instance files.
#
# Used on 2026-12-22: Fedora 45, gcc 16.2.1, Python 3.14.9, fast-tsp 0.2.3, ortools 9.15.6755, numpy 2.5.5.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p work/{dl,lkh,concorde,codes,big,atsp,real,inst}
cd work

D=http://dimacs.rutgers.edu/archive/Challenges/TSP
W=https://www.math.uwaterloo.ca/tsp
get() { [ -f "dl/$1" ] || curl -sSfL -o "dl/$1" "$2"; }
get LKH-2.0.11.tgz "http://web.archive.org/web/20251030153648id_/http://webhotel4.ruc.dk/~keld/research/LKH/LKH-2.0.11.tgz"
get co031219.tgz $W/concorde/downloads/codes/src/co031219.tgz
get big.tar $D/big.tar
get codes.tar $D/codes.tar
get atsp.tar.gz $D/atsp.tar.gz
get realfiles.tar.gz $D/realfiles.tar.gz
get xmc10150.tsp $W/vlsi/xmc10150.tsp
# Pages with the reference tour lengths copied into bench.py
get opts.html $D/opts.html
get vlsi.html $W/vlsi/summary.html
get lkh_dimacs.html "http://web.archive.org/web/2026id_/http://webhotel4.ruc.dk/~keld/research/LKH/DIMACS_results.html"
(cd dl && sha256sum -c --ignore-missing ../../SHA256SUMS)

tar xzf dl/LKH-2.0.11.tgz -C lkh
tar xzf dl/co031219.tgz -C concorde
tar xf dl/big.tar -C big
tar xf dl/codes.tar -C codes
tar xzf dl/atsp.tar.gz -C atsp
tar xzf dl/realfiles.tar.gz -C real

uv venv -q --allow-existing -p 3.14 venv
uv pip install -q -p venv/bin/python fast-tsp==0.2.3 ortools==9.15.6755 numpy==2.5.5

sed -i 's/-O3/-O3 -march=native/' lkh/LKH-2.0.11/SRC/Makefile
make -C lkh/LKH-2.0.11

# linkern needs no linear programming library. h_addr is gone from current headers.
(cd concorde/concorde
 sed -i 's/->h_addr\b/->h_addr_list[0]/' UTIL/safe_io.c
 CC=gcc CFLAGS="-O3 -march=native -std=gnu89 -fcommon -w" ./configure --host=x86_64-linux-gnu
 make -C LINKERN)

# The generators' getline clashes with the C library's.
(cd codes
 sed -i 's/\bgetline\b/dimacs_getline/g' ./*.c ./*.h
 make CFLAGS="-O2 -std=gnu89 -w")
make -C atsp/atspgens CFLAGS="-O2 -std=gnu89 -w"

for i in pcb3038 fnl4461 d18512 pla85900; do zcat big/$i.tsp.gz > inst/$i.tsp; done
cp dl/xmc10150.tsp inst/
# These programs return a random exit code even on success; the checksums below decide.
gen() { local out=$1; shift; "$@" > "$out" || true; }
gen inst/E10k.0.tsp codes/portgen 10000 10000
gen inst/C10k.0.tsp codes/portcgen 10000 10000
gen inst/E31k.0.tsp codes/portgen 31623 31623
gen inst/C31k.0.tsp codes/portcgen 31623 31623
gen inst/E100k.0.tsp codes/portgen 100000 100000
gen inst/C100k.0.tsp codes/portcgen 100000 100000
A=atsp/atspgens
gen inst/rtilt1000.20.mat $A/rtiltgen 1000 20 1 0 2 1000000
gen inst/disk1000.20.mat $A/diskgen 1000 20 10 10.0000 1000000
gen inst/shop1000.20.mat $A/shopgen 1000 20 50 1000 1.000
gen inst/super1000.20.mat $A/supergen 1000 20 20 2
cp real/forftp/ftv170 inst/ftv170.mat
cp real/forftp/rbg443 inst/rbg443.mat
(cd inst && sha256sum -c ../../INSTANCES.sha256)
