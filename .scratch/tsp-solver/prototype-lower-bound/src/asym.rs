//! Copied from `prototype-core-search/src/asym.rs` (ticket 14): cheapest arcs per city, and the assignment problem.
use std::{cmp::Reverse, collections::BinaryHeap};

type Rows = Vec<Vec<(f64, u32)>>;
/// The k cheapest arcs out of and into every city, with prices. Among equal ones a pseudo-random choice: taking the lowest
/// numbers would send all cities to the same few.
pub fn nearest(n: usize, m: &[f64], out: &[f64], into: &[f64], k: usize) -> (Rows, Rows) {
    let (mut r, mut c): (Rows, Rows) = (vec![vec![]; n], vec![vec![]; n]);
    let mix = |a: usize, b: usize| ((a * 0x9E37 + b) as u64).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(29).wrapping_mul(0xBF58476D1CE4E5B9);
    let add = |v: &mut Vec<(f64, u32)>, w: f64, y: usize, x: usize| {
        if v.len() == k { let l = v[k - 1]; if w > l.0 || (w == l.0 && mix(y, x) >= mix(y, l.1 as usize)) { return; } v.pop(); }
        let at = v.partition_point(|e| e.0 < w || (e.0 == w && mix(y, e.1 as usize) <= mix(y, x)));
        v.insert(at, (w, x as u32));
    };
    for i in 0..n { for j in 0..n { if i != j { let w = m[i * n + j] + out[i] + into[j]; add(&mut r[i], w, i, j); add(&mut c[j], w, j, i); } } }
    (r, c)
}

/// Assignment problem on the full matrix, solved on few arcs per city; arcs that turn out too cheap are added until none is
/// left. Returns prices that make every arc cost at least 0, and the bound.
pub fn assignment(n: usize, m: &[f64]) -> (Vec<f64>, Vec<f64>, f64) {
    let big = 3.0 * m.iter().enumerate().filter(|(i, _)| i % (n + 1) != 0).map(|x| *x.1).fold(0.0, f64::max) + 1.0;
    let none = usize::MAX;
    let mut v = vec![f64::INFINITY; n];
    for i in 0..n { for j in 0..n { if i != j { v[j] = v[j].min(m[i * n + j]); } } }
    let (mut arcs, into) = nearest(n, m, &vec![0.0; n], &v.iter().map(|x| -x).collect::<Vec<_>>(), 10.min(n - 1));
    for j in 0..n { for e in into[j].iter().take(5) { arcs[e.1 as usize].push((0.0, j as u32)); } }
    for i in 0..n { arcs[i].sort_unstable_by_key(|e| e.1); arcs[i].dedup_by_key(|e| e.1); for e in &mut arcs[i] { e.0 = m[i * n + e.1 as usize]; } arcs[i].push((big, i as u32)); }
    let mut u: Vec<f64> = (0..n).map(|i| arcs[i].iter().map(|e| e.0 - v[e.1 as usize]).fold(f64::INFINITY, f64::min)).collect();
    let (mut row_of, mut col_of) = (vec![none; n], vec![none; n]);
    let (mut dist, mut pred, mut done) = (vec![f64::INFINITY; n], vec![none; n], vec![false; n]);
    let eps = 1e-9 * big;
    
    loop {

        for i in 0..n { // free arcs first
            if col_of[i] == none && let Some(e) = arcs[i].iter().find(|e| row_of[e.1 as usize] == none && e.0 - u[i] - v[e.1 as usize] <= eps) { col_of[i] = e.1 as usize; row_of[e.1 as usize] = i; }
        }
        for s in 0..n {
            if col_of[s] != none { continue; }

            let (mut i, mut base, mut seen) = (s, 0.0, vec![]);
            let mut heap = BinaryHeap::new();
            let last = loop {
                for &(c, j) in &arcs[i] {
                    let j = j as usize;
                    let nd = base + (c - u[i] - v[j]).max(0.0);
                    if nd < dist[j] { if dist[j].is_infinite() { seen.push(j); } dist[j] = nd; pred[j] = i; heap.push(Reverse((nd.to_bits(), j))); } // order of bits = order of values for costs >= 0
                }
                let j = loop { let Reverse((_, j)) = heap.pop().unwrap(); if !done[j] { break j; } };
                done[j] = true;
                if row_of[j] == none { break j; }
                i = row_of[j]; base = dist[j];
            };
            let delta = dist[last];
            for &j in &seen { if done[j] && j != last { v[j] += dist[j] - delta; u[row_of[j]] += delta - dist[j]; } }
            u[s] += delta;
            let mut j = last;
            loop { let i = pred[j]; row_of[j] = i; std::mem::swap(&mut col_of[i], &mut j); if i == s { break; } }
            for j in seen { dist[j] = f64::INFINITY; done[j] = false; }
        }
        let mut changed = false;
        for i in 0..n {
            let mut bad: Vec<(f64, u32)> = (0..n).filter(|&j| j != i).map(|j| (m[i * n + j] - v[j] - u[i], j as u32)).filter(|e| e.0 < -eps).collect();
            if bad.is_empty() { continue; }
            bad.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            u[i] += bad[0].0;
            for e in bad.iter().take(4) { arcs[i].push((m[i * n + e.1 as usize], e.1)); }
            row_of[col_of[i]] = none; col_of[i] = none;
            changed = true;
        }
        if !changed { break; }
    }
    let bound = u.iter().sum::<f64>() + v.iter().sum::<f64>();
    (u.iter().map(|x| -x).collect(), v.iter().map(|x| -x).collect(), bound)
}

