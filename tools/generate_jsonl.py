#!/usr/bin/env python3
"""Generate deterministic JSONL fixtures without loading the output into memory."""

from __future__ import annotations

import argparse
import json
from pathlib import Path


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--size-mb", type=float, default=64.0)
    parser.add_argument("--invalid-every", type=int, default=0)
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    target_bytes = int(args.size_mb * 1024 * 1024)
    args.output.parent.mkdir(parents=True, exist_ok=True)

    written = 0
    record_id = 1
    with args.output.open("w", encoding="utf-8", newline="\n") as handle:
        while written < target_bytes:
            record = {
                "id": record_id,
                "name": f"record-{record_id:09d}",
                "active": record_id % 3 != 0,
                "score": round((record_id % 10000) / 37.0, 4),
                "tags": ["alpha", "beta", f"group-{record_id % 17}"],
                "payload": {
                    "region": f"region-{record_id % 8}",
                    "values": [record_id, record_id + 1, record_id + 2],
                },
            }
            line = json.dumps(record, separators=(",", ":"), ensure_ascii=False)
            if args.invalid_every and record_id % args.invalid_every == 0:
                line = '{"broken":'
            encoded = (line + "\n").encode("utf-8")
            if written + len(encoded) > target_bytes:
                break
            handle.write(line)
            handle.write("\n")
            written += len(encoded)
            record_id += 1

    print(f"wrote {record_id - 1} records, {written} bytes to {args.output}")


if __name__ == "__main__":
    main()
