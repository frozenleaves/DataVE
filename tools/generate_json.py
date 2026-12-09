#!/usr/bin/env python3
"""Generate a pretty-printed nested JSON fixture by streaming records."""

from __future__ import annotations

import argparse
import json
from pathlib import Path


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--size-mb", type=float, default=8.0)
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    target_bytes = int(args.size_mb * 1024 * 1024)
    args.output.parent.mkdir(parents=True, exist_ok=True)

    written = 0
    record_id = 1
    with args.output.open("w", encoding="utf-8", newline="\n") as handle:
        prefix = (
            '{\n'
            '  "metadata": {\n'
            '    "name": "DataVE benchmark",\n'
            '    "version": 1\n'
            '  },\n'
            '  "items": [\n'
        )
        handle.write(prefix)
        written += len(prefix.encode("utf-8"))

        first = True
        while written < target_bytes:
            record = {
                "id": record_id,
                "name": f"item-{record_id:09d}",
                "active": record_id % 4 != 0,
                "tags": ["alpha", "beta", f"group-{record_id % 23}"],
                "payload": {
                    "region": f"region-{record_id % 8}",
                    "values": [record_id, record_id + 1, record_id + 2],
                    "nested": {"level": 3, "ok": True},
                },
            }
            text = json.dumps(record, indent=4, ensure_ascii=False)
            text = "\n".join("    " + line for line in text.splitlines())
            if not first:
                handle.write(",\n")
                written += 2
            handle.write(text)
            written += len(text.encode("utf-8"))
            first = False
            record_id += 1

        handle.write("\n  ]\n}\n")

    print(f"wrote {record_id - 1} records, {written} bytes to {args.output}")


if __name__ == "__main__":
    main()
