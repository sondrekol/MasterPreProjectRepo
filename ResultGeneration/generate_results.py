import re
import subprocess
import json
from pathlib import Path
import pandas as pd


algo_path = str(Path(__file__).resolve().parent.parent / "Algorithm" / "target" / "release" / "Algorithm")

def run_algorithm(path, address, offset, size, fixed_width):
    print(path)
    if not fixed_width:
        return None
    results = subprocess.run([algo_path, "--path", path, "--start-address", address, "--offset", offset, "--code-size", size, "--fixed-width", str(fixed_width), "--call-opcode-len", "2-12"], capture_output=True, text=True)
    print(results.stderr)

    lines = results.stdout.strip().splitlines()
    if results.returncode != 0 or not lines:
        return None
    best = lines[-1]
    m = re.search(r"call_opcode=([01]+) .* addr_resolver=(\S+) endian=(\S+) score=(\S+)", best)
    if m is None:
        return None
    return (m.group(1), m.group(2), m.group(3), m.group(4))


def read_binary_metadata(path):
    result = subprocess.run(["greadelf", "-S", "-W", path], capture_output=True, text=True)
    result = subprocess.run(["grep", ".text"], input=result.stdout, capture_output=True, text=True)

    output_parts = result.stdout.split()
    i = output_parts.index(".text")
    address, offset, size = output_parts[i + 2 : i + 5]

    va = int(address, 16)
    file_off = int(offset, 16)

    return offset, hex(va - file_off), size 

def evaluate_binary(path, ISA_features):
    address, offset, size = read_binary_metadata(path)
    return run_algorithm(path, address, offset, size, ISA_features["fixedwidthlen"])

def gen_results():

    results = pd.DataFrame(
        columns=[
            "ISA",
            "source",
            "fixed_width",
            "callopcode",
            "alg_callopcode",
            "alg_callmethod",
            "alg_endianess",
            "alg_score",
        ]
    )



    for isa_dir in Path("CustomSet").iterdir():
        if not isa_dir.is_dir():
            continue
        ISA_features = 0

        
        metadata_path = isa_dir / "metadata.json"
        fixedwidth = False
        fixedwidthlen = 0
        callopcode = ""

        
        name_parts = isa_dir.name.split("_", 1)
        isa = name_parts[0]
        source = name_parts[1]

        if metadata_path.is_file():
            with metadata_path.open("r", encoding="utf-8") as metadata_file:
                metadata = json.load(metadata_file)
                fixedwidth = bool(metadata.get("fixedwidth", False))
                fixedwidthlen = int(metadata.get("fixedwidthlen", 0))
                callopcode = metadata.get("callopcode", "")

        ISA_features = {
            "fixedwidth": fixedwidth,
            "fixedwidthlen": fixedwidthlen,
            "callopcode": callopcode,
        }



        if not fixedwidth:
            print(f"Skipping {isa_dir.name}: not fixed width")
            continue


        for file in isa_dir.iterdir():

            if not file.is_file():
                continue
            if file.name == "metadata.json":
                continue
            if file.name == ".DS_Store": # ! HUSK å fjerne denne
                continue

            path = file
            result = evaluate_binary(path, ISA_features)
            results = pd.concat([results,
                pd.DataFrame([{
                    "ISA": isa,
                    "source": source,
                    "fixed_width": fixedwidth,
                    "callopcode": callopcode,
                    "alg_callopcode": result[0],
                    "alg_callmethod": result[1],
                    "alg_endianess": result[2],
                    "alg_score": result[3],
                }])
            ], ignore_index=True)
            print(result)
    results.to_csv("results.csv", index=False)


def main():
    gen_results()

if __name__ == "__main__":
    main()