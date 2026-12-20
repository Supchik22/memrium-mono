# Memrium extensions

**Status, 2026-12-20:** a fourth extension point works: **Quick Look** (`plugins/icalook`: Space on a `.ics` shows its events
as a page). A Quick Look extension declares `extends = ["quicklook"]` and `types` (extensions such as `ics`, MIME types such
as `text/calendar`, or families such as `audio/*`), and exports `show`: it is handed the name, the type, the real size and
the first 8 MiB of the file, and answers with a picture (PNG, JPEG or WebP), lines of text, a Markdown page and name/value
facts. Pressing Space on the file is what hands it over, for that call only; the extension reaches nothing else. It is asked
before what is built in, and when it says it has nothing, or crashes, the built-in preview is shown. The card says
"Shown by <id>". It works wherever `memrium-quicklook` is used (Files, the list of downloads in the browser). The host
checks the answer (a picture is only what its first bytes say, 8 MiB at most; 300 lines; 256 KiB of Markdown; 12 facts) and
the program decodes a picture with limits of its own. Build with `plugins/icalook/build.sh`, then
`memrium_plugins install plugins/icalook/target/package`. Tested in the host with the real sandbox, and end to end with the
host running (`cargo test -p memrium-quicklook -- --ignored`); not seen live.

**Status, 2026-12-16:** a third extension point works: **the browser** (`plugins/ask-claude`, what used to be built
into it). A browser extension declares `extends = ["browser"]` and exports `commands` and `handle`; it gets no page by
itself: the person runs its command and drags over an area, the program keeps the picture, and the extension may have it
handed to the person's assistant (`claude -p`, run by the host), mark words on the page, and draw a card (a field,
text, buttons). The switch that lets the assistant run commands is the person's, kept by the host; the extension cannot
turn it on. Build with `plugins/ask-claude/build.sh`, then `memrium_plugins install plugins/ask-claude/target/package`.

**Before that, 2026-12-15:** a second extension point works: **launcher sources** (`plugins/emoji`: type `emoji cat`, pick the
result, the picture is copied). A source declares `extends = ["launcher"]` and a `keyword`; without `launcher.all` the
host passes it only what follows its keyword, and an `open` outcome is honoured only for an https host named in a
`net:` permission. The launcher asks in the background (`shell/src/plugsearch.rs`) and shows the rows as
"Extension"; headless-tested in the host, the shell compiles, not seen live. Before that, on 2026-12-14: the host (`plugins/host`, `memrium_plugins`) and Rozbir (`plugins/rozbir`: sentence members and
parts of speech by hand) work and are tested without a screen. **Myelin shows them** (right click on
a selection), seen only in its headless test. **The network works since 2026-12-17** (`host/src/net.rs`, `plugins/crypto`: type
`crypto btc` in the launcher): `net:<host>` only, not yet `net.added`; a request has 4 s, an answer 1 MB, an
extension 20 requests a minute, and the same address within 30 s is answered from the host's memory. Models,
shared data and notifications answer `unavailable`;
permissions are read from the manifest, nothing is asked or switched off yet.

One extension system for every Memrium program: the launcher, Myelin (notes), the browser, Files and later the rest.
Extensions are written both by us and by other people.

## Decisions

| Question | Decision |
|---|---|
| Language of an extension | anything that compiles to WebAssembly (component model); Rust first |
| Runtime | `wasmtime`, in a process of its own |
| Interface | ready-made elements described as data; Chebrium draws them |
| Authors | ourselves and third parties, so permissions, API versions and signatures matter from the start |
| Licence of the interface and SDK | MPL-2.0 (as Chebrium); an extension picks its own |
| Phone | extensions run there too |

## The parts

```
 Myelin   launcher   Files   browser        each draws with Chebrium and offers extension points
    \         |        |        /
     ------- memrium_plugins -------        unix socket in $XDG_RUNTIME_DIR
             wasmtime + the extensions      started when first needed, gone after idling
             models (parsing, ...)          run by the host, not inside an extension
```

A crash or an endless loop takes down the host process at worst, never the compositor or a program. Every call has a
memory limit and a time limit. The compositor does not link `wasmtime`.

## A package

```
rozbir/
  plugin.toml        name, version, API version, programs it extends, permissions
  plugin.wasm        the logic
  i18n/uk.toml       its words
  icon.svg
```

Installed into `~/.local/share/memrium/plugins/<id>/`. One package may extend several programs.

```toml
id = "rozbir"
name = "Rozbir"
version = "0.1.0"
api = "1"
extends = ["notes"]

[[permission]]
name = "models.syntax"
why = "To suggest which word is the subject, the predicate and so on."
```

An extension reaches nothing by itself; see Permissions below.

## Permissions (version 1)

**What the person does is the permission.** Running an action on a selection hands that selection over, and nothing
else; there is no standing right to read notes. A permission is only needed for what an extension could do **by
itself**. The host enforces all of it: an extension has no way to reach anything it was not handed.

### No question asked

| It gets | When |
|---|---|
| the selected text | the person runs its action on it, for that call only |
| its own block | while that note is open |
| what was typed after its keyword | the person types the keyword in the launcher |
| its own settings, translations, package files and local storage | always |
| to put something on the clipboard | only as the result of a click in its own element |

### Declared, shown at install, can be switched off one by one

| Permission | What it gives |
|---|---|
| `net:<host>` | HTTPS requests to that host, named by the author (the person may add others, below) |
| `storage.sync` | its storage is carried between the computer and the phone |
| `models.syntax` | the host parses sentences for it with a model |
| `assistant` | what the person hands it (an area of a page) goes to their assistant, which answers |
| `assistant.commands` | the card gets a switch, off at first, letting that assistant run commands |
| `page.text` | the text of the whole page goes to the assistant beside the area |
| `page.mark` | it highlights words on the page |
| `notify` | notifications, a few an hour at most |

### Asked at the moment of first use: once, always or never

| Permission | What it gives |
|---|---|
| `launcher.all` | everything typed in the launcher |
| `data.read:<id>` | the keys extension `<id>` offers for reading |
| `data.write:<id>` | the keys extension `<id>` offers for writing, never the rest |
| `net.added` | HTTPS requests to a host the person brought: an address they typed or pasted (once or always) |

"No" is an answer the extension must live with: it gets an error and carries on with what it has.

### Network: named hosts, and hosts the person adds

Two ways, together:

- **Named** by the author, shown at install: what the extension needs to work at all (its dictionary, a rate service).
- **Added** by the person, for addresses nobody can know beforehand (feeds of a reader, checking the links of a note).
  The extension declares `net.added` with its reason; the person types or pastes an address into its field, and the
  **host** asks "Allow Rozbir to reach example.org?". Yes adds that one host to the extension's list.

The question comes only from something the person did. An extension cannot call it up with an address of its own, so
it cannot nag its way to any server: an address it made up or found in a text is refused. There is still no "the whole
Internet". Added hosts are listed with the named ones in Settings and can be removed; they do not travel to another
device.

### Rules

- **Every permission says why**, in the author's words, under the host's own description of what it gives. A package
  that asks without a reason is refused.
- **The network is narrow**: no wildcard host; a redirect to another host fails; addresses of this computer and the
  home network are refused; no cookies and nothing of the browser's; sizes and rates are limited.
- **Text in and network out is said outright**: "can send what you give it to <host>". The sandbox cannot tell what
  is inside a request, so this is a matter of trusting the author, and the person should know it.
- **More needs a new yes.** An update asking for more keeps running with what it had until the person agrees.
- **A grant belongs to an author.** A package with the same id signed by another key starts from nothing (with the
  catalogue; until then a locally installed package starts from nothing when reinstalled).
- **It can be looked up**: Settings shows each extension's grants, when each was last used, and the hosts it reached.
- A grant is per device: what is allowed on the computer can be switched off on the phone.

Not in version 1: files (later only as "the file the person picked"), reading the clipboard, reading a whole note,
anything in the browser beyond the area a person drags over (and `page.text`, `page.mark`).

```toml
[[permission]]
name = "net:api.privatbank.ua"
why = "To get today's exchange rates."
```

## Data

- Every extension has a namespace of its own, under its id: `~/.local/share/memrium/plugin-data/<id>/`, a key-value
  store that only the host touches. It has a size limit (10 MB to start with).
- Large read-only things, such as dictionaries, ship in the package and do not count.
- **Sync** is the `storage.sync` permission. Without it data stays on its device. With it, keys travel over Memrium
  Link; when both sides changed one key, the later change wins. The extension may mark a key as staying on the device.
- **Another extension's data** is reachable only if both agree: the owner lists in its manifest the keys it offers for
  reading and for writing, and the person allows the one asking (`data.read:`, `data.write:`). Nothing is shared by
  default.
- Removing an extension asks whether to delete its data too.

## When something goes wrong

**A note is never damaged.** The Markdown text is the only truth: an extension proposes a whole new block, the program
checks it and writes it, or writes nothing. One Ctrl+Z takes it back.

| Case | What the person sees | The note |
|---|---|---|
| not installed, or the host does not start | the block as plain text, "Install Rozbir" | untouched |
| switched off | the block as plain text, "Switch on" | untouched |
| too slow (over the time limit) | the call is stopped; the last picture or the text, "Try again" | untouched |
| crashes three times in a row | it is switched off, with a notification saying why | untouched |
| block written by a newer version | what can be shown, read only, "Update Rozbir" | never rewritten |
| block the extension cannot read | plain text and the reason | never rewritten |
| sentence edited inside the block | marks stay on the words that still match; the rest are listed | nothing is dropped until accepted |
| extension removed | plain text, as if never installed | untouched |

A block names the version of its format, so that an old extension knows when to keep its hands off. An error of an
extension is kept in a log that its author can read (Settings, the extension's page), without the text of notes.

## Extension points

| Program | What an extension may add |
|---|---|
| every one | a menu command with a shortcut, an action on selected text, its own settings |
| launcher | a source of search results |
| notes | a block type, an action on a note, import and export |
| Quick Look (Files, the browser, any program that uses it) | a preview for a file type (done); a thumbnail for it is not |
| Files | a context-menu action |
| browser | scripts and styles for named sites, a button by the address, request blocking |

Browser extensions are our own format. Extensions of Chrome or Firefox do not run. A page is only reachable from
JavaScript, so a browser extension ships its page scripts as JavaScript and keeps its logic in WASM.

## Elements

An extension returns a tree of elements; the program draws it in its own theme and sends events back.

- plain: text, heading, button, switch, choice, text field, list, table, card, row and column
- **annotated text**: words or parts of words with a line style (single, double, dashed, wavy, dash-dot), a mark
  above (arc, root, hat, box), a label and a colour; each piece can be clicked
- **diagram**: nodes and links, for a sentence tree or a scheme

An element is added when a real extension needs it, and is then there for all.

### Canvas

For what no element covers (a sentence tree, a chart, a board), an extension returns a list of drawing commands:
lines, curves, shapes, text and clickable areas, in the units of the canvas. Chebrium executes it on the desktop, Java
on the phone. It is still data, so the sandbox and both platforms keep working.

- Ready elements stay the first choice: they follow the theme and suit a narrow screen by themselves.
- On a canvas the author answers for both. Colours are named after the theme's (ink, accent, paper), not given as
  numbers, so dark looks work; the host gives the width and the text measures, and asks again when they change.
- A canvas is redrawn when something happens, not every frame: no smooth games or video.
- **Not in the first version**: Rozbir is served by annotated text. It comes with the first extension that needs it
  (the sentence scheme is the likely one).

## On the phone

The same package runs on the phone; only the drawing differs. Myelin and the browser there are Java views
(`android/java/ua/memrium/mobile/`), so the element tree gets a second renderer in Java. This is the reason an
extension never draws by itself.

- `wasmtime` is linked into the app as a library (in Rust, as `web/core` is). `aarch64-linux-android` is a
  lesser-tested target of `wasmtime` and adds some megabytes to the APK: check both first. Its interpreter (Pulley)
  is the fallback where compiling at run time is not possible.
- Extensions come to the phone from the computer over Memrium Link, with the permissions given there; the phone shows
  them and can switch them off.
- A manifest says which platforms it supports; a model or a dictionary may be too big for the phone, and the
  extension then asks the computer, or offers less.

## Versions

The interface is a `.wit` file with a version (draft: `plugins/wit/memrium.wit`). A host keeps serving older versions; a function is never changed in
place. It starts as small as it can.

## Writing an extension

One command-line tool, `memrium-plugin`, and a Rust SDK (MPL-2.0). The build target is `wasm32-unknown-unknown`,
made a component with `wasm-tools`: there is no system underneath at all, everything goes through the interface.
Today `plugins/rozbir/build.sh` builds, and `memrium_plugins install <folder>` installs; the tool below is not written.

```
memrium-plugin new rozbir     a folder with a manifest, the code of a small working extension and a test
memrium-plugin run            loads it from the folder, without installing; rebuilt and reloaded on save
memrium-plugin preview        its view in a window: light, dark, and a phone's width
memrium-plugin test           recorded events in, expected views out; no program and no screen needed
memrium-plugin log            what it logged, and every call the host refused and why
memrium-plugin pack           the package to give to others
```

- An extension loaded from a folder is marked so in Settings, and is asked for permissions exactly as an installed one:
  the author sees what people will see.
- To try it on a phone, it is sent over Memrium Link from the computer, like any other.
- Another person installs a packed file by opening it; Myelin or Settings shows what it asks before anything runs.

## Rozbir: the first real extension

Parsing Ukrainian sentences and words the school way, inside a note. Select text, choose **Rozbir**, and a block
appears below.

### Tools

| Tool | What it shows | Element it needs |
|---|---|---|
| Sentence members | підмет (single line), присудок (double), додаток (dashed), означення (wavy), обставина (dash-dot) | annotated text |
| Parts of speech | part of speech over each word, with case, number, gender, tense | annotated text, table |
| Word structure | префікс, корінь, суфікс, закінчення, основа with the school marks | marks above letters |
| Sounds | syllables, stress, sounds and letters, vowels and consonants | annotated text, table |
| Sentence scheme | `[— і =]`, parts of a complex sentence and their conjunctions | diagram |
| Sentence description | purpose, intonation, simple or complex, what complicates it | card |
| Practice | the sentence without marks: place them, then check | annotated text, buttons |
| Export | the parsed block as a picture | host function |

In the first version a mark is picked from the buttons under the sentence and words are pressed with it. Every automatic answer can be corrected by hand, and the correction
is what is kept.

### In the note

The block is ordinary text in the Markdown file, so a note stays readable without the extension:

````
```rozbir
tool: members
text: Маленький хлопчик швидко читав книжку.
Маленький: означення
хлопчик: підмет
швидко: обставина
читав: присудок
книжку: додаток
```
````

(The real format also has to tell repeated words apart, by position.)

### Automatic parsing

1. **By hand** first: it is simple, always right, and exercises the whole system.
2. **A model** next. Universal Dependencies models for Ukrainian exist (Stanza, UDPipe). Their relations map roughly
   to school members (`nsubj` → підмет, `root` → присудок, `obj`/`iobj` → додаток, `amod`/`det` → означення,
   `advmod` → обставина; `obl` and `nmod` need rules), and they make mistakes, most on додаток against обставина and on
   compound predicates. The host runs the model; the extension asks for a parse.

Word structure and sounds need no sentence model: sounds follow rules (stress needs a dictionary), word structure
needs a morpheme dictionary. Licences of every model and dictionary are checked before choosing.

## Order of work

1. `memrium_plugins`, the `.wit` interface, install and permissions.
2. Notes: block type, selection action, annotated text. Rozbir by hand: sentence members, parts of speech.
3. ~~A launcher search source~~ (done 2026-12-15: it tests that the API is not shaped around notes).
4. The phone: `wasmtime` in the APK and the Java renderer, with Rozbir in Myelin. Early, so that no element is
   invented that the phone cannot draw.
5. Automatic parsing, the other Rozbir tools.
6. Files, then the browser.
7. A catalogue for third parties: signatures, updates.

## Open questions

- Where third-party extensions are published, and who reviews them.
