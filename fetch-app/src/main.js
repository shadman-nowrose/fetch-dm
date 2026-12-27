const { invoke } = window.__TAURI__.core;

const input = document.querySelector("#url");
const button = document.querySelector("#go");
const status = document.querySelector("#status");

button.addEventListener("click", async () => {
  button.disabled = true;
  status.textContent = "Downloading…";
  try {
    const saved = await invoke("download_file", { url: input.value.trim() });
    bar.value = 100;
    status.textContent = `Saved to ${saved}`;
  } catch (error) {
    status.textContent = `Error: ${error}`;
  }
  button.disabled = false;
});


const bar = document.querySelector("#bar");

window.__TAURI__.event.listen("progress", ({ payload: [done, total] }) => {
  if (!total) return;
  bar.value = (done / total) * 100;
  status.textContent = `${(done / 1e6).toFixed(1)} of ${(total / 1e6).toFixed(1)} MB`;
});