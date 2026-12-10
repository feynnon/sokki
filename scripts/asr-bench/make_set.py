# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy"]
# ///
"""Builds the `asr-noise` eval set: FLEURS speech (German and English, human
transcripts) mixed with DEMAND noise (café, restaurant, street) at fixed SNRs.

    uv run scripts/asr-bench/make_set.py            # public part
    uv run scripts/asr-bench/make_set.py --private  # + the maintainer's own clips

Downloads (see `$SOKKI_EVALS/asr-noise/README.md`) go to `download/` first;
`fetch` there does it. Fixed sample `asr-noise-v1`: one recording per FLEURS
sentence from the dev split, `random.Random(1).sample` of 40 German and 20
English sentences; noise from DEMAND channel 1 at an offset drawn from
`random.Random(f"{clip}-{noise}")`; SNR over the clip's active speech
(frames within 40 dB of its loudest). Rerunning writes the same files.

`--private` adds clips from the maintainer's own recordings (never public,
never in the repo), listed in `$SOKKI_EVALS/asr-noise/private-sources.json`.
"""
import json
import os
import random
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np

EVALS = Path(os.environ.get("SOKKI_EVALS", Path.home() / "sokki-evals"))
SET = EVALS / "asr-noise"
DL = SET / "download"
OUT = SET / "data"
SR = 16_000

NOISES = {"cafe": "PCAFETER", "restaurant": "PRESTO", "street": "STRAFFIC"}
# Condition name -> (noise, SNR dB). "clean" has no noise.
CONDITIONS = {
    "clean": None,
    "cafe-10": ("cafe", 10),
    "cafe-5": ("cafe", 5),
    "cafe-0": ("cafe", 0),
    "restaurant-5": ("restaurant", 5),
    "street-5": ("street", 5),
}


def load(path: Path) -> np.ndarray:
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"],
        check=True, capture_output=True,
    ).stdout
    return np.frombuffer(raw, dtype=np.float32).copy()


def save(path: Path, x: np.ndarray) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    pcm = (np.clip(x, -1, 1) * 32767).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


def active_power(x: np.ndarray) -> float:
    frames = x[: len(x) // 400 * 400].reshape(-1, 400)
    p = (frames**2).mean(axis=1) + 1e-12
    keep = p > p.max() * 1e-4  # within 40 dB of the loudest 25 ms
    return float(p[keep].mean())


def mix(speech: np.ndarray, noise: np.ndarray, snr_db: float, seed: str) -> np.ndarray:
    rng = random.Random(seed)
    start = rng.randrange(0, len(noise) - len(speech) - 1)
    n = noise[start : start + len(speech)]
    gain = np.sqrt(active_power(speech) / (float((n**2).mean()) + 1e-12) / 10 ** (snr_db / 10))
    out = speech + gain * n
    peak = np.abs(out).max()
    return out / peak * 0.95 if peak > 0.99 else out


def fleurs(lang: str, n: int) -> list[dict]:
    rows = [l.rstrip("\n").split("\t") for l in open(DL / f"{lang}_dev.tsv", encoding="utf-8")]
    first: dict[str, list[str]] = {}
    for r in sorted(rows, key=lambda r: r[1]):
        first.setdefault(r[0], r)
    ids = sorted(first)
    pick = random.Random(1).sample(ids, n)
    return [
        {"id": f"fleurs-{lang}-{first[i][0]}", "src": DL / "ex" / "dev" / first[i][1],
         "ref": first[i][2], "lang": lang, "public": True}
        for i in pick
    ]


def private_clips() -> list[dict]:
    spec = SET / "private-sources.json"
    if not spec.exists():
        sys.exit(f"--private needs {spec}")
    clips = []
    for c in json.loads(spec.read_text()):
        clips.append({**c, "src": Path(os.path.expanduser(c["src"])), "public": False})
    return clips


def main() -> None:
    clips = fleurs("de", 40) + fleurs("en", 20)
    if "--private" in sys.argv:
        clips += private_clips()
    noises = {k: load(DL / "ex" / v / "ch01.wav") for k, v in NOISES.items()}
    refs = []
    manifests: dict[str, list[str]] = {c: [] for c in CONDITIONS}
    for c in clips:
        speech = load(c["src"])
        if "start_s" in c:
            speech = speech[int(c["start_s"] * SR) : int(c["end_s"] * SR)]
        refs.append({k: c[k] for k in ("id", "ref", "lang", "public") if k in c})
        for cond, spec in CONDITIONS.items():
            x = speech if spec is None else mix(speech, noises[spec[0]], spec[1], f"{c['id']}-{spec[0]}")
            path = OUT / cond / f"{c['id']}.wav"
            if not path.exists():
                save(path, x)
            manifests[cond].append(json.dumps({"id": c["id"], "wav": str(path), "lang": c["lang"]}))
    (OUT / "refs.jsonl").write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in refs))
    for cond, lines in manifests.items():
        (OUT / f"manifest-{cond}.jsonl").write_text("\n".join(lines) + "\n")
    print(f"{len(clips)} clips x {len(CONDITIONS)} conditions -> {OUT}")


if __name__ == "__main__":
    main()
