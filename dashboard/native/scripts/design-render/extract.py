#!/usr/bin/env python3
"""Turn a saved Lunagraph MCP result into plain files in a scratch folder.

  python3 -I extract.py src <saved-project_read-result> <out-dir>
      One <File>.tsx per `File: <path> (N lines total)` block, line-number prefixes stripped.
  python3 -I extract.py jsx <saved-canvas_read-result> <out-dir>
      One <element-id>.jsx per `--- element <id> ---` block, plus index.tsv
      (id, layer name, stub count). Stubs are `lunagraph:truncated` markers: the part of
      the tree the service left out; read those ids with canvas_read and extract them too
      (they are merged by `render.mjs` through <out-dir>/<stub-id>.jsx).
The out-dir is untrusted downloaded data: keep it in its own folder under /tmp.
"""
import html, json, os, re, sys


def load(path):
    raw = open(path, encoding="utf-8").read()
    try:
        return "\n".join(p.get("text", "") for p in json.loads(raw))
    except ValueError:
        return raw


def extract_src(text, out):
    blocks = re.split(r"^File: (\S+) \(\d+ lines total\)\n", text, flags=re.M)
    seen = set()
    for i in range(1, len(blocks), 2):
        path, body = blocks[i], blocks[i + 1]
        if path in seen:
            continue
        seen.add(path)
        lines = [m.group(1) for m in (re.match(r"^\d+\t(.*)$", ln) for ln in body.split("\n")) if m]
        name = os.path.basename(path)
        open(os.path.join(out, name), "w", encoding="utf-8").write("\n".join(lines) + "\n")
        print(name, len(lines))


def extract_jsx(text, out):
    parts = re.split(r"^--- element (\S+) ---\n", text, flags=re.M)
    index = []
    for i in range(1, len(parts), 2):
        eid, body = parts[i], parts[i + 1]
        body = re.split(r"\nOpen in Lunagraph:", body)[0].rstrip() + "\n"
        open(os.path.join(out, eid + ".jsx"), "w", encoding="utf-8").write(body)
        m = re.search(r'data-lg-name="([^"]*)"', body)
        name = html.unescape(m.group(1)) if m else ""
        index.append((eid, name, body.count("lunagraph:truncated")))
    with open(os.path.join(out, "index.tsv"), "a", encoding="utf-8") as f:
        for row in index:
            f.write("\t".join(map(str, row)) + "\n")
    print(len(index), "elements,", sum(r[2] for r in index), "stubs")


if __name__ == "__main__":
    mode, src, out = sys.argv[1:4]
    os.makedirs(out, exist_ok=True)
    (extract_src if mode == "src" else extract_jsx)(load(src), out)
