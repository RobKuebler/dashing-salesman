#!/usr/bin/env bash
# Rebuild the benchmark folder `work/` (Git-ignored). Then: work/venv/bin/python bench.py pilot|run|report
#
# Licences: LKH is for academic and non-commercial use, Concorde (linkern) for academic research.
# Obtain them only if that covers your use. Never commit or ship them, or the instance files.
#
# Used on 2026-12-22: Fedora 45, gcc 16.2.1, Python 3.14.9, fast-tsp 0.2.3, ortools 9.15.6755, numpy 2.5.5.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p work/{dl,lkh,concorde,codes,big,atsp,real,inst,exact}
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
TSPLIB="bays29 berlin52 bier127 brazil58 ch130 ch150 d198 dantzig42 eil51 eil76 eil101 fri26 gr17 gr21 gr24 gr48 hk48
  kroA100 kroB100 kroC100 kroD100 kroE100 kroA150 kroB150 kroA200 kroB200 lin105 pr76 pr107 pr124 pr136 pr144 pr152
  rat99 rat195 rd100 si175 st70 swiss42 u159"
for i in $TSPLIB; do get $i.tsp.gz https://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/tsp/$i.tsp.gz; done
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
 make CFLAGS="-O2 -std=gnu89 -w"
 # portcgen puts 100 cities in a cluster, too many for the small instances of the exact gate.
 sed 's/^#define CLUSTERFACTOR 100$/#define CLUSTERFACTOR 10/' portcgen.c > portcgen10.c
 gcc -O2 -std=gnu89 -w portcgen10.c -o portcgen10 -lm)
make -C atsp/atspgens CFLAGS="-O2 -std=gnu89 -w"

for i in pcb3038 fnl4461 d18512 pla33810 pla85900; do zcat big/$i.tsp.gz > inst/$i.tsp; done
cp dl/xmc10150.tsp inst/
# These programs return a random exit code even on success; the checksums below decide.
gen() { local out=$1; shift; "$@" > "$out" || true; }
gen inst/E10k.0.tsp codes/portgen 10000 10000
gen inst/C10k.0.tsp codes/portcgen 10000 10000
gen inst/E31k.0.tsp codes/portgen 31623 31623
gen inst/C31k.0.tsp codes/portcgen 31623 31623
gen inst/E100k.0.tsp codes/portgen 100000 100000
gen inst/C100k.0.tsp codes/portcgen 100000 100000
for s in {601..611}; do
  gen inst/C10k.$s.tsp codes/portcgen 10000 $s
  gen inst/C31k.$s.tsp codes/portcgen 31623 $s
  gen inst/C100k.$s.tsp codes/portcgen 100000 $s
done
for s in {601..612}; do
  venv/bin/python ../circuit.py 3000 $s grid > inst/G3k.$s.tsp
  venv/bin/python ../circuit.py 10000 $s grid > inst/G10k.$s.tsp
done
A=atsp/atspgens
gen inst/rtilt1000.20.mat $A/rtiltgen 1000 20 1 0 2 1000000
gen inst/disk1000.20.mat $A/diskgen 1000 20 10 10.0000 1000000
gen inst/shop1000.20.mat $A/shopgen 1000 20 50 1000 1.000
gen inst/super1000.20.mat $A/supergen 1000 20 20 2
for s in 20 {23..33}; do gen inst/stilt1000.$s.mat $A/stiltgen 1000 $s 2 1 4 1000000; done
cp real/forftp/code253 inst/code253.mat
cp real/forftp/ftv170 inst/ftv170.mat
cp real/forftp/rbg443 inst/rbg443.mat
(cd inst && sha256sum -c ../../INSTANCES.sha256)

# The exact gate's 143 instances. exact.tsv lists them with their reference costs and where those come from.
for i in {50,75,150}.{3,4,5} 100.{3,4,5,6} 200.{3,4}; do
  a="${i%.*} ${i#*.}"  # cities and seed
  gen exact/E$i.tsp codes/portgen $a
  gen exact/C$i.tsp codes/portcgen10 $a
  gen codes/M$i.tsp codes/portmgen $a
  venv/bin/python ../matrix.py codes/M$i.tsp > exact/M$i.mat
done
for s in 1 2; do
  gen exact/amat100.$s.mat $A/amatgen 100 $s 1000000
  gen exact/tmat100.$s.mat $A/tmatgen 100 $s 1000000
  gen exact/rtilt100.$s.mat $A/rtiltgen 100 $s 1 0 2 1000000
  gen exact/stilt100.$s.mat $A/stiltgen 100 $s 2 1 4 1000000
  gen exact/crane100.$s.mat $A/cranegen 100 $s 10 1000000
  gen exact/disk100.$s.mat $A/diskgen 100 $s 10 10.0000 1000000
  gen exact/coin100.$s.mat $A/coingen 100 $s 100 10
  gen exact/shop100.$s.mat $A/shopgen 100 $s 50 1000 1.000
  gen exact/super100.$s.mat $A/supergen 100 $s 20 2
done
for i in atex{1,3,4,5} br17 code{198,253} dc{112,126,134,176,188} ft{53,70} ftv{33,35,38,44,47,55,64,70} ftv{90..170..10} \
  kro124p p43 rbg{323,358,403,443} ry48p td100.1 td316.10; do cp real/forftp/$i exact/$i.mat; done
for i in $TSPLIB; do
  zcat dl/$i.tsp.gz > exact/$i.tsp
  if grep -q EXPLICIT exact/$i.tsp; then venv/bin/python ../matrix.py exact/$i.tsp > exact/$i.mat; rm exact/$i.tsp; fi
done
(cd exact && sha256sum -c --quiet ../../EXACT.sha256)
