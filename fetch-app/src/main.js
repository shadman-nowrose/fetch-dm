const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (selector) => document.querySelector(selector);

const input = $("#url");
const button = $("#go");
const list = $("#list");
const search = $("#search");
const rows = new Map();
const active = new Set();
let nextId = 0;

const mb = (bytes) => `${(bytes / 1e6).toFixed(1)} MB`;

function matchSearch(row) {
  row.li.hidden = !row.li.querySelector("strong").textContent.toLowerCase().includes(search.value.toLowerCase());
}

function addRow(id, url, title) {
  const li = document.createElement("li");
  const name = document.createElement("strong");
  const bar = document.createElement("progress");
  const status = document.createElement("div");
  const actions = document.createElement("span");
  const pause = document.createElement("button");
  const cancel = document.createElement("button");
  name.textContent = title || url.split("/").pop() || url;
  bar.max = 100;
  bar.value = 0;
  pause.textContent = "Pause";
  cancel.textContent = "Cancel";
  actions.className = "actions";
  actions.append(pause, cancel);
  li.append(name, bar, status, actions);
  list.prepend(li);
  const row = { id, url, li, bar, status, pause, actions, cancelled: false };
  rows.set(id, row);
  matchSearch(row);

  pause.addEventListener("click", () => {
    if (li.dataset.state === "active") invoke("stop_download", { id });
    else start(row);
  });
  cancel.addEventListener("click", () => {
    row.cancelled = true;
    if (li.dataset.state === "active") invoke("stop_download", { id });
    else remove(row);
  });
  return row;
}

async function remove(row) {
  await invoke("discard_download", { url: row.url });
  row.li.remove();
  rows.delete(row.id);
  active.delete(row.url);
}

async function showDone(row, saved) {
  row.li.dataset.state = "done";
  row.bar.value = 100;
  const openFile = document.createElement("button");
  openFile.textContent = "Open file";
  openFile.addEventListener("click", async () => {
    try {
      await window.__TAURI__.opener.openPath(saved);
    } catch (error) {
      row.status.textContent = `Couldn't open the file: ${error}`;
    }
  });
  const openFolder = document.createElement("button");
  openFolder.textContent = "Open folder";
  openFolder.addEventListener("click", () => window.__TAURI__.opener.revealItemInDir(saved));
  row.actions.replaceChildren(openFile, openFolder);
  const size = await invoke("file_size", { path: saved });
  row.status.textContent = size ? `${mb(size)} · ${saved}` : `File moved or deleted · ${saved}`;
}

async function start(row) {
  row.li.dataset.state = "active";
  row.pause.textContent = "Pause";
  row.status.textContent = "Starting…";
  row.last = null;
  row.speed = 0;
  try {
    const saved = await invoke("download_file", {
      id: row.id,
      url: row.url,
      folder: localStorage.getItem("folder"),
      connections: Number(localStorage.getItem("connections") || 8),
      sort: localStorage.getItem("sort") !== "false",
      name: row.name,
      picked: row.picked,
    });
    active.delete(row.url);
    await showDone(row, saved);
  } catch (error) {
    if (row.cancelled) return remove(row);
    const paused = error === "stopped";
    row.li.dataset.state = paused ? "paused" : "error";
    row.status.textContent = paused ? "Paused" : `Error: ${error}`;
    row.pause.textContent = paused ? "Resume" : "Retry";
  }
}

listen("progress", ({ payload: [id, done, total] }) => {
  const row = rows.get(id);
  if (!row || !total || row.li.dataset.state !== "active") return;
  const now = Date.now();
  if (!row.last) {
    if (done) row.last = { done, now };
  } else if (now - row.last.now >= 1000) {
    row.speed = ((done - row.last.done) * 1000) / (now - row.last.now);
    row.last = { done, now };
  }
  row.bar.value = (done / total) * 100;
  row.status.textContent = `${mb(done)} of ${mb(total)} · ${mb(row.speed)}/s`;
});

// Search and clear
search.addEventListener("input", () => rows.forEach(matchSearch));

$("#clear").addEventListener("click", async () => {
  for (const row of [...rows.values()]) {
    if (row.li.dataset.state !== "done") continue;
    // If the same link is downloading again, keep its saved record
    if (!active.has(row.url)) await invoke("discard_download", { url: row.url });
    row.li.remove();
    rows.delete(row.id);
  }
});

// New download pop-up
const add = $("#add");
let pendingUrl = "";
let picked = null;

button.addEventListener("click", () => {
  const url = input.value.trim();
  if (!url || active.has(url) || add.open) return;
  pendingUrl = url;
  picked = null;
  let name = url.split(/[?#]/)[0].split("/").pop() || "download.bin";
  try { name = decodeURIComponent(name); } catch {}
  $("#name").value = name;
  $("#pick").textContent = localStorage.getItem("folder") || "Downloads";
  add.returnValue = "";
  add.showModal();
});

$("#pick").addEventListener("click", async () => {
  const chosen = await window.__TAURI__.dialog.open({ directory: true });
  if (!chosen) return;
  picked = chosen;
  $("#pick").textContent = chosen;
});

add.addEventListener("close", () => {
  if (add.returnValue !== "ok") return;
  active.add(pendingUrl);
  input.value = "";
  const name = $("#name").value.trim();
  const row = addRow(nextId++, pendingUrl, name);
  row.name = name;
  row.picked = picked;
  start(row);
});

input.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    button.click();
  }
});

document.querySelectorAll(".filter").forEach((f) => {
  f.addEventListener("click", () => {
    $(".filter.selected").classList.remove("selected");
    f.classList.add("selected");
    list.dataset.filter = f.dataset.filter;
  });
});

// Settings
const theme = $("#theme");
const folder = $("#folder");
const connections = $("#connections");
const sort = $("#sort");
const limit = $("#limit");

function applyTheme(value) {
  if (value === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = value;
  theme.value = value;
}
applyTheme(localStorage.getItem("theme") || "system");
theme.addEventListener("change", () => {
  localStorage.setItem("theme", theme.value);
  applyTheme(theme.value);
});
$("#open-settings").addEventListener("click", () => $("#settings").showModal());
window.__TAURI__.app.getVersion().then((v) => ($("#version").textContent = `Version ${v}`));

folder.textContent = localStorage.getItem("folder") || "Downloads";
folder.addEventListener("click", async () => {
  const chosen = await window.__TAURI__.dialog.open({ directory: true });
  if (!chosen) return;
  localStorage.setItem("folder", chosen);
  folder.textContent = chosen;
});

connections.value = localStorage.getItem("connections") || "8";
connections.addEventListener("change", () => localStorage.setItem("connections", connections.value));

sort.checked = localStorage.getItem("sort") !== "false";
sort.addEventListener("change", () => localStorage.setItem("sort", sort.checked));

const applyLimit = () => invoke("set_speed_limit", { bytesPerSecond: Number(limit.value) });
limit.value = localStorage.getItem("limit") || "0";
applyLimit();
limit.addEventListener("change", () => {
  localStorage.setItem("limit", limit.value);
  applyLimit();
});

// Collapsible sidebar
document.body.classList.toggle("collapsed", localStorage.getItem("collapsed") === "true");
$("#toggle").addEventListener("click", () => {
  localStorage.setItem("collapsed", document.body.classList.toggle("collapsed"));
});

// Updates
const updateButton = $("#update");
updateButton.addEventListener("click", async () => {
  updateButton.disabled = true;
  updateButton.textContent = "Checking…";
  try {
    const update = await window.__TAURI__.updater.check();
    if (!update) {
      updateButton.textContent = "You're up to date";
    } else {
      updateButton.textContent = `Installing ${update.version}…`;
      await update.downloadAndInstall();
    }
  } catch (error) {
    updateButton.textContent = "Update check failed";
    console.error(error);
  }
  updateButton.disabled = false;
});

// Links sent by the browser extension open the pop-up; you still confirm
async function receive(links) {
  for (const link of links || []) {
    const params = new URL(link).searchParams;
    const url = params.get("url");
    if (!url || !/^https?:\/\//i.test(url) || add.open) continue;
    input.value = url;
    const appWindow = window.__TAURI__.window.getCurrentWindow();
    await appWindow.unminimize();
    await appWindow.setFocus();
    button.click();
    const name = params.get("name");
    if (name && add.open) $("#name").value = name;
  }
}
window.__TAURI__.deepLink.getCurrent().then(receive);
window.__TAURI__.deepLink.onOpenUrl(receive);

// Bring back the saved list
invoke("history").then((items) => {
  for (const [url, state, saved] of items) {
    const row = addRow(nextId++, url, saved.split("\\").pop());
    if (state === "done") {
      showDone(row, saved);
    } else {
      active.add(url);
      row.li.dataset.state = state;
      row.status.textContent = state === "paused" ? "Paused" : "Failed";
      row.pause.textContent = state === "paused" ? "Resume" : "Retry";
    }
  }
});