#!/usr/bin/env python3
"""Builds frames.json: which canvas element each design/frames.txt line is drawn from.

  python3 -I manifest.py <design/frames.txt> <jsx-dir> > frames.json

A frame is found by what it draws: the component (ChatFluid, ChatStates, SettingsV3, Kb*),
its `screen`, theme and size, as the frames.txt options name them. Lines with no match
are listed on stderr (frames drawn as raw JSX are added by hand in `raw.json`).
"""
import glob, html, json, os, re, sys

CHAT = {  # --chat <scenario> -> (screen, extra props that must match)
    "drag-over": "dragover", "attach-refused": "attacherr", "approval-edit": "approvaledit",
    "approval-long": "approvallong", "question": "elicit", "streaming": "working",
    "streaming-no-3d": "working", "many-sessions": "manysessions", "many-sessions-drawer": "manysessions",
    "mcp-signin": "mcp-login", "turns-hover": "turns", "turns-open": "turns", "turns-sheet": "turns", "usage-sheet": "usage|railoverlay",
}
OUTLINE = {"turns": "rail", "turns-hover": "open", "turns-open": "open", "turns-sheet": "open"}


def catalog(jsx_dir):
    items = []
    for f in sorted(glob.glob(os.path.join(jsx_dir, "*.jsx"))):
        cid = os.path.basename(f)[:-4]
        text = open(f, encoding="utf-8").read()
        pat = r'<div data-element-id="([^"]+)" data-lg-name="([^"]*)" style=\{\{([^<]*?)\}\}>\s*<(\w+) ([^>]*?)/>'
        for m in re.finditer(pat, text, flags=re.S):
            eid, name, style, comp, props = m.groups()
            w = re.search(r'"width": (\d+)', style)
            items.append(dict(container=cid, id=eid, name=html.unescape(name), comp=comp,
                              props=dict(re.findall(r'(\w+)=(?:"([^"]*)"|\{([^}]*)\})', props) and
                                         [(k, a or b) for k, a, b in re.findall(r'(\w+)=(?:"([^"]*)"|\{([^}]*)\})', props)]),
                              w=int(w.group(1)) if w else None))
    return items


def parse(opts):
    d = {}
    toks = opts.split()
    for i, t in enumerate(toks):
        if t.startswith("--"):
            d[t[2:]] = toks[i + 1] if i + 1 < len(toks) and not toks[i + 1].startswith("--") else True
    return d


def find(items, o):
    theme = o.get("theme", "light")
    w, h = (int(v) for v in o["size"].split("x")) if "size" in o else (None, None)
    if "zoom" in o:
        return next((i for i in items if i["name"].startswith("Zoom 200%") and str(w) in i["name"]), None)
    if "chat" in o:
        s = CHAT.get(o["chat"], o["chat"])
        want = OUTLINE.get(o["chat"])
        for it in items:
            p = it["props"]
            if it["comp"] not in ("ChatFluid", "ChatStates") or p.get("theme") != theme:
                continue
            if p.get("screen") not in s.split("|") or (w and p.get("width") != str(w)):
                continue
            if want and p.get("outline") != want:
                continue
            if o["chat"] == "turns-hover" and p.get("hover") != "2":
                continue
            if "gl" in p and o["chat"] == "streaming-no-3d" and p["gl"] != "off":
                continue
            return it
        return None
    if "settings" in o and o["settings"] == "mcp-signin":
        o = dict(o, settings="mcp-login")
    if "settings" in o and not o["settings"].startswith("providers-card") and "setup" not in o["settings"]:
        s = o["settings"].replace("permissions", "perms")
        for it in items:
            p = it["props"]
            if it["comp"] == "SettingsV3" and p.get("theme") == theme and p.get("screen") == s and (not w or p.get("width") == str(w)):
                return it
    return None


FLUID = {"conversation", "long", "sessions", "usage", "approval", "attach", "working", "empty", "turns"}


KNOWN = FLUID | {"failed", "stopped", "noroute", "limit", "senderror", "queued", "dragover", "attacherr", "approvaledit", "approvallong", "team", "elicit", "rich", "loading", "railoverlay", "pickers", "manysessions", "rtl"}


def synth(name, o):
    """A size the canvas never drew: the same component at the asked size, in a wrapper like the canvas's."""
    screen = CHAT.get(o["chat"], o["chat"]).split("|")[0]
    comp = "ChatFluid" if screen in FLUID else "ChatStates"
    w, h = (int(v) for v in o["size"].split("x"))
    extra = f' outline="{OUTLINE[o["chat"]]}"' if o["chat"] in OUTLINE else ""
    jsx = f'<{comp} theme="{o.get("theme", "light")}" width={{{w}}} height={{{h}}} screen="{screen}"{extra} />'
    return {"name": name, "synth": jsx, "w": w, "h": h}


def main():
    frames_txt, jsx_dir = sys.argv[1:3]
    items = catalog(jsx_dir)
    out, miss = [], []
    for line in open(frames_txt, encoding="utf-8"):
        if line.startswith("#") or "|" not in line:
            continue
        name, opts = (s.strip() for s in line.split("|", 1))
        o = parse(opts)
        it = find(items, o)
        if not it and "chat" in o and "size" in o and CHAT.get(o["chat"], o["chat"]).split("|")[0] in KNOWN:
            out.append(synth(name, o))
            continue
        if it:
            out.append({"name": name, "container": it["container"], "id": it["id"]})
        else:
            miss.append(name)
    raw = os.path.join(os.path.dirname(os.path.abspath(__file__)), "raw.json")
    if os.path.exists(raw):
        have = {o["name"] for o in out}
        out += [o for o in json.load(open(raw)) if o["name"] not in have]
    json.dump(out, sys.stdout, indent=1)
    print("no canvas element for:", ", ".join(miss), file=sys.stderr)


main()
