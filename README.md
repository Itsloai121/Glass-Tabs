<div align="center">

<img src="assets/banner.svg" alt="Glass Tabs: your tabs, as glass bubbles one click away" width="100%">

<br>

**A Brave extension that shows your tabs as floating glass bubbles, with a search bar for your tabs and the web. Its brain is written in Rust.**

![Rust](https://img.shields.io/badge/Rust-WebAssembly-A855F7?style=for-the-badge) ![Platform](https://img.shields.io/badge/platform-Brave-A855F7?style=for-the-badge) ![Version](https://img.shields.io/badge/version-2.0.1-A855F7?style=for-the-badge) ![License](https://img.shields.io/badge/license-MIT-A855F7?style=for-the-badge)

| 182 KB | 75 of 75 | 13 | 0 |
|:---:|:---:|:---:|:---:|
| download | browser checks match version 1 | Rust unit tests | servers, accounts or trackers |

[Introduction](#-part-1--introduction) · [Use it safely](#-part-2--how-to-use-it-and-run-it-safely) · [How it works](#-part-3--deep-dive-how-it-works) · [Security & scope](#-part-4--security-scope--metadata)

<img src="assets/demo.gif" alt="The button opens into bubbles, a tab is closed, a search finds a tab by its title, and the button is dragged to the corner" width="85%">

<sub>The real extension on made-up sample pages.</sub>

</div>

---

## 💡 Part 1 · Introduction

### The problem

With twenty tabs open, each one shrinks to a tiny icon. You click through them to find the right one, and your mouse goes to the top of the screen every time.

### The idea

One small ••• button floats on every page. Click it, and your tabs grow out of it as glass bubbles with their full names. Start typing, and only the matching ones stay.

<img src="assets/tabs-by-name.svg" alt="Tabs shrink to tiny icons. One small button waits on every page. A click shows every tab by name." width="100%">

| What you get | Why it helps |
|---|---|
| **Every tab as a bubble with its name** | You read the names instead of guessing from icons |
| **Search in your tabs** | Type a few letters of a title or a site and press Enter |
| **Search the web or open a site** | The same bar does both, in a new tab next to yours |
| **Close and open tabs** | Without going up to the tab bar |
| **A button you can drag** | It stays where you put it, on every page |
| **Two shortcuts** | <kbd>Alt</kbd>+<kbd>S</kbd> starts a search from anywhere, even inside an AI chat |

### The goal

> Reach any tab in a second, from wherever your mouse or your hands already are.

### Version 1 and version 2

Version 1 was written in JavaScript. Version 2 does the same things with its logic in Rust, which the browser runs as WebAssembly (a compact format for fast code). Both were tested with the same script, on the same computer.

| | Version 1 (JavaScript) | Version 2 (Rust) |
|---|:---:|:---:|
| **The same scenario in a real browser** | 75 results | the same 75 results |
| **JavaScript written by hand** | 1,474 lines | about 120 lines |
| **Script time when a page opens** | 4.7 ms | 16.1 ms, once |
| **Script time to open the bubbles** | 5.9 ms | 14.1 ms |
| **A tab opened in the background** | loads the button right away | loads almost nothing until you look at it |
| **Middle click on a long page** | the browser swallows it | closes the tab |
| **Site icons** | a website that knew the extension's address could read them | closed to websites |

<sub>Measured in December 2026 in a hidden Brave window. Rust is not faster here: starting it costs each page about 11 ms more. What it brings is code where the compiler catches mistakes, and logic that can be tested without a browser.</sub>

---

## 🚀 Part 2 · How to use it and run it safely

### What you need

| Requirement | Why |
|---|---|
| An up-to-date Brave | The browser it was made for and tested in |
| Nothing else | The download is ready to use |

### Install

**1.** Download `glass-tabs-2.0.1.zip` from the [Releases page](https://github.com/Itsloai121/Glass-Tabs/releases) and unzip it. Keep the `glass-tabs` folder somewhere it can stay: Brave reads it from there.

**2.** Open this address in Brave:

```text
brave://extensions
```

**3.** Turn on **Developer mode** (top right), click **Load unpacked** and choose the `glass-tabs` folder.

You should see the Glass Tabs card in the list, and a small ••• button at the bottom of your open pages.

### Use it

| Do this | And this happens |
|---|---|
| Click •••, or press <kbd>Alt</kbd>+<kbd>Q</kbd> | Your tabs open as bubbles. The same again closes them |
| Click a bubble | You go to that tab |
| Click its ×, or click it with the middle button | The tab closes |
| Click **+** | A new tab |
| Press <kbd>Alt</kbd>+<kbd>S</kbd>, or type while the bubbles are open | The search starts |
| <kbd>↑</kbd> <kbd>↓</kbd> and <kbd>Enter</kbd> | Choose a result and open it |
| Type an address such as `example.com` | Enter opens that site |
| Drag ••• | It stays there on every page |
| Right-click the toolbar button | **Hide / show the ••• button on this site** |

### Run it safely

> [!WARNING]
> Glass Tabs asks for access to **every website**, because its button shows on all of them. An extension with that access can see your pages, so only install a copy you trust: download it from this repo, or build it yourself.

- ✅ Compare the download's checksum with the one on the Releases page:

```powershell
Get-FileHash .\glass-tabs-2.0.1.zip -Algorithm SHA256
```

- ✅ To limit it, open its **Details** in `brave://extensions` and change **Site access**.

> [!TIP]
> On Brave's own pages, such as settings, no extension may show anything. Click the toolbar button there, and the same bubbles drop down from it.

<details>
<summary><b>Build it yourself</b></summary>

<br>

You need [Rust](https://rustup.rs). Add its WebAssembly target once:

```powershell
rustup target add wasm32-unknown-unknown
```

Then, in the project folder:

```powershell
cargo xtask
```

It ends with a line that starts with `Ready:`, and `dist\glass-tabs` is the folder to load in Brave.

Run the unit tests:

```powershell
cargo test
```

Run the whole scenario in a hidden, muted Brave (Python 3, no packages):

```powershell
python tests\compare.py dist\glass-tabs result.json
```

`result.json` lists what happened. Run it on two builds and compare the files. A line that starts with `never happened` is a failure.

</details>

<details>
<summary><b>Something went wrong?</b></summary>

<br>

| What you see | What to do |
|---|---|
| No button on one site | You may have hidden it there. Right-click the toolbar button and choose **Hide / show** |
| No button on Brave's own pages | The browser doesn't allow it. Use the toolbar button |
| No button at all after moving the folder | Click **Load unpacked** again and choose its new place |
| <kbd>Alt</kbd>+<kbd>Q</kbd> does nothing | Another extension may use it. Set it in `brave://extensions/shortcuts` |
| A word opens a site instead of a search | It looks like an address. Add a space or another word |

</details>

---

## 🔬 Part 3 · Deep-dive: how it works

### The big picture

```mermaid
flowchart LR
    A["You press •••<br>or Alt+S"] --> B["Button<br>in the page"]
    B -- "asks for tabs" --> C["Background"]
    C -- "live tab list" --> B
    B --> D["Bubbles<br>and search"]
```

**1. A small loader waits in each page.** It starts before the website's own code, so it hears <kbd>Alt</kbd>+<kbd>S</kbd> first. It brings in the Rust part when you look at the tab.

**2. The button asks for your tabs.** Only while the bubbles are open is there a line to the background, which sends the list again whenever a tab changes.

**3. The search filters while you type.** Every word has to appear in the title or the site's name. The matching letters light up, and what you typed is also offered as a web search or an address.

**4. Your letters stay yours.** While you search, the website doesn't hear the keys. AI chats often pull the cursor back into their own box, so Glass Tabs takes it back, and returns it when you close the bubbles.

<details>
<summary><b>Where Rust ends and JavaScript begins</b></summary>

<br>

A browser starts every extension with JavaScript, so a little of it has to stay:

| File | Why it can't be Rust |
|---|---|
| `content.js` | Loads the Rust code into a page, and catches <kbd>Alt</kbd>+<kbd>S</kbd> before that code is there |
| `background.js` | The browser wants every listener in place at once, before Rust has loaded |
| `popup.js` | A few lines that start the toolbar dropdown |

Everything else is Rust: the button, dragging, the bubbles, the search, the dropdown and the background.

</details>

<details>
<summary><b>How typing becomes a site or a search</b></summary>

<br>

| You type | Enter without a matching tab |
|---|---|
| `example.com` | opens `https://example.com` |
| `localhost:3000` or `192.168.1.1` | opens it with `http://` |
| `brave://settings` | opens that page |
| `notes.txt` | searches the web, because it looks like a file |
| `lemon pasta` | searches the web with your own search engine |

</details>

<details>
<summary><b>What each file does</b></summary>

<br>

```text
crates/core/        the rules, with no browser in them (tested with cargo test)
  find.rs           which tabs match, and which letters light up
  go.rs             a site or a web search
  keys.rs           which keys mean something
  place.rs          where the button and the bubbles go
crates/web/         the browser's functions, events and timers for Rust
crates/ui/          the bubbles and the search bar, used in pages and in the dropdown
crates/page/        the ••• button in web pages
crates/app/         the background and the toolbar dropdown
extension/          manifest, thin JavaScript, dropdown page and icons
xtask/              the build command
tests/compare.py    the browser scenario
```

</details>

---

## 🔒 Part 4 · Security, Scope & Metadata

### Security

| Question | Answer |
|---|---|
| **What does it read?** | Titles, addresses and icons of your open tabs. It listens for its shortcuts on every page, and uses what you type only while the bubbles are open. It never saves it |
| **What does it change?** | It opens, closes and switches tabs when you ask. In pages it only adds its button |
| **Does it use the internet?** | It has no server and sends nothing out. A web search goes to your search engine when you press Enter |
| **What does it keep?** | On your computer: the button's place, the sites where you hid it, and the dropdown's height |
| **Can websites see your tabs?** | No. The bubbles live in a closed box, and the extension's address changes with every session, so websites can't open its files or icons |

<details>
<summary><b>Every permission and its reason</b></summary>

<br>

| Permission | Why |
|---|---|
| **All websites** | The button shows everywhere |
| `tabs` | To list, open, close and switch tabs |
| `scripting` | To reach tabs that were open before you installed it |
| `storage` | To remember the few things above |
| `favicon` | To show each site's icon |
| `contextMenus` | For **Hide / show** in the toolbar button's menu |
| `search` | To search with your own search engine |

</details>

To remove everything, click **Remove** in `brave://extensions` and delete the folder.

**Found a bug?** Open an [issue](https://github.com/Itsloai121/Glass-Tabs/issues). **Found a security problem?** Report it privately from the repo's [Security tab](https://github.com/Itsloai121/Glass-Tabs/security), so it can be fixed before everyone knows about it.

### Scope

| ✅ It does | ❌ It doesn't |
|---|---|
| Show the tabs of the current window | Show tabs of other windows |
| Search titles and site names | Search the text inside pages |
| Work on strict sites and AI chats, such as GitHub, ChatGPT and Gemini | Replace or hide the browser's own tab bar |

**Known limits:** tested in Brave on Windows only. Other Chromium browsers (version 130 or newer) may work but weren't tested. If you press <kbd>Alt</kbd>+<kbd>S</kbd> in the first moment after a page opens, the bubbles can take a second to appear.

### Metadata

| | |
|---|---|
| **Version** | 2.0.1 |
| **Status** | Working |
| **Language** | Rust, with a little JavaScript, HTML and CSS |
| **Tested on** | Brave on Windows 11 |
| **License** | [MIT](LICENSE) |
| **Author** | [Itsloai121](https://github.com/Itsloai121) |

<details>
<summary><b>Changelog</b></summary>

<br>

| Version | What changed |
|---|---|
| **2.0.1** | The download no longer contains folder names from the computer it was built on. Nothing else changed |
| **2.0.0** | Rewritten in Rust. Same features and look. Middle click works on long pages, websites can't reach the site icons, and background tabs load almost nothing until you look at them |
| **1.6.1** | The last JavaScript version |

</details>

---

<div align="center">

**More from Itsloai121**

[Glass Sound](https://github.com/Itsloai121/Glass-Sound): every sound in your browser, in one glass bubble
<br>
[AUB Extension](https://github.com/Itsloai121/AUB_Extension): see how much of your Claude and ChatGPT limits you have used, right on the chat page

</div>
