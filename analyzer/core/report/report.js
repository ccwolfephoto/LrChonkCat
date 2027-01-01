"use strict";
(function () {
  const data = JSON.parse(document.getElementById("data").textContent);
  const $ = (id) => document.getElementById(id);

  // Colors belong to a group or type, never to its rank.
  const groups = [
    ["catalog", "Catalog file", 1], ["wal", "Write-ahead log", 2], ["ai_data", "AI data", 3],
    ["previews", "Previews", 4], ["smart_previews", "Smart previews", 5],
    ["other", "Other folders", 6], ["backups", "Backups", 7],
  ];
  const typeSlots = {
    develop_history: 1, xmp: 2, develop_settings: 3, records: 4, indexes: 5,
    before_settings: 6, free_pages: 7, plugin_data: 8, helper: 1, sync: 2,
    ai_denoise: 1, ai_remove: 2, ai_variations: 3, ai_masks: 4, ai_other: 5, ai_unreferenced: 7,
    preview_standard: 1, preview_full: 2, preview_orphaned: 7, preview_root_pixels: 4,
    preview_database: 5, smart_online: 6, smart_offline: 8, smart_orphaned: 3,
  };
  const color = (slot) =>
    getComputedStyle(document.documentElement).getPropertyValue(slot ? `--series-${slot}` : "--rest").trim();

  function size(bytes) {
    const units = ["B", "KB", "MB", "GB", "TB"];
    let n = bytes, u = 0;
    while (n >= 1000 && u < units.length - 1) { n /= 1000; u++; }
    return `${u === 0 || n >= 100 ? Math.round(n) : n.toFixed(1)} ${units[u]}`;
  }
  const percent = (part, whole) => {
    const p = whole ? (100 * part) / whole : 0;
    return p > 0 && p < 0.1 ? "<0.1%" : `${p.toFixed(1)}%`;
  };
  const when = (seconds) => new Date(seconds * 1000).toLocaleString();

  function element(tag, text, className) {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    if (className) node.className = className;
    return node;
  }
  function row(cells, numeric, header) {
    const tr = document.createElement("tr");
    cells.forEach((cell, i) => {
      const td = element(header ? "th" : "td", undefined, numeric.includes(i) ? "n" : "");
      td.append(cell);
      tr.append(td);
    });
    return tr;
  }

  $("about").textContent =
    `${data.catalog_path} · ${data.mode} mode · ${when(data.generated_at)} · ` +
    `catalog file last written ${when(data.catalog_modified)}, write-ahead log ${size(data.wal_bytes)}`;
  data.notes.forEach((note) => $("notes").append(element("div", note, "note")));

  // The overview leaves out what was not chosen; the Findings tab lists it all.
  const overview = data.findings.filter((f) => !data.overview_omits.includes(f.kind));
  const analyzed = overview.reduce((sum, f) => sum + f.bytes, 0);
  // What nothing can be done about is listed apart and not counted as purgeable.
  const actionable = data.findings.filter((f) => f.actionable);
  const purgeable = actionable.reduce((sum, f) => sum + (f.purgeable_bytes || 0), 0);
  [
    ["Total analyzed", size(analyzed)],
    ["Purgeable at most, of what is estimated so far", size(purgeable)],
    ["Total on disk", size(data.total_bytes), "minor"],
  ].forEach(([label, value, className]) => {
    const box = element("div", label, className ? `muted ${className}` : "muted");
    const big = element("b", value);
    big.style.color = "var(--text)";
    box.prepend(big);
    $("hero").append(box);
  });

  const chart = echarts.init($("chart"), null, { renderer: "svg" });
  let open = null; // the group drilled into, or null for all groups

  function parts() {
    if (!open) {
      return groups
        .map(([id, title, slot]) => {
          const inside = overview.filter((f) => f.kind === id);
          return { id, title, slot, bytes: inside.reduce((s, f) => s + f.bytes, 0), expands: inside.length > 1 };
        })
        .filter((p) => p.bytes > 0)
        .sort((a, b) => b.bytes - a.bytes);
    }
    const inside = overview.filter((f) => f.kind === open).sort((a, b) => b.bytes - a.bytes);
    return inside.map((f) => ({ id: f.finding_id, title: f.title, slot: typeSlots[f.finding_id], bytes: f.bytes }));
  }

  function draw() {
    const list = parts();
    const whole = list.reduce((s, p) => s + p.bytes, 0);

    // Types without a color of their own share one gray slice.
    const slices = list.filter((p) => p.slot);
    const rest = list.filter((p) => !p.slot).reduce((s, p) => s + p.bytes, 0);
    if (rest) slices.push({ title: "Smaller types", bytes: rest });

    chart.setOption({
      animation: false,
      tooltip: {
        confine: true,
        backgroundColor: color(0) && getComputedStyle(document.body).backgroundColor,
        textStyle: { color: getComputedStyle(document.body).color },
        formatter: (p) => `${p.name}<br><b>${size(p.value)}</b> (${percent(p.value, whole)})`,
      },
      series: [{
        type: "pie",
        radius: ["45%", "90%"],
        label: { show: false },
        itemStyle: { borderColor: getComputedStyle(document.body).backgroundColor, borderWidth: 2 },
        // Only a slice that opens looks clickable: a pointer, and growing under it.
        data: slices.map((p) => ({
          name: p.title, value: p.bytes, id: p.id, itemStyle: { color: color(p.slot) },
          cursor: p.expands ? "pointer" : "default", emphasis: { scale: !!p.expands },
        })),
      }],
    }, true);

    const crumbs = $("crumbs");
    crumbs.textContent = "";
    if (open) {
      const up = element("button", "All groups");
      up.onclick = () => { open = null; draw(); };
      crumbs.append(up, ` / ${groups.find((g) => g[0] === open)[1]}`);
    } else {
      crumbs.textContent = "All groups. Click one to see what is in it.";
    }

    const table = $("parts");
    table.textContent = "";
    table.append(row([open ? "Type" : "Group", "Size", "Share"], [1, 2], true));
    list.forEach((p) => {
      const name = element("span");
      const key = element("span", "", "key");
      key.style.background = color(p.slot);
      name.append(key, p.title);
      const tr = row([name, size(p.bytes), percent(p.bytes, whole)], [1, 2]);
      if (p.expands) {
        tr.dataset.open = p.id;
        tr.tabIndex = 0;
        tr.onclick = () => { open = p.id; draw(); };
        tr.onkeydown = (e) => { if (e.key === "Enter") tr.onclick(); };
      }
      table.append(tr);
    });
  }
  chart.on("click", (e) => {
    if (!open && data.findings.filter((f) => f.kind === e.data.id).length > 1) { open = e.data.id; draw(); }
  });
  draw();
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", draw);

  // The whole list, and the first few of it on the overview.
  // The mark has a word beside it, so color is not the only signal.
  const gravities = {
    none: ["⚪", "None", "nothing to do, or nothing changes"],
    minor: ["🟢", "Minor", "Lightroom rebuilds it, with at most a short wait"],
    moderate: ["🟡", "Moderate", "can be rebuilt with time, effort or connected drives"],
    permanent: ["🔴", "Permanent", "something is lost for good"],
  };
  const mark = (gravity) => {
    const [icon, label] = gravities[gravity];
    const box = element("span");
    const picture = element("span", `${icon} `);
    picture.setAttribute("aria-hidden", "true");
    box.append(picture, element("b", label));
    return box;
  };
  // A line that starts with a bullet opens an alternative, lines that start
  // with a number are its steps, and any other line is a note.
  function stepList(text) {
    const box = element("div");
    let options = null, at = box, list = null;
    text.split("\n").forEach((line) => {
      if (line.startsWith("• ")) {
        if (!options) box.append((options = element("ul")));
        options.append((at = element("li", line.slice(2))));
        list = null;
        return;
      }
      const step = line.match(/^\d+\. (.*)$/);
      if (!step) {
        at.append(element("div", line));
        return;
      }
      if (!list) at.append((list = element("ol")));
      list.append(element("li", step[1]));
    });
    return box;
  }
  function listFindings(table, list) {
    table.append(row(["Finding", "Size", "Purgeable", "Confidence", "What you can do", "Consequences"], [1, 2], true));
    list.forEach((f) => {
      const cost = element("div");
      cost.append(mark(f.gravity), ". ", f.consequences.includes("\n") ? stepList(f.consequences) : f.consequences);
      table.append(row([
        f.title, size(f.bytes),
        f.purgeable_bytes === null ? "not estimated" : size(f.purgeable_bytes),
        f.purgeable_bytes === null ? "" : f.confidence, stepList(f.advice), cost,
      ], [1, 2]));
    });
  }
  document.querySelectorAll(".gravity-key").forEach((key) => {
    key.append("Consequences: ");
    Object.entries(gravities).forEach(([gravity, [, , meaning]], i) => {
      key.append(i ? " · " : "", mark(gravity), ` (${meaning})`);
    });
  });
  listFindings($("top-findings"), actionable.filter((f) => overview.includes(f)).slice(0, 3));
  listFindings($("all-findings"), actionable);
  const rest = data.findings.filter((f) => !f.actionable).sort((a, b) => b.bytes - a.bytes);
  $("other-findings").append(row(["Finding", "Size", "Why"], [1], true));
  rest.forEach((f) => {
    const why = f.advice.replace(/^Nothing to do[.:] */, "");
    $("other-findings").append(row([f.title, size(f.bytes), why[0].toUpperCase() + why.slice(1)], [1]));
  });
  const tabOf = (page) => document.querySelector(`[data-page="${page}"]`);
  $("more-findings").textContent = `See all ${data.findings.length} findings`;
  $("more-findings").onclick = () => tabOf("findings").click();

  const db = data.database;
  $("pages").textContent =
    `Page size ${db.page_size} bytes · ${db.page_count.toLocaleString()} pages · ` +
    `${db.freelist_count.toLocaleString()} free · journal mode ${db.wal_mode ? "WAL" : "rollback"}`;

  const fileBytes = db.page_count * db.page_size;
  const columns = [
    ["Name", (t) => t.name], ["Type", (t) => t.type], ["Category", (t) => t.category],
    ["Rows", (t) => t.rows, (v) => v.toLocaleString()],
    ["Pages", (t) => t.pages, (v) => v.toLocaleString()],
    ["Total", (t) => t.total_bytes, size], ["Payload", (t) => t.payload_bytes, size],
    ["Unused", (t) => t.unused_bytes, size],
    ["Avg row", (t) => (t.rows ? Math.round(t.total_bytes / t.rows) : null), size],
    ["% of file", (t) => t.total_bytes, (v) => percent(v, fileBytes)],
  ];
  const numeric = [3, 4, 5, 6, 7, 8, 9];
  let sortBy = 5, ascending = false;
  function drawTables() {
    const value = columns[sortBy][1];
    const rows = [...db.tables].sort((a, b) => {
      const x = value(a) ?? -1, y = value(b) ?? -1;
      return (ascending ? 1 : -1) * (typeof x === "string" ? x.localeCompare(y) : x - y);
    });
    const table = $("tables");
    table.textContent = "";
    const head = row(columns.map((c) => c[0]), numeric, true);
    [...head.children].forEach((th, i) => {
      th.dataset.sort = i;
      th.tabIndex = 0;
      if (i === sortBy) th.setAttribute("aria-sort", ascending ? "ascending" : "descending");
      th.onclick = () => { ascending = i === sortBy ? !ascending : i < 3; sortBy = i; drawTables(); };
      th.onkeydown = (e) => { if (e.key === "Enter") th.onclick(); };
    });
    table.append(head);
    rows.forEach((t) => {
      table.append(row(columns.map(([, get, format]) => {
        const v = get(t);
        return v === null ? "" : format ? format(v) : v;
      }), numeric));
    });
  }
  drawTables();
  data.sql.forEach(([label, sql]) => {
    $("sql").append(element("div", label, "muted"), element("pre", sql));
  });

  // The tooltip of the folder strips.
  const tip = element("div", undefined, "tip");
  tip.hidden = true;
  document.body.append(tip);
  const sum = (list) => list.reduce((s, n) => s + n, 0);
  const label = (title) => {
    const text = title.replace(/^(AI|Previews): /, "");
    return text[0].toUpperCase() + text.slice(1);
  };
  // Follows the light or dark palette without redrawing.
  const paint = (slot) => (slot ? `var(--series-${slot})` : "var(--rest)");
  const named = (title, slot) => {
    const name = element("span");
    const key = element("span", "", "key");
    key.style.background = color(slot);
    name.append(key, title);
    return name;
  };

  // A page with a summary table, then a strip and table of folders. `view`
  // gives the summary, the folder columns, the strip's measure, the column
  // sorted by and the figures of a folder's own photos.
  function showBreakdown(page, breakdown, view) {
    if (!breakdown) return;
    document.querySelector(`[data-page="${page}"]`).hidden = false;
    const box = $(page).querySelector(".breakdown");
    const scrolled = (table) => {
      const div = element("div", "", "scroll");
      div.append(table);
      return div;
    };
    const totals = element("table");
    const crumbs = element("p", "", "crumbs");
    const strip = element("div", "", "strip");
    const table = element("table", "", "folders");
    box.append(scrolled(totals), element("h2", view.heading), crumbs, strip, scrolled(table));
    // Where the table at the top has no colors, the strip gets a key of its own.
    if (view.key) {
      const key = element("p", "", "muted");
      view.parts.filter((p) => p.title).forEach((p) => key.append(named(p.title, p.slot), "\u2003"));
      strip.before(key);
    }
    view.summary(totals);

    const folders = breakdown.folders;
    const children = new Map();
    folders.forEach((f, i) => {
      if (!children.has(f.parent)) children.set(f.parent, []);
      children.get(f.parent).push(i);
    });
    const roots = children.get(null) || [];
    const columns = view.columns(roots.map((i) => folders[i]), () => (at === null ? null : folders[at]), () => entries());
    const measure = view.measure;
    const numeric = columns.map((_, i) => i).slice(1);
    let at = null, sortBy = view.sortBy, ascending = false;

    const entries = () => {
      // Only a folder with subfolders can be opened.
      const list = (children.get(at) || []).map((i) => ({ ...folders[i], id: i, opens: children.has(i) }));
      const own = at === null ? null : folders[at];
      // The folder's own photos are one entry, so the parts add up to the total.
      if (own && sum(own.own) > 0 && list.length) {
        list.push({
          name: "Photos in this folder", bytes: own.own, purgeable: own.own_purgeable, photos: own.own_photos,
          steps: own.own_steps, largest: own.own_largest,
        });
      }
      return list;
    };
    const enter = (id) => { at = id; draw(); };
    // Opens a folder from a tile or a row that has subfolders.
    const opener = (node, id) => {
      node.dataset.open = id;
      node.tabIndex = 0;
      node.onclick = () => { tip.hidden = true; enter(id); };
      node.onkeydown = (k) => { if (k.key === "Enter") node.onclick(); };
    };
    // One line of folders, largest first, each as wide as its share.
    const drawStrip = () => {
      const list = entries();
      // A folder without subfolders is shown as a single tile.
      const tiles = (list.length || at === null ? list : [folders[at]])
        .filter((e) => measure(e) > 0)
        .sort((a, b) => measure(b) - measure(a));
      const whole = sum(tiles.map(measure));
      strip.textContent = "";
      tiles.forEach((e) => {
        const tile = element("div", "", "tile");
        tile.style.flexGrow = measure(e);
        // The parts of the folder, stacked in the order of the table at the top.
        const parts = view.parts.filter((p) => p.value(e) > 0);
        parts.forEach((p) => {
          const part = element("div", "", "part");
          part.style.flexGrow = p.value(e);
          part.style.background = paint(p.slot);
          tile.append(part);
        });
        tile.append(element("span", e.name));
        tile.setAttribute("aria-label", `${e.name}, ${size(measure(e))}`);
        if (e.opens) {
          opener(tile, e.id);
          tile.setAttribute("role", "button");
        }
        tile.onmousemove = (m) => {
          tip.textContent = "";
          tip.append(element("div", e.name), element("b", size(measure(e))), ` (${percent(measure(e), whole)})`);
          parts.forEach((p) => {
            const line = element("div");
            line.append(named(p.title, p.slot), `: ${size(p.value(e))}`);
            tip.append(line);
          });
          tip.hidden = false;
          tip.style.left = `${Math.min(m.clientX + 12, innerWidth - tip.offsetWidth - 8)}px`;
          tip.style.top = `${m.clientY + 12}px`;
        };
        tile.onmouseleave = () => { tip.hidden = true; };
        strip.append(tile);
      });
    };
    function draw() {
      crumbs.textContent = "";
      if (at === null) {
        crumbs.textContent = "All folders. Click one that has subfolders to see them.";
      } else {
        const path = [];
        for (let i = at; i !== null; i = folders[i].parent) path.unshift(i);
        const top = element("button", "All folders");
        top.onclick = () => enter(null);
        crumbs.append(top);
        path.forEach((i) => {
          if (i === at) return crumbs.append(" / ", folders[i].name);
          const up = element("button", folders[i].name);
          up.onclick = () => enter(i);
          crumbs.append(" / ", up);
        });
      }
      const value = columns[sortBy][1];
      const list = entries().sort((a, b) => {
        const x = value(a), y = value(b);
        return (ascending ? 1 : -1) * (typeof x === "string" ? x.localeCompare(y) : x - y || measure(a) - measure(b));
      });
      table.textContent = "";
      const head = row(columns.map((c) => c[0]), numeric, true);
      [...head.children].forEach((th, i) => {
        th.dataset.sort = i;
        th.tabIndex = 0;
        if (i === sortBy) th.setAttribute("aria-sort", ascending ? "ascending" : "descending");
        th.onclick = () => { ascending = i === sortBy ? !ascending : i === 0; sortBy = i; draw(); };
        th.onkeydown = (e) => { if (e.key === "Enter") th.onclick(); };
      });
      table.append(head);
      list.forEach((e) => {
        const tr = row(columns.map(([, get, format]) => (format ? format(get(e)) : get(e))), numeric);
        if (e.opens) opener(tr, e.id);
        table.append(tr);
      });
      drawStrip();
    }
    draw();
  }
  const count = (v) => v.toLocaleString();
  const inFolders = (e) => sum(e.bytes);

  // Sizes by kind; `short` heads the folder columns of the kinds.
  function byKind(breakdown, kinds, short, purgeable = "Purgeable") {
    return breakdown && {
      heading: "By folder",
      measure: inFolders,
      sortBy: 2,
      parts: kinds.map(([id, title], i) => ({ title: label(title), slot: typeSlots[id], value: (e) => e.bytes[i] })),
      summary(totals) {
        totals.append(row(["Kind", "Size", purgeable, "Files", "Photos", "Folders"], [1, 2, 3, 4, 5], true));
        breakdown.kinds.forEach((k, i) => {
          if (!k.entries) return;
          const [id, title] = kinds[i];
          totals.append(row([
            named(label(title), typeSlots[id]), size(k.bytes), size(k.purgeable),
            count(k.entries), count(k.photos), count(k.folders),
          ], [1, 2, 3, 4, 5]));
        });
      },
      // Kinds found in folders get a column.
      columns(roots) {
        const shown = breakdown.kinds.map((k, i) => i).filter((i) => roots.some((f) => f.bytes[i]));
        return [
          ["Folder", (e) => e.name],
          ["Size", inFolders, size],
          [purgeable, (e) => e.purgeable, size],
          ...shown.map((i) => [short[i], (e) => e.bytes[i], size]),
          ["Photos", (e) => e.photos, count],
        ];
      },
    };
  }

  // What each cleanup choice removes. Kinds: either choice, only All, kept.
  function historyView(breakdown, developKnown) {
    const develop = (e) => e.bytes[0];
    const unknown = () => "not estimated";
    return breakdown && {
      heading: "By folder, sized by what Clear All would remove",
      key: true,
      measure: (e) => e.purgeable,
      sortBy: 1,
      // A tile is what Clear All removes; part of that, Clear Develop removes too.
      parts: [
        { title: developKnown ? "Removed by either choice" : "", slot: 1, value: develop },
        { title: developKnown ? "Removed by Clear All only" : "Removed by Clear All", slot: 2, value: (e) => e.bytes[1] },
      ],
      summary(totals) {
        const [both, allOnly, kept] = breakdown.kinds;
        const steps = both.entries + allOnly.entries + kept.entries;
        const bytes = both.bytes + allOnly.bytes + kept.bytes;
        totals.append(row(["Clear History Steps choice", "Steps removed", "Purgeable", "Share of step data"], [1, 2, 3], true));
        totals.append(row([
          "All History Steps Except Last", count(both.entries + allOnly.entries),
          size(both.purgeable + allOnly.purgeable), percent(both.purgeable + allOnly.purgeable, bytes),
        ], [1, 2, 3]));
        totals.append(row([
          "Develop History Steps Except Last", developKnown ? count(both.entries) : unknown(),
          developKnown ? size(both.purgeable) : unknown(), developKnown ? percent(both.purgeable, bytes) : "",
        ], [1, 2, 3]));
        totals.append(row(["All history now", `${count(steps)} steps`, size(bytes), ""], [1, 2, 3]));
      },
      columns(roots, open, listed) {
        const share = (e) => percent(e.purgeable, sum(listed().map((x) => x.purgeable)));
        return [
          ["Folder", (e) => e.name],
          ["Clear All", (e) => e.purgeable, size],
          ["Clear Develop", develop, developKnown ? size : unknown],
          ["Share here", (e) => e.purgeable, (v) => share({ purgeable: v })],
          ["History", inFolders, size],
          ["Steps", (e) => e.steps, count],
          ["Photos", (e) => e.photos, count],
          ["Per photo", (e) => (e.photos ? inFolders(e) / e.photos : 0), size],
          ["Largest photo", (e) => e.largest, size],
        ];
      },
    };
  }

  showBreakdown("ai", data.ai, byKind(data.ai, data.ai_kinds,
    ["Denoise", "Remove", "Remove, other", "Masks", "Other", "Unreferenced"], "History cleanup"));
  showBreakdown("previews", data.previews, byKind(data.previews, data.preview_kinds, ["Standard", "1:1",
    "Removed photos", "Other", "Thumbnails", "Database", "Smart, online", "Smart, not found", "Smart, removed",
    "Smart, other"]));
  showBreakdown("history", data.history, historyView(data.history, data.history_develop_known));

  document.querySelectorAll("#tabs button").forEach((button) => {
    button.onclick = () => {
      document.querySelectorAll("#tabs button").forEach((b) => {
        const chosen = b === button;
        b.setAttribute("aria-selected", chosen);
        $(b.dataset.page).hidden = !chosen;
      });
      chart.resize();
    };
  });
  // Lets a link open a page or a group directly: report.html#database, #catalog
  const target = location.hash.slice(1);
  if (["findings", "database"].includes(target) || (["ai", "previews", "history"].includes(target) && data[target])) {
    tabOf(target).click();
    // The hash also names the section, so the browser would scroll past the heading.
    addEventListener("load", () => setTimeout(() => scrollTo(0, 0)));
  }
  else if (overview.some((f) => f.kind === target)) { open = target; draw(); }
})();
