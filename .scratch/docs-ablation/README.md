# What each part of `solve` is worth

The numbers behind the table and chart in `docs/solve/background.md`.

- `ablation.patch` lets the environment variable `OFF` switch off parts of the search, prints the number of kicks, and adds an example program. It is not meant to be merged.
- `ablation.py` makes the instances and runs all variants. `results.jsonl` holds the runs.

```bash
git apply .scratch/docs-ablation/ablation.patch
cargo build --release --example ablation -p dashing-salesman
git apply -R .scratch/docs-ablation/ablation.patch
python .scratch/docs-ablation/ablation.py target/release/examples/ablation results.jsonl
```

`trace-*.txt` are single runs on 2027-01-01 that printed the length after each step, on uniform cities of `1000 * np.random.default_rng(0).random((n, 2))`, seed 0, four threads (1k: 5 s, 2k: 10 s, 10k: 10 and 30 s). `docs/solve/index.md` follows the one with 2,000 cities.
