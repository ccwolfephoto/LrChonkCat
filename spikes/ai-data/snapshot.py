"""Throwaway: clone a catalog's .lrcat, -wal and .lrcat-data, then measure the clones.
Usage: python3 -I snapshot.py <catalog.lrcat> <out-dir> <ai-data-probe binary>
Prints sizes, counts and field names only. The original is only read."""
import pathlib, shutil, sqlite3, subprocess, sys

catalog, out, probe = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
if out.exists():
    sys.exit(f"{out} already exists")
(out / "raw").mkdir(parents=True)
here = pathlib.Path(__file__).resolve().parent
for suffix in ("", "-wal", "-data"):
    src = pathlib.Path(str(catalog) + suffix)
    if src.exists():
        subprocess.run(["cp", "-c", "-R", "-p", src, out / "raw"], check=True)

raw = out / "raw" / catalog.name
data = pathlib.Path(str(raw) + "-data")
files = sorted(p for p in data.iterdir() if p.is_file())
wal = pathlib.Path(str(raw) + "-wal")
print(f"lrcat bytes {raw.stat().st_size}, wal bytes {wal.stat().st_size if wal.exists() else 0}")
print(f"lrcat-data bytes {sum(p.stat().st_size for p in files)}")
for p in files:
    print(f"  {p.name:20} {p.stat().st_size}")

# Fold the WAL into a working copy, leaving raw/ as captured
(out / "work").mkdir()
for p in (raw, wal):
    if p.exists():
        shutil.copy2(p, out / "work" / p.name)
work = out / "work" / catalog.name
db = sqlite3.connect(work)
db.execute("pragma wal_checkpoint(truncate)")
pages, free, size = (db.execute(f"pragma {p}").fetchone()[0] for p in ("page_count", "freelist_count", "page_size"))
print(f"checkpointed bytes {pages * size}, free pages {free}")
for table, col in [("Adobe_images", None), ("Adobe_imageDevelopSettings", "text"),
                   ("Adobe_libraryImageDevelopHistoryStep", "text"),
                   ("Adobe_libraryImageDevelopSnapshot", "text"),
                   ("Adobe_imageDevelopBeforeSettings", "beforeText")]:
    total = f"coalesce(sum(length({col})),0)" if col else "0"
    n, b = db.execute(f"select count(*), {total} from {table}").fetchone()
    print(f"{table:40} rows {n:4}  text bytes {b}")
db.close()

shutil.copytree(data, out / "work" / data.name)
(out / "probe-log").mkdir()
subprocess.run([probe, out / "work" / data.name, out / "probe-log", out / "keys.tsv"], check=True)
subprocess.run([sys.executable, "-I", here / "link.py", work, out / "keys.tsv"], check=True)
