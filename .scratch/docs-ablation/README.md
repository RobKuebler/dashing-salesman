# What each part of `solve` is worth

The numbers behind the table and chart in `docs/solve/index.md`.

- `ablation.patch` lets the environment variable `OFF` switch off parts of the search, prints the number of kicks, and adds an example program. It is not meant to be merged.
- `ablation.py` makes the instances and runs all variants. `results.jsonl` holds the runs.

```bash
git apply .scratch/docs-ablation/ablation.patch
cargo build --release --example ablation -p dashing-salesman
git apply -R .scratch/docs-ablation/ablation.patch
python .scratch/docs-ablation/ablation.py target/release/examples/ablation results.jsonl
```
