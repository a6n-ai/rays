---
title: "Features"
description: "Everything Rays does: adaptive multi-connection downloads, crash-safe resume, on-device AI sorting, S3 buckets, browser extensions, dl and MCP. Free."
---

Rays is free, open source (AGPL-3.0) and made for macOS 26. There is no account, no ads and no analytics.

## Numbers

| What | Rays |
|---|---|
| Connections per file | 1 to 16, added only while each one makes the file faster |
| Files at once | 1 to 10 |
| A dropped connection | Reconnects at once from its last byte |
| Automatic retries | 5, waiting 2, 5, 15, 30 and 60 seconds |
| A stalled download | Retried after 30 seconds with no data |
| A server that pushes back | Its lower limit is remembered for 7 days |
| Data sent to a6n | A download count when you install or update, and crash reports or feedback only when you email them. No analytics or tracking |
| Price | Free |

How Rays tests its engine, with the script to rerun it: [Benchmarks](/docs/engine/#benchmarks).

## Downloads

- **Paste anything.** Links one per line, separated by commas, a whole CSV, or text with links in it. Rays finds every link. Or drop links and `.webloc` files on the window.
- **Smart splitting.** Big files start on 4 connections. Rays doubles them only while they make the file faster, steps back down when they stop helping, and replaces a connection that is far slower than the others. [How it works](/docs/engine/).
- **Pause, resume, quit.** Downloads continue from the bytes already saved, after a pause, a quit or a crash.
- **Filter and sort** the Downloads list by status or type, with an icon for each file's type. **Remove Missing** clears finished downloads whose file is gone. Double-click a finished download to open it.
- **The add bar** has a **+** menu for everything you can add: links, links on a page, a cloud bucket, a Hugging Face model, and a checksum or mirror. A line above the bar shows what Rays found as you type.
- **Find links on a page.** Paste a page link, choose **Find links on a page…**, and pick which of its files to download.
- **Mirrors.** Several links to the same file on one line become mirrors. Each connection uses the fastest, and a link that fails is dropped.
- **Add it again.** Adding a link whose download failed or is paused retries that row, with the new login from your browser. The add bar says when a link is already in your list.
- **Safe installs.** Downloads are marked as coming from the internet, so macOS Gatekeeper checks apps and installers as it does for a browser.
- **Where from.** Each file records the site it came from, so Get Info shows it under "Where from" and Spotlight finds it by site. The login and anything after a `?` are left out.
- **Spotlight history.** Finished downloads show up in Spotlight by name and site, even after the file is moved or deleted. Picking one shows its file in Finder. Removing a row, or uninstalling Rays, removes it from Spotlight.
- **Run a program when done.** Choose an executable script, or an app, in the Downloads settings. An app opens the file. A script runs with the file's path as its first argument, never through a shell. It also gets `RAYS_FILE`, `RAYS_NAME` and `RAYS_URL`, the link without its login or query. It is off by default.
- **FTP links.** `ftp://` links download in one stream and resume after a drop. Put the login in the link, as `ftp://name:password@host/file`: the password goes to your Keychain and the row keeps only the name. FTP is not encrypted, so the password crosses the network in the clear. SFTP and FTPS are not supported. An FTP link takes no mirrors or headers.
- **Checksum files.** When a `.sha256` file, or a `SHA256SUMS` list that names the file, sits next to a link, Rays checks the download against it and the row says the checksum matched. A mismatch deletes the file and says so. Links with a query, a login or saved headers are not looked up. Turn it off in the Downloads settings.
- **Finder tags.** In the Downloads settings, tag finished files with `Rays`, and optionally with the site they came from. Tags are added to the ones a file already has. The Downloads menu has **Show latest download in Finder** and **Last 7 days of downloads in Finder**, a saved search that finds recent downloads wherever the sorter filed them.
- **Proxy.** One proxy for every download, as `http://`, `https://`, `socks5://` or `socks5h://host:port`. Use `socks5h://` to resolve names through the proxy too. It applies the next time Rays opens. A proxy that asks for a login is not supported, because the setting is stored in plain text. FTP is refused while a proxy is set, because it would go around it. Update checks do not use the proxy.
- **Disk space.** A download that cannot fit says so before it starts.
- **Open at login**, in General settings.
- **Expired links.** When a link stops working partway, **Update link…** takes a fresh one and keeps the bytes already saved if the size matches.
- **Checksums.** Paste a SHA-256 next to a link and Rays checks the file when it finishes.
- **Share menu.** Send links to Rays from the Share menu in Safari and other apps. They wait in the add bar until you press **Download**.
- **Copied links.** Copy a download link anywhere on your Mac and Rays offers to download it.
- **Hugging Face models.** Search Hugging Face, pick a quantization or weights format, and download it, or save it into LM Studio's models folder. **Verify** checks a downloaded model's files against their checksums, offline. [Models](/docs/app/models/)
- **Queues and schedules.** Group downloads into queues, each with its own speed limit and simultaneous count. Run a queue at set times, only on Wi-Fi, while charging or while the Mac is idle, and choose what the Mac does when it finishes. [Queues and schedules](/docs/app/queues/)
- **Speed test and best time.** Measure your speed in about 10 seconds, and see the hours when your connection is usually fastest. Downloads can go to that window with one click. Rays learns it from your real downloads, and the data stays on your Mac. [Speed test and best time](/docs/app/speed/)
- **Speed limit** and how many files download at once.
- **Safe names.** The server's suggested name is cleaned, so a file can never land outside your folder.
- **Share** finished downloads with AirDrop or the Share menu, or drag them out of the window.
- **Remove from List** or **Move to Trash** from each row, or press Delete. Failed downloads have **Retry** and **Remove** buttons. A pill at the top offers **Undo** (also Command-Z).
- **Pages everywhere.** Every long list has pages, with 25, 50, 100 or 200 per page.

## Sorting with on-device AI

- Rays watches Downloads and any folder you add, and moves new files into folders that fit, like Installers, Archives, Images or Work.
- It can rename files from what's inside them. Turn that off to keep every original name.
- Sorting runs on your Mac with Apple's on-device model. File contents and names are never uploaded.
- The Downloads list follows the sorter: a sorted file's row shows where it went.

[Sorter](/docs/app/sorter/)

## Cloud buckets

- Download from Amazon S3, Cloudflare R2, Backblaze B2, Wasabi, MinIO and any S3-compatible service.
- Browse providers, buckets and folders like Finder, as icons or a list.
- Use an AWS CLI profile (saved keys, `aws login` or SSO) or your `cf` login, so Rays stores no secret. Keys you add yourself stay in the macOS Keychain.

[S3 buckets](/docs/s3/)

## Browsers

- Extensions for Chrome, Brave, Edge, Firefox and Zen add **Download with Rays** to the right-click menu.
- A popup on the Rays toolbar button shows whether Rays is connected, lets you paste a link, and updates itself with the store.
- The Browsers page lists every browser on your Mac and sets up any built on Chromium or Firefox, including Brave. Search, a WebKit browser that runs Chrome extensions, works too.
- Optionally hand every browser download to Rays. The browser's copy is cancelled only after Rays accepts the link.

[Browser extension](/docs/app/browser/)

## Command line and AI

- The `dl` command adds downloads, lists them, and sorts or watches folders.
- `dl mcp` is an MCP server, so AI assistants like Claude can download files and sort folders.

[The dl command](/docs/dl/) · [MCP](/docs/mcp/)

## The app

- **Notifications** when downloads finish or fail, with Open, Show in Finder and Retry. Turn them off in the Downloads page's Settings card.
- **Shortcuts.** Seven actions in Shortcuts, Spotlight and Siri with no setup: Add download, Start queue, Stop queue, Run speed test, Pause all, Resume all and Download copied link.
- **Activity in the sidebar.** A dot on **Downloads** while something downloads, and a card with the files, speed and time left.
- The menu bar icon shows the overall percentage, then the speed, while downloading. The Dock icon shows the speed and a badge with the downloads running. The menu bar panel adds links, pauses all, lists the latest four downloads and opens Downloads, Sorter and Cloud.
- Close the window and Rays keeps downloading from the menu bar.
- Updates install themselves: click Update and Rays replaces itself and reopens.
- Install with the DMG or `brew trust a6n-ai/tap && brew install --cask a6n-ai/tap/rays`.
- Uninstall from the General page, which also removes the sorter, browser helpers and `dl`.
- Light, dark or auto appearance, with a choice of accent colour. The app looks like macOS System Settings: a Home page, a card at the top of every page and a folding Settings card for that page's settings. See [Get started](/docs/getting-started/#find-your-way-around).

## What Rays doesn't do

- **Torrents.** Not yet.
- **Video grabbing** from sites like YouTube. Rays downloads files from direct links.
- **Windows or Linux.** Rays is a Mac app. The engine and `dl` are open source if you want to try them elsewhere.
