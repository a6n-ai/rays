---
title: "Organize your Downloads folder automatically"
description: "Rays sorts new files on your Mac into Work, Images, Installers and more with on-device AI, and can rename them from their content. Set it up in a minute."
---

The sorter watches the folders you choose. A few seconds after a new file arrives, it moves it into a folder that fits it, inside the watched folder:

| Folder | What goes there |
|---|---|
| Work | Anything about a business or job: invoices, orders, reports, specs, data exports |
| Personal | Your own documents: IDs, bank statements, receipts, medical, certificates |
| Images | Photos, screenshots, logos, wallpapers |
| Installers | Apps, disk images, packages, VPN profiles |
| Archives | Zip, tar, rar and other compressed files |
| Media | Audio and video |
| Code | Source code and scripts |
| AI Models | Loose model files, sorted into a subfolder by type (see below) |
| Other | Manuals, articles, ebooks, anything else |

Model files go into a subfolder by type:

- `.gguf` → GGUF
- `.safetensors` → Safetensors
- `.onnx` → ONNX
- `.mlmodel` → Core ML
- `.tflite` → TFLite
- `.ckpt`, `.pt` and `.pth` → PyTorch

They keep their names and are not checked for duplicates. Model folders, like one Rays downloaded from [Models](/docs/app/models/), are left alone.

Like other categories, AI Models can go to another folder under **Where files go**.

Sorting runs on your Mac with Apple's on-device model. Nothing is uploaded.

## Set up

Open **Sorter** in the sidebar. The page card has **Add folder…**, **Sort all now** and a **⋯** menu. Below it, the folding **Settings** card has:

- **On-device AI**: shows that Apple Intelligence is ready. While it isn't, this status moves above the Settings card, and watched folders show **Sorting by type only**.
- **Sort new files after**: how long Rays waits after a file arrives, so you can open or move it first. 10 seconds is recommended.
- **Rename files from their content**: gives files clear names from what is inside them. Turn it off to keep original names; files are still sorted.
- **Remove sorter**: **Remove…** stops sorting every folder.
- **Your rules**: a file name pattern, where `*` matches anything, and a folder inside the watched folder, such as `report_*.csv` to `Work/Billing`. A pattern of `from:github.com` matches files that came from that site or its sub-domains, read from the file's Where-from attribute: use it with `Dev/Github` to file everything from GitHub together. They come before the built-in rules, keep the file name and need no AI. Duplicates are still set aside first.
- **Cleaner**, its own page in the sidebar: lists duplicates and installers older than 30 days in your watched folders. Tick what you want and move it to the Trash.
- **Not sorted yet**: files the sorter skipped that are still in a watched folder, with the reason. The **+** button on a file fills in a rule for files named like it; type the folder and add it.
- **Watched folders**, below the Settings card: the folders Rays watches. A row's menu has **Sort now**, **Show in Finder** and **Stop watching…**. Use **Add folder…** in the page card to add more.

Files that were in a folder before you added it stay where they are. To sort those too, run `dl sort FOLDER --all`.

## Choose where a category goes

Click a folder row to open it. Under **Where files go**, pick a category to send it to another folder (for example Work to `~/Documents/Work`), use the default folder inside, or show it in Finder.

## Browse sorted files

- **Sorted files** (a row with a › arrow under the Settings card): your sorted folders as a Finder-style list or as icons. Double-click a folder to open it, or a file to open it in its app. Right-click for **Open**, **Show in Finder** and **Copy Path**.
- **Recently sorted**, on the Sorter page: the latest moves. Double-click a row to open the file; the round folder button shows it in Finder. On hover, **Move Back** returns the file to the folder it came from, under its original name, and the sorter leaves it there. **⋯** adds AirDrop, Share and Copy Path.
- A file moved or deleted since it was sorted shows **Moved or deleted since**; its round button removes it from the list, and **Remove Missing** clears them all. This hides the row in Rays only.

## Update older sorter setups

If you used the sorter before it was built into Rays, the Sorter page shows **Update all**. It switches those folders to the sorter inside Rays. Nothing is moved.
