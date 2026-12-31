"""Throwaway: which catalog fields refer to keys in .lrcat-data?
Usage: python3 -I link.py <catalog.lrcat> <keys.tsv>   (keys.tsv comes from ai-data-probe)
Prints field names and counts only, never settings values."""
import collections, re, sqlite3, sys, zlib

catalog, keyfile = sys.argv[1:3]
kind, size = {}, {}
for line in open(keyfile):
    k, _, n, head = line.rstrip("\n").split("\t")
    kind[k] = {"0200000001000000": "A", "0500000002000000": "B"}.get(head, "zlib" if head[8:12] == "789c" else "other")
    size[k] = int(n)

db = sqlite3.connect(f"file:{catalog}?immutable=1", uri=True)
db.text_factory = bytes
sources = {
    "settings": "select image, text from Adobe_imageDevelopSettings",
    "history": "select image, text from Adobe_libraryImageDevelopHistoryStep",
    "snapshot": "select image, text from Adobe_libraryImageDevelopSnapshot",
    "before": "select developSettings, beforeText from Adobe_imageDevelopBeforeSettings",
}
token = re.compile(rb"(?<![0-9A-Fa-f])[0-9A-Fa-f]{32}(?![0-9A-Fa-f])")
field = re.compile(rb"([A-Za-z_][A-Za-z0-9_]*)\s*=\s*\"?$")
seen = collections.defaultdict(set)      # key -> sources
images = collections.defaultdict(set)    # key -> image ids (not from "before")
fields = collections.defaultdict(set)    # (field, kind) -> keys
stats = collections.Counter()
for name, sql in sources.items():
    for image, text in db.execute(sql):
        if not text:
            continue
        if text[4:6] in (b"\x78\x9c", b"\x78\xda"):
            text = zlib.decompress(text[4:])
            stats[name + " rows compressed"] += 1
        stats[name + " rows"] += 1
        for m in token.finditer(text):
            k = m.group().decode().upper()
            k = k if k in kind else k.lower()
            if k not in kind:
                continue
            seen[k].add(name)
            if name != "before":
                images[k].add(image)
            f = field.search(text, max(0, m.start() - 60), m.start())
            fields[(f.group(1).decode() if f else "(unnamed)", kind[k])].add(k)

print(dict(stats))
mb = lambda ks: sum(size[k] for k in ks) / 1048576
print("\nkind: entries, MB, referenced entries, referenced MB")
for t in sorted(set(kind.values())):
    ks = [k for k in kind if kind[k] == t]
    r = [k for k in ks if k in seen]
    print(f"{t:6} {len(ks):6} {mb(ks):8.1f} {len(r):6} {mb(r):8.1f}")
print("\nfield, kind: keys, MB")
for (f, t), ks in sorted(fields.items(), key=lambda x: -mb(x[1]))[:20]:
    print(f"{f:32} {t:5} {len(ks):6} {mb(ks):8.1f}")
print("\nreferenced from: keys, MB")
combos = collections.defaultdict(set)
for k, s in seen.items():
    combos["+".join(sorted(s))].add(k)
for c, ks in sorted(combos.items(), key=lambda x: -mb(x[1])):
    print(f"{c:36} {len(ks):6} {mb(ks):8.1f}")
print("\nimages per referenced key:", dict(sorted(collections.Counter(min(len(v), 5) for v in images.values()).items())), "(5 = five or more)")
