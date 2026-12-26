"""Print Markdown tables for one scripts/bench1.mjs run."""
from collections import defaultdict
import json
import math
from pathlib import Path
from statistics import median
import sys


def stats(values, target=None):
    a = sorted(values)
    if not a:
        return "—"
    p95 = a[math.ceil(0.95 * len(a)) - 1]
    label = f"{median(a):.2f} / {p95:.2f}"
    if target is not None:
        label += f" ({'pass' if p95 < target else 'miss'} <{target})"
    return label


def row(*cells):
    print("|", " | ".join(str(c).replace("|", r"\|") for c in cells), "|")


def header(*cells):
    print()
    row(*cells)
    row("---", *["---:"] * (len(cells) - 1))


def memory(*samples):
    return [f"{s['memory'][k] / 2**20:.2f}" if k in s["memory"] else "—"
            for s in samples for k in ("ui", "worker", "heap")]


def summarize(runs):
    groups = defaultdict(list)
    for r in runs:
        for kind in ("cold", "warm"):
            if kind in r:
                groups["gauge", kind].append(r[kind])
        for s in r.get("previews", []):
            groups[s["scene"], s["kind"]].append(s)

    header("Gauge", "n", "Worker ready", "First submit", "Pixel check", "Initial worker MiB")
    for kind in ("cold", "warm"):
        samples = groups.get(("gauge", kind))
        if samples:
            row(kind, len(samples), stats(s["engine"]["ready"] for s in samples),
                stats((s["ms"] for s in samples), 3000),
                stats((s["visibleCheckMs"] for s in samples), 3000),
                f'{median(s["engine"]["initialCapacity"] for s in samples) / 2**20:.2f}')

    header("Preview", "n", "Start → submit", "Start → dispatch", "Dispatch → submit",
           "Dispatch → receipt", "Receipt → submit")
    for (scene, kind), samples in groups.items():
        target = (500 if scene == "gauge" else 1000) if kind == "edit" else None
        row(f"{scene} {kind}", len(samples), stats((s["ms"] for s in samples), target),
            stats(s["engine"]["start"] - s["input"] for s in samples),
            stats(s["frame"]["submitted"] - s["engine"]["start"] for s in samples),
            stats(s["engine"]["build"] for s in samples),
            stats(s["frame"]["submitted"] - s["engine"]["received"] for s in samples))

    header("Preview", "Validate", "Solid", "Mesh", "Packet", "Job total", "Encode", "Transfer", "Decode",
           "Upload", "Draw CPU")
    for key, samples in groups.items():
        row(" ".join(key),
            *(stats(s["engine"]["timings"][k] for s in samples)
              for k in ("validation", "solid", "mesh", "packet", "total")),
            *(stats(s["engine"][k] for s in samples) for k in ("encoding", "transfer", "decode")),
            *(stats(s["frame"][k] for s in samples) for k in ("uploadMs", "submitMs")))

    print("\nLast sample per row. Capacities and Chromium heap estimate in MiB.")
    header("Preview", "Quality", "Parts / instances", "Triangles", "Scene bytes",
           "Upload bytes", "UI", "Worker", "Heap")
    for key, samples in groups.items():
        s = samples[-1]
        m = s["engine"]["manifest"]
        row(" ".join(key), m["tessellation"]["quality"], f'{len(m["parts"])} / {len(m["instances"])}',
            s["frame"]["triangles"], s["engine"]["bytes"], s["frame"]["uploaded"], *memory(s))

    for run in runs:
        if not run.get("scenes"):
            continue
        header("Orbit", "Moves", "Intervals", "Submission intervals", ">50 ms", "Draw CPU",
               "Queue wait", "Idle draws / 500 ms")
        for s in run["scenes"]:
            if "orbit" not in s:
                continue
            orbit = s["orbit"]
            frames = orbit["recorded"]
            dt = [b["submitted"] - a["submitted"] for a, b in zip(frames, frames[1:])]
            drain = orbit["queueDrainMs"]
            row(s["name"], orbit["moves"], len(dt), stats(dt, 33), sum(t > 50 for t in dt),
                stats(f["submitMs"] for f in frames), "—" if drain is None else f"{drain:.2f}",
                orbit["idleDraws"])

        header("Selection", "Views", "Hits", "Pick query", "Pointer up → last submit", "Upload Δ bytes",
               "UI MiB", "Worker MiB", "Heap MiB")
        checks = [(s["name"], s["picks"]) for s in run["scenes"] if "picks" in s]
        checks += [(k, run[k]) for k in ("linked", "recovered") if k in run]
        for name, result in checks:
            hits = [c for c in result["samples"] if c["hit"] is not None]
            delta = sum(b["totalBytes"] - a["totalBytes"] for a, b in zip(result["start"], result["end"]))
            row(name, len(result["start"]), len(hits), stats(c["pickMs"] for c in hits),
                stats(max(c["ms"]) for c in hits), delta, *memory(result))
        if "linked" in run:
            mount = run["linked"]["mount"]
            duration = max(f["submitted"] for f in mount["frames"]) - mount["input"]
            extra = sum(f["totalBytes"] for f in mount["frames"][1:])
            print(f"\nThree views ready in {duration:.2f} ms; {extra} geometry bytes on the two new views.")

        header("Export", "n", "Worker", "Transfer", "Download", "Last bytes",
               "Fine triangles¹", "UI MiB", "Worker MiB", "Heap MiB")
        exports = defaultdict(list)
        for e in run["exports"]:
            exports[e["scene"], e["ext"]].append(e)
        for key, samples in exports.items():
            end = samples[-1]
            row(" ".join(key), len(samples),
                *(stats(s[k] for s in samples) for k in ("ms", "transfer", "downloadMs")),
                end["bytes"], end.get("manufacturingTriangles", "—"), *memory(end))
        print("\n¹ Occurrences summed from the downloaded manufacturing manifest.")

        header("Phase", "First UI", "First worker", "First heap", "Last UI", "Last worker",
               "Last heap", "Max UI", "Max worker", "Max heap")
        for label, samples in [
                ("Edits", [s for s in run["previews"] if s["kind"] == "edit"]),
                ("Downloads", run["exports"]),
                ("Switches", [s for s in run["previews"] if s["kind"] == "switch"])]:
            if samples:
                maxima = {k: max(s["memory"][k] for s in samples if k in s["memory"])
                          for k in samples[0]["memory"]}
                row(label, *memory(samples[0], samples[-1], {"memory": maxima}))

        if "recovered" in run:
            fault = run["fault"]["engine"]
            restart = next(s for s in run["previews"] if s["kind"] == "restart")
            print(f'\nInvalid input retained r{run["invalid"]["frame"]["revision"]}; '
                  f'worker error retained r{fault["accepted"]}. Restart advanced epoch '
                  f'{fault["epoch"]} → {restart["engine"]["epoch"]}; '
                  f'worker ready in {restart["engine"]["ready"]:.2f} ms, '
                  f'replacement submitted in {restart["ms"]:.2f} ms.')


data = json.loads(Path(sys.argv[1]).read_text())
print("# Customizer browser benchmark" if "customizer/customizer_bg.wasm" in data["payload"] else "# Studio browser benchmark")
print(f'\n{data["date"]} · `{data.get("commit", "source snapshot")}`'
      f'{" (dirty)" if data.get("dirty") else ""} · {data["host"][3]} · Node {data["node"]}')
print(f'\nSettings: `{json.dumps(data["settings"])}`')
print("\nTimes in ms, median / nearest-rank p95. Targets apply to p95. "
      "See benchmark-method.md for boundaries and limitations.")
header("File", "Bytes", "Gzip-9 bytes")
for path, sizes in data["payload"].items():
    row(path, *sizes)
row("Total", *map(sum, zip(*data["payload"].values())))

groups = defaultdict(list)
for r in data["runs"]:
    if not r.get("pass"):
        print(f'\n**Incomplete trial {r["trial"]}**: {r.get("failure", "interrupted")}')
    # Keep samples with different observed graphics devices separate.
    for kind in ("cold", "warm"):
        if kind in r:
            a = r[kind]["adapter"]
            key = (r["browser"], a["backend"], json.dumps(a.get("adapter")), str(a["pixels"]), a["dpr"])
            groups[key].append({"cold": r[kind]} if kind == "cold" else
                               {k: v for k, v in r.items() if k != "cold"})
for (browser, backend, device, pixels, dpr), runs in groups.items():
    print(f"\n## Chromium {browser} · {backend}\n\n`{device}` · {pixels} px · DPR {dpr}")
    summarize(runs)
print(f'\nCompleted trials: {sum(bool(r.get("pass")) for r in data["runs"])} / {data["settings"]["rounds"]}.')
