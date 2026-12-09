#!/usr/bin/env python3
"""Which optimisation level makes the edit-and-test loop of a crate shortest?

The loop is: change a line, rebuild the crate's tests, run them. A higher
level compiles slower and runs faster, and which wins depends on how much code
there is and how much the tests compute, so the answer moves as a crate grows.
This measures it, appends the result to a history file, and says whether the
level in the root `Cargo.toml` is still the fastest.

    python3 scripts/test-loop-bench.py              # atrium-tiles, levels 0 1 2 3 s
    python3 scripts/test-loop-bench.py --levels 1 2 --repeats 5
    python3 scripts/test-loop-bench.py --history    # print the history, measure nothing

For each level it builds the test binary once, then `--repeats` times: makes a
real one-line edit in a core file and rebuilds, makes one in a test file and
rebuilds, and runs the tests. The edit is a `let _edit = N;` at the top of the
first plain function of the file, with a new N each time, so the compiler has
real work (touching a file without changing it tells you nothing: the
incremental build reuses everything). The medians are what is reported.

Each level builds in its own folder under `target/test-loop-bench/`, so the
normal build cache is left alone and a later run starts warm. The level is
passed with `--config`, so `Cargo.toml` is not changed.

Run it on a quiet machine: it prints the load average and marks a run made
under load in the history. The two files are put back as they were read, also
when the run is stopped. Do not edit them while it runs.

Only crates whose files are named in `CRATES` below can be measured; add a
crate there with a core file every layout or render passes through and a test
file.
"""

import argparse
import csv
import datetime
import os
import re
import signal
import statistics
import subprocess
import sys
import time

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Per crate: its folder, a core file and a test file to edit, and its history.
CRATES = {
    "atrium-tiles": {
        "folder": "crates/tiles",
        "core": "crates/tiles/src/layout/chains/straight.rs",
        "test": "crates/tiles/src/layout/tests/laid_out.rs",
        "history": "docs/benchmarks/tiles-test-loop.csv",
    },
}

COLUMNS = [
    "date", "commit", "crate", "rust_lines", "tests", "cores", "load", "level",
    "first_build_s", "rebuild_core_s", "rebuild_test_s", "run_s",
    "loop_core_s", "loop_test_s", "configured", "fastest",
]

# The first function of a file that is written on one line and not indented.
PLAIN_FUNCTION = re.compile(r"^(?:pub(?:\([a-z]+\))? )?fn [a-z_0-9]+\([^\n]*\{\n", re.MULTILINE)


def run(command, **options):
    return subprocess.run(command, cwd=REPO, capture_output=True, text=True, **options)


def toml_level(level):
    return level if level.isdigit() else f'"{level}"'


def configured_level(crate):
    """The opt-level the root Cargo.toml gives the crate in the dev profile."""
    text = open(os.path.join(REPO, "Cargo.toml")).read()
    section = re.search(
        rf'^\[profile\.dev\.package\.{re.escape(crate)}\]\n(.*?)(?=^\[|\Z)',
        text, re.MULTILINE | re.DOTALL,
    )
    found = section and re.search(r'^opt-level\s*=\s*"?([0-3sz])"?', section.group(1), re.MULTILINE)
    return found.group(1) if found else "0"


class Edits:
    """Real one-line edits in two files, and the files as they were."""

    def __init__(self, paths):
        self.originals = {path: open(path).read() for path in paths}
        self.counter = 0
        for path, text in self.originals.items():
            if not PLAIN_FUNCTION.search(text):
                sys.exit(f"{path}: no plain one-line function to edit; name another file in CRATES")

    def make(self, path):
        self.counter += 1
        text = self.originals[path]
        at = PLAIN_FUNCTION.search(text).end()
        with open(path, "w") as file:
            file.write(text[:at] + f"    let _edit = {self.counter};\n" + text[at:])

    def restore(self):
        for path, text in self.originals.items():
            with open(path, "w") as file:
                file.write(text)


def cargo_test(crate, level, *extra):
    command = [
        "cargo", "test", "-p", crate, "--lib",
        "--config", f"profile.dev.package.{crate}.opt-level={toml_level(level)}",
        "--target-dir", os.path.join(REPO, "target", "test-loop-bench", level),
        *extra,
    ]
    start = time.monotonic()
    done = run(command)
    return time.monotonic() - start, done


def built(crate, level):
    seconds, done = cargo_test(crate, level, "--no-run")
    if done.returncode != 0:
        raise RuntimeError(f"level {level} does not build:\n{done.stderr[-3000:]}")
    return seconds


def measure(crate, level, edits, core, test, repeats):
    edits.restore()
    first = built(crate, level)
    rebuild_core, rebuild_test, runs, tests = [], [], [], 0
    for _ in range(repeats):
        edits.make(core)
        rebuild_core.append(built(crate, level))
        edits.restore()
        edits.make(test)
        rebuild_test.append(built(crate, level))
        seconds, done = cargo_test(crate, level)
        result = re.search(r"test result: (\w+)\. (\d+) passed; (\d+) failed", done.stdout)
        if not result or result.group(1) != "ok":
            raise RuntimeError(f"level {level}: the tests do not pass:\n{done.stdout[-3000:]}")
        tests = int(result.group(2))
        runs.append(seconds)
        edits.restore()
    core_s, test_s, run_s = (statistics.median(times) for times in (rebuild_core, rebuild_test, runs))
    return {
        "level": level, "tests": tests, "first_build_s": first,
        "rebuild_core_s": core_s, "rebuild_test_s": test_s, "run_s": run_s,
        "loop_core_s": core_s + run_s, "loop_test_s": test_s + run_s,
    }


def rust_lines(folder):
    total = 0
    for directory, _, names in os.walk(os.path.join(REPO, folder, "src")):
        for name in names:
            if name.endswith(".rs"):
                with open(os.path.join(directory, name)) as file:
                    total += sum(1 for _ in file)
    return total


def table(rows):
    print("level  first build  rebuild, core edit  rebuild, test edit   run   loop, core edit  loop, test edit")
    for row in rows:
        print(
            f"{row['level']:>5}  {float(row['first_build_s']):11.1f}  {float(row['rebuild_core_s']):18.1f}"
            f"  {float(row['rebuild_test_s']):18.1f}  {float(row['run_s']):4.1f}"
            f"  {float(row['loop_core_s']):15.1f}  {float(row['loop_test_s']):15.1f}"
        )


def print_history(path):
    if not os.path.exists(path):
        sys.exit(f"no history yet at {path}")
    with open(path) as file:
        rows = list(csv.DictReader(file))
    runs = {}
    for row in rows:
        runs.setdefault((row["date"], row["commit"]), []).append(row)
    for (date, commit), of_run in runs.items():
        first = of_run[0]
        print(
            f"\n{date}  {commit}  {first['rust_lines']} lines, {first['tests']} tests, "
            f"load {first['load']} on {first['cores']} cores: configured {first['configured']}, fastest {first['fastest']}"
        )
        table(of_run)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--crate", default="atrium-tiles", choices=sorted(CRATES))
    parser.add_argument("--levels", nargs="+", default=["0", "1", "2", "3", "s"],
                        choices=["0", "1", "2", "3", "s", "z"])
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--history", action="store_true", help="print the history and measure nothing")
    parser.add_argument("--no-record", action="store_true", help="measure and do not add to the history")
    arguments = parser.parse_args()

    crate = CRATES[arguments.crate]
    history = os.path.join(REPO, crate["history"])
    if arguments.history:
        print_history(history)
        return

    core, test = (os.path.join(REPO, crate[key]) for key in ("core", "test"))
    cores = os.cpu_count() or 1
    load = os.getloadavg()[0]
    print(f"load average {load:.1f} on {cores} cores", flush=True)
    if load > cores / 2:
        print("the machine is busy: these times will be too long and not worth comparing", flush=True)

    edits = Edits([core, test])

    def stopped(signal_number, _frame):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, stopped)
    rows = []
    try:
        for level in arguments.levels:
            rows.append(measure(arguments.crate, level, edits, core, test, arguments.repeats))
            print(f"level {level}: loop {rows[-1]['loop_core_s']:.1f} s after a core edit", flush=True)
    finally:
        edits.restore()

    configured = configured_level(arguments.crate)
    fastest = min(rows, key=lambda row: row["loop_core_s"])["level"]
    print()
    table(rows)
    print(f"\nfastest loop after a core edit: level {fastest}; Cargo.toml has level {configured}")
    if fastest != configured and configured in [row["level"] for row in rows]:
        now = next(row for row in rows if row["level"] == configured)["loop_core_s"]
        best = next(row for row in rows if row["level"] == fastest)["loop_core_s"]
        print(f"level {fastest} would save {now - best:.1f} s of {now:.1f} s a loop")

    if arguments.no_record:
        return
    commit = run(["git", "rev-parse", "--short", "HEAD"]).stdout.strip()
    if run(["git", "status", "--porcelain", "--", crate["folder"]]).stdout.strip():
        commit += "+changes"
    os.makedirs(os.path.dirname(history), exist_ok=True)
    new = not os.path.exists(history)
    with open(history, "a", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=COLUMNS, lineterminator="\n")
        if new:
            writer.writeheader()
        for row in rows:
            writer.writerow({
                "date": datetime.date.today().isoformat(), "commit": commit, "crate": arguments.crate,
                "rust_lines": rust_lines(crate["folder"]), "cores": cores, "load": f"{load:.1f}",
                "configured": configured, "fastest": fastest,
                **{key: (f"{value:.1f}" if isinstance(value, float) else value) for key, value in row.items()},
            })
    print(f"added to {crate['history']}")


if __name__ == "__main__":
    main()
