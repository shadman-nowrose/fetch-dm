chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({ id: "fetch", title: "Download with Fetch", contexts: ["link"] });
});

chrome.contextMenus.onClicked.addListener((info, tab) => {
  chrome.tabs.update(tab.id, { url: "fetch-dm://add?url=" + encodeURIComponent(info.linkUrl) });
});
