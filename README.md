# MasterPreProjectRepo

Code and results for the preproject report on finding call instructions in binaries
from unknown instruction set architectures.

## Contents

- `Algorithm/`: the prototype (Rust). It searches for the call opcode of a fixed-width ISA
  without knowing the ISA.
- `ResultGeneration/`: the script that runs the prototype on every binary in the dataset and
  writes `results.csv`.
  - `CustomSet/<isa>_<source>/`: the dataset, one folder per ISA with the binaries and a
    `metadata.json` label (fixed width, instruction width in bits, call opcode as a bit pattern
    where `x` marks operand bits). The labels are in the repository; the binaries are
    downloaded with `fetch_dataset.py` (see below).
  - `fetch_dataset.py`: downloads the binaries from the
    [Dataset release](https://github.com/sondrekol/MasterPreProjectRepo/releases/tag/Dataset),
    checks the SHA-256 and unpacks them into `CustomSet/`.
  - `make_customset.py`: records how the binaries were made (Debian packages and Bootlin
    builds), and can rebuild them on Linux x86-64. Not needed to reproduce the results.

## Build

```
cd Algorithm
cargo build --release
```

## Get the dataset

Requires Python 3.8 or later; nothing else.

```
cd ResultGeneration
python3 fetch_dataset.py
```

This downloads about 360 MB and unpacks 2148 binaries in 31 ISA folders next to the
`metadata.json` labels.

## Generate results

Requires Python 3 with pandas, and `greadelf` (GNU binutils) on the path. Build the algorithm
first (see above); the script runs `Algorithm/target/release/Algorithm`. Fetch the dataset
(see above), then run:

```
cd ResultGeneration
python3 generate_results.py
```
