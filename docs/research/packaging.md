# Packaging the Rust solver for Python

Checked on 2026-12-22 against official docs, changelogs and release metadata. Nothing here was built: maturin is not installed and no crates were downloaded. Items marked **[design]** are our proposals; items marked **[unverified]** still need a test.

## 1. Versions and ABI

| Tool | Current | Relevant facts |
|---|---|---|
| PyO3 | [0.30.1, 2026-10-14](https://crates.io/api/v1/crates/pyo3/0.30.1) | [Python 3.15.0 final supported, 3.8 dropped, minimum Rust 1.85](https://github.com/PyO3/pyo3/blob/v0.30.1/CHANGELOG.md) |
| rust-numpy | [0.30.0, 2026-10-15](https://crates.io/api/v1/crates/numpy/0.30.0) | [Needs PyO3 0.30 and Rust 1.85; adds abi3t support](https://github.com/PyO3/rust-numpy/blob/v0.30.0/CHANGELOG.md) |
| maturin | [1.17.0, 2026-12-22 (today)](https://pypi.org/project/maturin/1.17.0/) | [abi3t since 1.14.0; follow-up fixes in 1.14.1, 1.15.0 and 1.16.0](https://github.com/PyO3/maturin/blob/v1.17.0/Changelog.md) |
| NumPy | [2.5.5](https://pypi.org/project/numpy/2.5.5/) | Needs Python >= 3.12; has wheels for 3.15 and 3.15t |

Use `maturin>=1.16,<2`. 1.16.0 fixed the [stable-ABI file names for Python 3.15](https://github.com/PyO3/maturin/pull/3305).

There are two stable ABIs, and [PyO3 supports both](https://github.com/PyO3/pyo3/blob/v0.30.1/guide/src/features.md):

- **`abi3`**: one wheel for a minimum Python version and everything newer, but only on normal (GIL) builds.
- **`abi3t`**: one wheel for Python 3.15 and newer, on both GIL and free-threaded builds. [PEP 803](https://peps.python.org/pep-0803/) is final.

PyO3's [free-threading page](https://github.com/PyO3/pyo3/blob/v0.30.1/guide/src/free-threading.md) still says free-threaded builds have no stable ABI. That text is out of date: PEP 803, the PyO3 feature reference and maturin all contradict it.

[maturin picks one stable ABI per build](https://github.com/PyO3/maturin/blob/v1.17.0/guide/src/bindings.md), so each platform needs one run per wheel:

| Wheel | Covers | Build with |
|---|---|---|
| `cp311-abi3` | GIL Python 3.11+ | `-i python3.11` |
| `cp315-abi3.abi3t` | Python 3.15+, GIL and free-threaded | `-i python3.15t` |
| `cp314-cp314t` (optional) | free-threaded 3.14 only | `-i python3.14t` |

The pip 26.1.2 on the dev machine generates `abi3t` tags for free-threaded interpreters (read from its bundled `packaging/tags.py`). Older pip versions were not checked.

PyO3 [assumes modules are thread-safe by default since 0.28](https://github.com/PyO3/pyo3/blob/v0.30.1/guide/src/free-threading.md), so free-threading needs no opt-in. Our own `unsafe` code must justify that.

**Python floor.** With `abi3`, a lower floor adds no wheels.

- 3.11 is the [oldest version still supported upstream](https://devguide.python.org/versions/) (until 2027-10). 3.10 has reached end of life, although maturin's examples still use it.
- 3.12 is what current NumPy requires. Python 3.11 users get an older NumPy, such as [2.4.0](https://pypi.org/project/numpy/2.4.0/).
- 3.13 is what [SPEC 0](https://scientific-python.org/specs/spec-0000/) implies: drop a version three years after release, and 3.12 came out in October 2023.

Recommended: 3.11.

**rust-numpy with `abi3`.** Its [CI tests `abi3t`](https://github.com/PyO3/rust-numpy/blob/v0.30.0/.github/workflows/ci.yml), but we found no explicit statement that plain `abi3` works. Our plan depends on it **[unverified]**; test this first.

**Speed cost of `abi3`.** The stable ABI limits calls into Python. A solve makes almost none, so the cost should be negligible **[unverified]**.

## 2. NumPy input

- rust-numpy [needs NumPy installed](https://github.com/PyO3/rust-numpy/blob/v0.30.0/README.md), so `pyproject.toml` must list `numpy` as a dependency. Since 0.29 it [targets NumPy's v2 ABI and still runs with v1](https://github.com/PyO3/rust-numpy/blob/v0.30.0/CHANGELOG.md), so one wheel can serve both. The minimum version is open.
- `PyReadonlyArray::as_slice()` gives a [`&[T]` without copying](https://github.com/PyO3/rust-numpy/blob/v0.30.0/src/borrow/mod.rs) and fails if the array is not contiguous.
- **Trap:** its contiguity check [accepts row-major and column-major arrays alike](https://github.com/PyO3/rust-numpy/blob/v0.30.0/src/untyped_array.rs). A column-major `(n, 2)` array would have its coordinates scrambled, and a column-major asymmetric matrix would be silently transposed. Check `is_c_contiguous()` and copy to row-major otherwise.
- [`PyArrayLike`](https://github.com/PyO3/rust-numpy/blob/v0.30.0/src/array_like.rs) also accepts lists. Its `AllowTypeChange` mode casts dtypes and can lose precision.
- The borrow [stays active after the GIL is released, but cannot stop Python threads from modifying the array](https://github.com/PyO3/rust-numpy/blob/v0.30.0/src/borrow/mod.rs). Changing the data mid-solve breaks Rust's aliasing rules, which is undefined behaviour.

**[design]** Copy coordinates: 100,000 cities as `f64` pairs are 1.6 MB, and the solver will probably reorder them anyway. Zero-copy only matters for matrices:

| Cities | Full `f64` matrix |
|---|---|
| 1,000 | 8 MB |
| 10,000 | 800 MB |
| 100,000 | 80 GB |

For matrices, borrow and document "do not modify during the solve".

## 3. Releasing the GIL and Ctrl-C

- [`Python::detach`](https://docs.rs/pyo3/0.30.1/pyo3/marker/struct.Python.html#method.detach) releases the GIL. It was [called `allow_threads` before 0.26](https://github.com/PyO3/pyo3/blob/v0.30.1/CHANGELOG.md). It is needed on free-threaded builds too, where a long attached call [stalls other threads](https://github.com/PyO3/pyo3/blob/v0.30.1/guide/src/free-threading.md).
- Python objects cannot enter the closure. Take the slice first, then move the slice in.
- Ctrl-C [only sets a flag](https://github.com/PyO3/pyo3/blob/v0.30.1/guide/src/faq.md); Rust must call `check_signals`. That needs an attached thread, and [does nothing outside the main thread](https://docs.rs/pyo3/0.30.1/pyo3/marker/struct.Python.html#method.check_signals).
- A Rust panic becomes a Python [`PanicException`](https://docs.rs/pyo3/0.30.1/pyo3/panic/struct.PanicException.html). Keep `panic = "unwind"`, because [`abort` ends the process](https://doc.rust-lang.org/cargo/reference/profiles.html#panic).

**[design]** The core crate knows nothing about Python: it reads a deadline and an `AtomicBool` stop flag every so many steps. The binding runs the solve on a scoped worker thread. The calling thread repeats: detached, wait up to about 50 ms for the result (a channel `recv_timeout`, which wakes as soon as the worker finishes, so small solves are not delayed), then call `check_signals`. On an error it sets the stop flag, joins the worker while detached, and returns the error. The search never touches the GIL.

If Python calls the solver from a non-main thread, Ctrl-C cannot stop it; the time budget still does.

## 4. CPU features

Default features per target, from `rustc 1.100.1 --print cfg --target ...`:

| Target | Baseline |
|---|---|
| Linux x86-64 | SSE2 only |
| macOS x86-64 | up to SSE4.1 |
| Linux ARM64 | NEON |
| macOS ARM64 | NEON plus many extensions |

So only x86-64 has much to gain from runtime detection.

- [`target-cpu=native`](https://doc.rust-lang.org/rustc/codegen-options/index.html#target-cpu) targets the build machine, and running unsupported instructions is [undefined behaviour](https://doc.rust-lang.org/1.100.0/reference/attributes/codegen.html#the-target_feature-attribute). Never publish such a wheel.
- The portable route is `#[target_feature(enable = "avx2,fma")]` plus [`is_x86_feature_detected!`](https://doc.rust-lang.org/std/macro.is_x86_feature_detected.html). [NumPy also uses a low baseline with runtime dispatch](https://github.com/numpy/numpy/blob/main/doc/source/reference/simd/build-options.rst).
- [Limits in Rust 1.100](https://doc.rust-lang.org/1.100.0/reference/attributes/codegen.html#the-target_feature-attribute): such functions are not inlined into callers lacking the feature, cannot be safe trait methods, do not implement `Fn`, and cannot be `#[inline(always)]`. The last limit is [lifted in 1.101](https://github.com/rust-lang/rust/blob/main/RELEASES.md), dated 2026-12-24.
- [Wheel variants](https://peps.python.org/pep-0825/) could one day let pip choose an AVX2 wheel. PEP 825 is only provisional and covers the file format; its parent [PEP 817](https://peps.python.org/pep-0817/) is a draft. Not usable for version one.

**[design]** Start with the plain baseline. If a prototype shows a real AVX2 gain, dispatch once per solve, at the entry to the search or to a batch distance kernel. Never dispatch inside `next`, `prev`, `between` or `reverse`: those must inline. Whether they fully inline into an AVX2 entry function is **[unverified]**; check the assembly.

**Benchmarks.** Install the release wheel into a clean virtual environment and benchmark that. Make sure neither `RUSTFLAGS` nor `.cargo/config.toml` sets `native`. On Python 3.15, pip prefers the `cp315-abi3.abi3t` wheel to the `cp311-abi3` one, so that is the build the dev machine will measure. maturin supports [profile-guided optimisation](https://github.com/PyO3/maturin/blob/v1.17.0/guide/src/distribution.md) (`--pgo`); if we benchmark with it, the published wheels must use it too.

## 5. Building and publishing

| Platform | GitHub runner | Notes |
|---|---|---|
| Linux x86-64 | `ubuntu-latest` | manylinux 2_17 |
| Linux ARM64 | `ubuntu-24.04-arm` | manylinux 2_17 |
| macOS ARM64 | `macos-latest` | macOS 11+ |
| Windows x86-64 | `windows-latest` | |
| macOS x86-64 (optional) | `macos-15-intel` | [Rust Tier 2](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html) |

- Runner names come from the [runner image list](https://github.com/actions/runner-images). Standard runners are [free for public repositories](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
- Rust needs [glibc 2.17 or newer](https://doc.rust-lang.org/rustc/platform-support.html), so manylinux 2_17 (also called manylinux2014) is the widest choice. Its [CentOS 7 base is end of life](https://github.com/pypa/manylinux); 2_28 is the fallback if the image causes trouble. The manylinux images include Python 3.15t. NumPy 2.5.5's own wheels need glibc 2.27 or newer, so 2_17 only helps users on an older NumPy.
- [maturin-action](https://github.com/PyO3/maturin-action) handles the manylinux containers. Its docs advise pinning the action and maturin versions, setting `manylinux` explicitly, and using `--compatibility pypi`.
- [`maturin generate-ci github`](https://github.com/PyO3/maturin/blob/v1.17.0/guide/src/distribution.md) writes a starting workflow. Setting `trusted-publishing = true` avoids storing a PyPI token. Add the separate `abi3t` build by hand, since one run yields one stable ABI.
- Trusted publishing [does not work from a reusable workflow](https://github.com/pypa/gh-action-pypi-publish), so keep the publish job in a normal one.
- Also publish a source distribution. It covers other platforms and free-threaded 3.14, but those users need a Rust compiler.

## Recommendation

1. Use PyO3 0.30, rust-numpy 0.30 and maturin 1.16+, with a pure-Rust core crate and a thin binding crate.
2. Set `features = ["abi3-py311", "abi3t-py315"]`. Ship two wheels per platform plus a source distribution, and skip `cp314t` unless someone asks.
3. Start with four platforms: Linux x86-64 and ARM64, macOS ARM64, Windows x86-64.
4. Copy coordinates. Borrow row-major matrices and copy any other layout.
5. Run the solve on a worker thread with a stop flag, while the calling thread checks for Ctrl-C.
6. Ship baseline wheels. Add AVX2 dispatch at the solve entry only if a measurement justifies it.
7. Benchmark only the wheel users would install.
8. Publish from GitHub Actions with trusted publishing.

First check when building starts: compile a minimal module with both ABI features, then confirm the wheel tags, that rust-numpy works with plain `abi3`, the NumPy borrow across `detach`, and Ctrl-C.
