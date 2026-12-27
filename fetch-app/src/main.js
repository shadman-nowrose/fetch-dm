const { invoke } = window.__TAURI__.core;

const input = document.querySelector("#url");
const button = document.querySelector("#go");
const status = document.querySelector("#status");

button.addEventListener("click", async () => {
  button.disabled = true;
  status.textContent = "Downloading…";
  try {
    const saved = await invoke("download_file", { url: input.value.trim() });
    status.textContent = `Saved to ${saved}`;
  } catch (error) {
    status.textContent = `Error: ${error}`;
  }
  button.disabled = false;
});