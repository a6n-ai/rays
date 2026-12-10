const HOST = "ai.a6n.rays";
const MENU_ID = "rays-download";

let clearTimer;
function flash(text, color) {
  clearTimeout(clearTimer);
  chrome.action.setBadgeBackgroundColor({ color });
  chrome.action.setBadgeText({ text });
  clearTimer = setTimeout(() => chrome.action.setBadgeText({ text: "" }), 2000);
}

// Granted only when the user turns on "Send site logins with downloads" in the popup.
const LOGIN = { permissions: ["cookies"], origins: ["<all_urls>"] };

// The cookies the browser itself would send to this one link, as a Cookie header. Nothing else is read.
async function loginHeaders(url) {
  if (!(await chrome.permissions.contains(LOGIN))) return [];
  const cookies = await chrome.cookies.getAll({ url });
  return cookies.length ? [{ name: "Cookie", value: cookies.map((c) => `${c.name}=${c.value}`).join("; ") }] : [];
}

function sendToRays(urls, headers = []) {
  return new Promise((resolve, reject) => {
    chrome.runtime.sendNativeMessage(HOST, headers.length ? { urls, headers } : { urls }, (reply) => {
      if (chrome.runtime.lastError) return reject(new Error(chrome.runtime.lastError.message));
      if (!reply || !reply.ok) return reject(new Error((reply && reply.error) || "no reply from Rays"));
      resolve(reply);
    });
  });
}

async function sendAndReport(urls) {
  try {
    const reply = await sendToRays(urls, urls.length === 1 ? await loginHeaders(urls[0]) : []);
    flash(`+${reply.added}`, "#188038");
    return reply;
  } catch (e) {
    console.error("Rays:", e.message);
    flash("!", "#d93025");
    throw e;
  }
}

// A new store version is applied at once instead of when the browser next restarts the extension.
chrome.runtime.onUpdateAvailable.addListener(() => chrome.runtime.reload());

// Tells Rays this browser has the extension: macOS keeps the app out of browsers' profile folders. "urls": []
// keeps an older helper, which only adds links, answering ok.
function checkIn() {
  const version = chrome.runtime.getManifest().version;
  chrome.runtime.sendNativeMessage(HOST, { ping: true, urls: [], version }, () => void chrome.runtime.lastError);
}
chrome.runtime.onStartup.addListener(checkIn);
chrome.runtime.onInstalled.addListener(checkIn);

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({ id: MENU_ID, title: "Download with Rays", contexts: ["link", "page"] });
});

chrome.contextMenus.onClicked.addListener((info) => {
  if (info.menuItemId !== MENU_ID) return;
  if (!info.linkUrl) return flash("!", "#d93025");
  sendAndReport([info.linkUrl]).catch(() => {});
});

// Links the browser downloads itself after Rays couldn't be reached, so they aren't sent again.
const retry = new Set();

chrome.downloads.onCreated.addListener(async (item) => {
  const url = item.finalUrl || item.url;
  if (retry.delete(url)) return;
  const { sendAll } = await chrome.storage.local.get("sendAll");
  if (!sendAll) return;
  if (!/^https?:/i.test(url) || item.mime === "text/html") return;
  // Stop the browser's copy before the round trip to Rays: that takes long enough for a small file to finish.
  await chrome.downloads.pause(item.id).catch(() => {});
  try {
    await sendAndReport([url]);
  } catch {
    // Rays isn't reachable: let the browser keep the file, or fetch it again if it can't pick up where it stopped.
    await chrome.downloads.resume(item.id).catch(() => {
      retry.add(url);
      return chrome.downloads.download({ url });
    });
    return;
  }
  const [now] = await chrome.downloads.search({ id: item.id });
  if (now?.state === "complete") await chrome.downloads.removeFile(item.id).catch(() => {});
  else await chrome.downloads.cancel(item.id).catch(() => {});
  await chrome.downloads.erase({ id: item.id });
});
