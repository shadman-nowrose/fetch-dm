async function openInFetch(url, name = "") {
  const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (!tab) return;
  const link = `fetch-dm://add?url=${encodeURIComponent(url)}&name=${encodeURIComponent(name)}`;
  chrome.tabs.update(tab.id, { url: link });
}

async function showState() {
  const { off } = await chrome.storage.local.get("off");
  chrome.action.setBadgeText({ text: off ? "off" : "" });
}

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({ id: "fetch", title: "Download with Fetch", contexts: ["link"] });
  });
  showState();
});
chrome.runtime.onStartup.addListener(showState);

chrome.contextMenus.onClicked.addListener((info) => openInFetch(info.linkUrl));

chrome.action.onClicked.addListener(async () => {
  const { off } = await chrome.storage.local.get("off");
  await chrome.storage.local.set({ off: !off });
  showState();
});

async function catchDownload(item) {
  const { off } = await chrome.storage.local.get("off");
  const url = item.finalUrl || item.url;
  if (off || item.state !== "in_progress" || !/^https?:/i.test(url)) return;
  await chrome.downloads.cancel(item.id);
  await chrome.downloads.erase({ id: item.id });
  await openInFetch(url, item.filename);
}

chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
  suggest();
  catchDownload(item);
});