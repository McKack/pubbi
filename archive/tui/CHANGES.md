# Changes

## Moved from HANDOVER.md - 2026-10-17
- [x] Menus + restart + resume (2026-10-16): Claude is the first menu and holds what Terminal had; Permissions & web and Claude Code commands are submenus (`sub:<name>` entries, `open_submenu`). Claude → Restart relaunches `dist\claude-term.exe` (says "new build ready" when it's newer) back in the same session (`--resume`). Draft, attachments, tab, open panels and session are saved per project every 2s (`projects/<hash>.ui.json`) and restored on start, so a crash or close resumes where it was
- [x] Form dialogs + Advisor (2026-10-16): `mcp__ui__ask_user` opens `ui.Form` (markdown with clickable links; radio/checkbox/select/text/switch; recommended choices starred + pre-selected; Ctrl+S confirms). Advisor = read-only reviewer on the Ask Claude model every N Code turns (Claude menu → Advisor…: Off/Suggest/Act; `/advisor` runs it now). Suggest = checkbox Form, approved items go to the Code session; Act = recommended ones sent directly. Headless-tested only: try a real advisor run and a real ask_user call
- [x] Advisor remembers its suggestions per project (2026-10-16): last 50 titles in `projects/<hash>.advisor.json`, fed into its prompt as "don't repeat". Tested headless with a stubbed query; not yet on a real advisor run
- [x] Built-in clear-continue loop (2026-10-16): toggle in the Claude menu, the chat picker, or `/clear-continue`; on/off saved per project (`loop_dirs` in config). Claude calls `mcp__ui__clear_and_continue` when a task is done; after that turn: fresh session + `LOOP_RULES`, plan tasks rescanned. Stops at 80% usage, on Esc, or on a failed turn. Headless-tested only: run one real loop and watch it hand over
- [x] `dist\` is on the user PATH (2026-10-16): `claude-term` works from any folder. Dogfooding: develop claude-term inside claude-term; rebuild with `build.ps1` after changes
- [x] Rebuild while claude-term runs from `dist\` works: the running exe got parked as `claude-term.old-*.exe` (2026-10-16)
- [x] Advisor tab (2026-10-17): third composer tab with the advisor log, newest first: one line per run (its `summary`) and a card per suggestion (status, why, links, your notes). Buttons: ✎ Note (fed into the next advisor prompt), → Send to Claude, ↶ Undo. Each approved suggestion is its own Code turn, tagged in the inbox as `("advisor", id, item)`; the turn is wrapped in `snapshot()` (working tree as a git tree via a temp index, untracked included), so Undo = `git apply -R` of before→after and later edits survive; on conflict or outside git, Claude is asked to undo it by hand. Log saved in `projects/<hash>.advisor.json` (last 100). Typing on the tab talks to the Code session. Headless test covers render, note and undo on a temp repo; not yet on a real advisor run
- [x] Advisor model + effort (2026-10-17): the automatic check runs on its own model/effort (Claude → Advisor…; default Sonnet 5.5 / Medium, `ADVISOR_DEFAULTS`); a manual `/advisor` uses the session's model and effort, like regular work
- [x] Tasks always live (2026-10-17): a Code turn with nothing in progress adds a stand-in task named after the prompt (`t:` keys, memory only), finished when the turn ends; it goes as soon as Claude marks a real task (mcp__ui__task or its todos). Finished shows the newest 5 (`MAX_FINISHED`). Composer bottom margin removed so it lines up with the side panels
- [x] Your chat bubble wraps instead of clipping (2026-10-17): `.-user .bubble-body { max-width: 100% }`. Long messages (>8 lines or 600 chars) fold with "… ▾ show all"; click toggles (`ui.UserText`)
- [x] No emoji glyphs (2026-10-17): every symbol in the UI exists in Cascadia Mono (checked with fontTools), so nothing falls back to an emoji font. Tools ●, edits ±, task tools ≡, rescan ≡, loop ∞, Claude avatar *, failed × 
- [x] Chat follows new output (2026-10-17): #chat and #ask use Textual `anchor()` (scroll up to read = released, back at the bottom or send = follows again); the old scroll_end calls are gone. A centered working row under the last output shows spinner + what Claude is doing (Thinking / Writing / Running <tool>) + elapsed time (`Lane.working/doing/since`, driven by `spin()` and stream events)
- [x] Cost estimate hidden by default (2026-10-17): the menu-bar `$x.xxxx` was `total_cost_usd` (API-price estimate, not billed on a subscription). Now `cfg["show_cost"]`, off; View → Show API cost estimate shows it as "~$… API est."
- [x] Delete tasks (2026-10-17): the Start Task dialog has a Delete button (Form spec `alt` → `{"button": "alt"}`); clicking a finished task asks to delete it. Deleted plan-task titles go in `deleted` in the project cache, so a rescan skips them
- [x] Answer buttons + replies (2026-10-17): Claude bubbles get refs (c1, c2…, per run) and a "← reply" chip. New `mcp__ui__reply_options` tool (asked for in SYSTEM_APPEND) puts option buttons + "Something else…" under the latest Code bubble. Click = sends `@cN option`; reply / Something else prefill `@cN ` in the prompt. `reply_to()` pins "← you: …" under that bubble and sends Claude a quote of it (last 600 chars) plus the answer; no extra user bubble when it's the latest message. Headless test + screenshot; not yet with a real Claude calling the tool
- [x] Turn-task titles (2026-10-17): a prompt over 50 chars (`SHORT_TITLE`) shows "Loading task summary…" and Haiku (`summarize_task`, no tools, 1 turn) replaces it with a 2-6 word name; falls back to the clipped prompt. Shorter prompts are the title as is. Headless test with a stubbed query; not yet on a real Haiku call
- [x] /usage-graph (2026-10-17): drawn with block characters (`ui.usage_graph`, no AI): tokens per minute (in / cache read / out) plus 5-hour, weekly and context % over the last hour, one column per minute, readings carried forward. Data in `~/.claude-term/usage.jsonl` (`store.log_usage` / `recent_usage`, pruned to an hour on read): tokens from every Code/Ask ResultMessage; once a minute `sample_usage` logs the current account's limit % (latest rate-limit event, a reset window = 0) and context % (`client.get_context_usage()` after each Code turn). Helper agents (scout, advisor, Haiku) aren't counted. Menu bar shows `context N%`
- [x] Context clear & continue (2026-10-17): Claude menu toggle, on by default (`context_clear`). A Code turn ending at >= 50% context (`CONTEXT_LIMIT`) holds your queued messages, sends `CONTEXT_HANDOVER` (update HANDOVER.md, then call clear_and_continue, which is allowed for this even with the loop off), then fresh session + `CONTEXT_CONTINUE` (or LOOP_RULES when looping), then the held messages. No clear call = carry on. Headless test; not yet on a real session hitting 50%
- [x] Token audit (2026-10-17): the Code session itself is lean (first call ~30-34k context vs ~52k for the plain CLI, measured from transcripts). The cost was in helpers: the scout ran as a Glob/Read agent loop (up to 15 calls) after every plan-file edit AND again on each clear-continue (exclusive worker = first run cancelled after spending); now one tool-less Haiku call with `store.plan_files` inlined, open tasks + 5 latest finished (live: ~7.5k in / ~2k out), no rescan in clear_continue. Advisor: max_turns 25 -> 12, skipped while looping in Suggest mode. Ask Claude: own short system prompt (ASK_SYSTEM) instead of the claude_code preset (-2k per call). Scout/summary/commit run effort=low (thinking={'type':'disabled'} was ignored). Every helper logs tokens with `src`; /usage-graph shows 'by source'
- [x] Panels + menus (2026-10-16): collapsed Tasks / Recent sessions show as clickable rails (unfinished task count; session count + time since the latest); « / » buttons collapse them; a collapsed task panel stays collapsed. The input grows up to half the window. Submenus open on top of their parent (PopupMenu `subs`) instead of replacing it
- [x] Handover writer (2026-10-16): after a Code turn, New session / Exit / Ctrl+Q ask "Update HANDOVER.md first?"; Haiku (read-only) drafts the whole file, you confirm a colored diff, claude-term writes it. Off while clear-continue is on; Change folder skips it. Tested headless with a stubbed draft; not yet on a real Haiku run
- [x] Fixed: New session twice in a row crashed (two welcome screens with the same id); the view now waits for the old one to go
- [x] Commit writer (2026-10-16): Claude → Commit… drafts a message with Haiku (no tools) from the diff, new files and recent log; you edit it in a Form `textarea` field; commits what is staged, or else everything (`git add -A`). Tested headless on a temp repo with a stubbed draft; not yet with a real Haiku draft
- [x] "While you were away" (2026-10-16): welcome facts add "N new commits since, latest “…”" (`store.git_since`, git log since the last session's time). Uncommitted count was already there. Self-check on a temp repo; not eyeballed in the live TUI (claude-term itself isn't a git repo yet). Note: `git log --since=@0` is flaky, don't use 0 in tests
- [x] Error explainer (2026-10-16): failed tool calls get a "? Explain this error" chip under them; click switches to Ask Claude and sends the tool name, input and error. Headless-tested; not yet clicked in the live TUI
- [x] Start-task notes (2026-10-17): clicking a task opens a Form (title/detail as markdown, 8-row "Additional notes" textarea, Start = Ctrl+S); notes are appended to the prompt. Form spec gained `ok` (button label), `note: false` (hide the one-line note) and per-field `rows`
- [x] Add account via pseudo-console (2026-10-17): "Get token" runs `claude setup-token` under ConPTY (pywinpty; plain pipes print nothing, Ink needs a TTY), shows the sign-in link and a code field, and fills the token in when the browser finishes. Falls back to the old console window if pywinpty fails. Pasted tokens split over lines are joined (Textual's Input kept line one only, the likely cause of the failed paste). build.ps1 bundles OpenConsole.exe + winpty-agent.exe. The browser's CURRENT account is the one authorized (it auto-approved in a probe)
- [x] Under git (2026-10-16): initial commit 91d5af8. Ignored: build/, dist/, __pycache__/, *.spec (PyInstaller regenerates it), screenshot-*.svg. HANDOVER.md and CHANGES.md are in .git/info/exclude. Repo-local identity Kim <kim.ruben@salnorth.no> (no global one was set)
- [x] Task scan spinner + rail facts (2026-10-16): while the scout runs, ↻ and the status line spin and an empty list says it's looking; rail numbers and times run down the column one char per line ("just now" → "now"). Headless test + screenshot

## Answer buttons stay last - 2026-10-17
- Once Claude shows answer buttons, nothing else from that turn is drawn: no "the choices are above" follow-up, and the reply_options tool line itself is hidden. The tool result and the system prompt also tell Claude to stop writing.
- Verified: headless test (a later tool call and text after the buttons add nothing; the buttons stay on the last bubble), exe rebuilt. Resumed sessions still show any such follow-up text (buttons aren't replayed either).

## Live tasks, task icons, double paste - 2026-10-17
- Claude now updates the Tasks panel as it works: a new `task` UI tool marks a plan task as started or finished (loose title match; an unknown title is added). When Claude edits HANDOVER.md or another plan file, the list is rescanned at the end of that turn, keeping the running task and its timer.
- Icons: □ not started, ► current, ■ finished. The current task is drawn in the TASKS title color.
- Fixed: pasting text in the chat box inserted it twice.
- Verified: headless tests (tool marks + rescan carry-over + icons/color; paste once, and the old handler confirmed to paste twice the same way), screenshot, exe rebuilt. Not yet seen with a real Claude turn calling the tool.

## Self-heal - 2026-10-17
- When claude-term hits a bug in its own code (a failed background job, or a crash), a background Claude run fixes the source, runs the tests and rebuilds, while your session carries on. A "Fix ready" toast then offers ↻ Restart now (your current prompt/session will be restored).
- A crash is saved and claude-term restarts itself (unless it crashed within 30s of starting, to avoid a loop); the fix starts right away.
- Only bugs whose traceback runs through claude-term's files count; each bug once per run, one fix at a time. It doesn't commit: review with `git diff`.
- Verified: headless tests (worker error and crash file reach the patcher once; toast markup), the toast's Restart link triggers a restart when clicked (other clicks close it). Real trial: a planted bug in a throwaway copy was fixed in 87s for $0.13 (exact original line restored, tests passed, exe rebuilt).

## Chat bubbles - 2026-10-17
- Your messages are now bubbles on the right with a round initial avatar (K); Claude's replies are bubbles on the left with a ✻ avatar. A small arrow points from each bubble to its avatar, and a timestamp sits under each bubble (time only for today, date + time before that).
- Resumed sessions show when each message was actually sent (read from the session transcript).
- Same bubbles in the Ask Claude tab. Tool calls, notes and errors stay as they were.
- Verified: headless test, screenshots of short/long/markdown/code replies, exe rebuilt. Claude bubbles always span the chat width (markdown can't shrink to fit); yours shrink to the text.

## Task notes, Add account fix - 2026-10-17
- Starting a task from the list now opens a dialog with a large "Additional notes for this task" box; what you write is added to the task before Claude starts. Start with Ctrl+S or the Start button.
- Add account: "Get token" runs `claude setup-token` inside claude-term and fills the token in by itself once you finish in the browser. If the page shows a code, paste it in the field that appears. The browser's signed-in account is the one that gets added, so switch to the other account first (or open the shown link in a private window).
- Pasting a token now works even when the console wrapped it over two lines (the box used to keep only the first line).
- New dependency: pywinpty (pseudo-console for setup-token); build.ps1 bundles its helper exes.
- Verified: store.py self-check (token/URL parsing across split reads), headless test with a fake pseudo-console (link, code sent, token filled, wrapped paste joined), start-task notes reach the prompt, screenshot of the dialog, exe rebuilt with pywinpty's files. NOT verified: the real flow inside the built exe.
- YOU: while probing, a real 1-year setup-token for your browser's current account was created (the browser approved it on its own). It wasn't saved anywhere, but revoke it on claude.ai to be safe.

## Under git - 2026-10-16
- Project is now a git repo with an initial commit. build/, dist/, __pycache__/, *.spec and screenshots are ignored; HANDOVER.md and CHANGES.md stay local (.git/info/exclude).
- You had no git identity, so I set a repo-local one: Kim <kim.ruben@salnorth.no>. Change with `git config user.name ...` if you want a full name.

## Task scan spinner, rail text - 2026-10-16
- Clicking ↻ in Tasks now spins: the ↻ button and the status line animate, and an empty list shows "looking for tasks…" until the scan returns.
- Collapsed panel rails write their numbers down the column one character per line (session count, time since the latest, task count), so nothing wraps. "just now" shows as "now".
- Verified: headless test (spinner during a stubbed slow scan, back to ↻ after; rail text), screenshot checked, exe rebuilt. Not watched with a real Haiku scan.

## Error explainer - 2026-10-16
- Failed tool calls now show a "? Explain this error" chip below them. Clicking it opens the Ask Claude tab and asks why the call failed (tool, input and error included).
- Verified: headless test (chip appears, click sends the error to the Ask Claude lane), exe rebuilt. NOT clicked in the live TUI with a real reply.
- Skipped again: "watch for the Opus 5.5 crash" needs you to hit it.

## While you were away - 2026-10-16
- Welcome screen now adds "N new commits since, latest “…”" when the repo got commits after your last session.
- Verified: store.py self-check on a temp repo (12 runs), smoke test ok, exe rebuilt. NOT checked by eye in the live TUI.
- Skipped the "watch for Opus 5.5 crash" task: it needs you to hit it, nothing to do hands-off.

## Commit writer - 2026-10-16
- New Claude → Commit…: Haiku drafts a commit message from the diff, new files and the recent log; you edit it in a dialog and confirm. Commits what's staged, or everything if nothing is staged. Outside a git repo it just warns.
- Dialogs (and Claude's ask_user) gained a multi-line `textarea` field.
- Verified: headless test on a temp git repo (draft shown, edited message committed, tree clean; non-repo warns). Not yet tried with a real Haiku draft.

## Panel rails, collapse buttons, growing input, submenu fix - 2026-10-16
- Collapsed Tasks and Recent sessions panels show as narrow clickable rails at the window edges: unfinished task count, number of sessions and time since the latest. Click to expand.
- Each panel has a collapse button (» on Tasks, « on Recent sessions). A collapsed task panel no longer pops back open when tasks change.
- The input box grows with what you type, up to half the window (was 10 lines).
- Fixed: opening a submenu (Permissions & web, Claude Code commands) closed the Claude menu; it now opens beside it, on top.
- Verified: headless tests for rails, buttons, sticky collapse, input growth and the submenu; screenshot checked.

## Handover writer - 2026-10-16
- New session, Exit and Ctrl+Q now offer to update HANDOVER.md when the session did some work. Haiku drafts it read-only; you see a colored diff and confirm before claude-term saves it. Skipped while clear-continue is on (the loop writes its own) and on Change folder.
- Fixed a crash: New session twice in a row (e.g. Ctrl+N twice) mounted two welcome screens with the same id.
- Verified: headless test covers "Not now", "Update" → diff → save, the loop-on skip, and New twice in a row. Not yet tried with a real Haiku draft.

## Removed code rain and wallpapers - 2026-10-16
- Removed: animated code rain, glass mode (`--glass`), `backgrounds.py`, the Matrix/Amber Windows Terminal profiles and their wallpaper images. Matrix and Amber stay as color themes.
- Old configs: the `rain_anim` setting is dropped on load.
- Verified: headless test passes, exe rebuilt. The "claude-term · Matrix/Amber" profiles disappear from Windows Terminal after it restarts.

## Advisor remembers its suggestions per project - 2026-10-16
- The advisor's suggestion titles are saved per project (last 50), so a restart no longer brings back the same suggestions.
- Verified: headless test runs the advisor twice with a stubbed Claude call; the second run gets the first run's titles. Not yet tried on a real advisor run.
- Verified: rebuilding the exe while claude-term runs from it works (old exe parked as claude-term.old-*.exe).
- Skipped the first open task (check the Matrix wallpaper in Windows Terminal): it needs you to look at it.
