const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const input = document.querySelector("#url");
const button = document.querySelector("#go");
const list = document.querySelector("#list");

const rows = new Map();
const active = new Set();
let nextId = 0;

function addRow(id, url) {
  const li = document.createElement("li");
  const name = document.createElement("strong");
  const bar = document.createElement("progress");
  const status = document.createElement("div");
  const actions = document.createElement("span");
  const pause = document.createElement("button");
  const cancel = document.createElement("button");
  name.textContent = url.split("/").pop() || url;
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

async function start(row) {
  row.li.dataset.state = "active";
  row.pause.textContent = "Pause";
  row.status.textContent = "Starting…";
  try {
    const saved = await invoke("download_file", {
      id: row.id,
      url: row.url,
      folder: localStorage.getItem("folder"),
      connections: Number(localStorage.getItem("connections") || 8),
      sort: localStorage.getItem("sort") !== "false",
    });
    row.li.dataset.state = "done";
    row.bar.value = 100;
    row.status.textContent = `Saved to ${saved}`;
    row.actions.remove();
    active.delete(row.url);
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
  row.bar.value = (done / total) * 100;
  row.status.textContent = `${(done / 1e6).toFixed(1)} of ${(total / 1e6).toFixed(1)} MB`;
});

button.addEventListener("click", () => {
  const url = input.value.trim();
  if (!url || active.has(url)) return;
  active.add(url);
  input.value = "";
  start(addRow(nextId++, url));
});


input.addEventListener("keydown", (e) => {
  if (e.key === "Enter") button.click();
});

document.querySelectorAll(".filter").forEach((f) => {
  f.addEventListener("click", () => {
    document.querySelector(".filter.selected").classList.remove("selected");
    f.classList.add("selected");
    list.dataset.filter = f.dataset.filter;
  });
});


// Settings and theme
const theme = document.querySelector("#theme");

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
document.querySelector("#open-settings").addEventListener("click", () => {
  document.querySelector("#settings").showModal();
});

// Collapsible sidebar
document.body.classList.toggle("collapsed", localStorage.getItem("collapsed") === "true");
document.querySelector("#toggle").addEventListener("click", () => {
  const collapsed = document.body.classList.toggle("collapsed");
  localStorage.setItem("collapsed", collapsed);
});

// Bring back the saved list
invoke("history").then((items) => {
  for (const [url, state, saved] of items) {
    const row = addRow(nextId++, url);
    row.li.dataset.state = state;
    if (state === "done") {
      row.bar.value = 100;
      row.status.textContent = `Saved to ${saved}`;
      row.actions.remove();
    } else {
      active.add(url);
      row.status.textContent = state === "paused" ? "Paused" : "Failed";
      row.pause.textContent = state === "paused" ? "Resume" : "Retry";
    }
  }
});

const folder = document.querySelector("#folder");
const connections = document.querySelector("#connections");
folder.textContent = localStorage.getItem("folder") || "Downloads";
connections.value = localStorage.getItem("connections") || "8";

folder.addEventListener("click", async () => {
  const picked = await window.__TAURI__.dialog.open({ directory: true });
  if (!picked) return;
  localStorage.setItem("folder", picked);
  folder.textContent = picked;
});
connections.addEventListener("change", () => localStorage.setItem("connections", connections.value));

const updateButton = document.querySelector("#update");
updateButton.addEventListener("click", async () => {
  updateButton.disabled = true;
  updateButton.textContent = "Checking…";
  try {
    const update = await window.__TAURI__.updater.check();
    if (!update) {
      updateButton.textContent = "You're up to date";
    } else {
      updateButton.textContent = `Installing ${update.version}…`;
      await update.downloadAndInstall(); // Windows closes the app to install
    }
  } catch (error) {
    updateButton.textContent = "Update check failed";
    console.error(error);
  }
  updateButton.disabled = false;
});


// Links sent by the browser extension
function receive(links) {
  for (const link of links || []) {
    const url = new URL(link).searchParams.get("url");
    if (url && /^https?:\/\//i.test(url)) input.value = url;
  }
}
window.__TAURI__.deepLink.getCurrent().then(receive);
window.__TAURI__.deepLink.onOpenUrl(receive);

const sort = document.querySelector("#sort");
sort.checked = localStorage.getItem("sort") !== "false";
sort.addEventListener("change", () => localStorage.setItem("sort", sort.checked));

const limit = document.querySelector("#limit");
const applyLimit = () => invoke("set_speed_limit", { bytesPerSecond: Number(limit.value) });
limit.value = localStorage.getItem("limit") || "0";
applyLimit();
limit.addEventListener("change", () => {
  localStorage.setItem("limit", limit.value);
  applyLimit();
});