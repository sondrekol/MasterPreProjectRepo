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
    where `x` marks operand bits). The dataset is not included in the repository.

## Build

```
cd Algorithm
cargo build --release
```

## Generate results

Requires Python 3 with pandas, and `greadelf` (GNU binutils) on the path. Build the algorithm
first (see above); the script runs `Algorithm/target/release/Algorithm`. Put the dataset in
`ResultGeneration/CustomSet/`, then run:

```
cd ResultGeneration
python3 generate_results.py
```
