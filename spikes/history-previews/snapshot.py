"""Throwaway: record history steps, snapshots and preview files of a scratch catalog.
Usage: python3 -I snapshot.py <catalog.lrcat> <out-dir> [earlier-out-dir]
Works on clones; the original is only read. Photos are shown as 1, 2, 3... by id."""
import json, pathlib, sqlite3, subprocess, sys

catalog, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
out.mkdir(parents=True)  # fails if it exists
for suffix in ("", "-wal"):
    if pathlib.Path(f"{catalog}{suffix}").exists():
        subprocess.run(["cp", "-c", "-p", f"{catalog}{suffix}", out], check=True)
raw_bytes = (out / catalog.name).stat().st_size
previews = catalog.with_name(f"{catalog.stem} Previews.lrdata")
files = {str(p.relative_to(previews)): p.stat().st_size for p in previews.rglob("*") if p.is_file()}

db = sqlite3.connect(out / catalog.name)
photo = {i: n for n, (i,) in enumerate(db.execute("select id_local from Adobe_images order by id_local"), 1)}
current = dict(db.execute("select image, historySettingsID from Adobe_imageDevelopSettings"))
steps = [dict(photo=photo[i], id=g, name=n, bytes=b or 0, current=current.get(i) == g)
         for i, g, n, b in db.execute("select image, id_global, name, length(text) from "
             "Adobe_libraryImageDevelopHistoryStep order by image, dateCreated, id_local")]
snapshots = [dict(photo=photo[i], bytes=b) for i, b in db.execute("select image, length(text) from Adobe_libraryImageDevelopSnapshot")]
free = db.execute("pragma freelist_count").fetchone()[0]
db.close()
levels = []
if (previews / "previews.db").exists():
    for suffix in ("", "-wal"):
        if (previews / f"previews.db{suffix}").exists():
            subprocess.run(["cp", "-c", "-p", previews / f"previews.db{suffix}", out], check=True)
    p = sqlite3.connect(out / "previews.db")
    levels = [dict(photo=photo.get(i), level=l, long=d, bytes=s, full=max(w, h)) for i, l, d, s, w, h in p.execute(
        "select e.imageId, l.level, l.longDimension, l.fileSize, y.croppedWidth, y.croppedHeight from ImageCacheEntry e "
        "join PyramidLevel l on l.uuid=e.uuid and l.digest=e.digest join Pyramid y on y.uuid=e.uuid and y.digest=e.digest "
        "order by 1, 2")]
    p.close()

state = dict(lrcat_bytes=raw_bytes, free_pages=free, steps=steps, snapshots=snapshots, levels=levels, files=files)
(out / "state.json").write_text(json.dumps(state, indent=1))

print(f"lrcat {raw_bytes} bytes, free pages {free}, snapshots {len(snapshots)}")
earlier = None
if len(sys.argv) > 3:
    earlier = json.loads((pathlib.Path(sys.argv[3]) / "state.json").read_text())
kept = {s["id"] for s in steps}
for n in sorted({s["photo"] for s in steps} | ({s["photo"] for s in earlier["steps"]} if earlier else set())):
    mine = [s for s in steps if s["photo"] == n]
    print(f"photo {n}: {len(mine)} steps, {sum(s['bytes'] for s in mine)} bytes: "
          + " | ".join(("*" if s["current"] else "") + s["name"] for s in mine))
    if earlier:
        gone = [s["name"] for s in earlier["steps"] if s["photo"] == n and s["id"] not in kept]
        if gone:
            print(f"   removed: {' | '.join(gone)}")
print("preview levels (photo, level, long side, full long side, bytes):")
for l in levels:
    print(f"   {l['photo']} {l['level']:.0f} {l['long']:.0f} {l['full']:.0f} {l['bytes']}")
other = {f: b for f, b in files.items() if not f.endswith((".db", ".db-wal", ".db-shm"))}
print(f"preview files: {len(other)}, {sum(other.values())} bytes; db files {sum(files.values()) - sum(other.values())} bytes")
