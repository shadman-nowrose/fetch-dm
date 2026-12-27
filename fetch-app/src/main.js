const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const input = document.querySelector("#url");
const button = document.querySelector("#go");
const list = document.querySelector("#list");

const rows = new Map(); // id -> the parts of one row
const active = new Set(); // links downloading right now
let nextId = 0;

function addRow(id, url) {
  const li = document.createElement("li");
  const name = document.createElement("strong");
  const bar = document.createElement("progress");
  const status = document.createElement("div");
  name.textContent = url.split("/").pop() || url;
  bar.max = 100;
  bar.value = 0;  
  status.textContent = "Starting…";
  li.dataset.state = "active";
  li.append(name, bar, status);
  list.prepend(li);
  rows.set(id, { li, bar, status });
}

listen("progress", ({ payload: [id, done, total] }) => {
  const row = rows.get(id);
  if (!row || !total) return;
  row.bar.value = (done / total) * 100;
  row.status.textContent = `${(done / 1e6).toFixed(1)} of ${(total / 1e6).toFixed(1)} MB`;
});

button.addEventListener("click", async () => {
  const url = input.value.trim();
  if (!url || active.has(url)) return;
  const id = nextId++;
  active.add(url);
  addRow(id, url);
  input.value = "";

  const row = rows.get(id);
  try {
    const saved = await invoke("download_file", { id, url });
    row.bar.value = 100;
    row.status.textContent = `Saved to ${saved}`;
    row.li.dataset.state = "done";
  } catch (error) {
    row.status.textContent = `Error: ${error}`;
    row.li.dataset.state = "error";
  }
  rows.delete(id); // ignore late progress events
  active.delete(url);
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