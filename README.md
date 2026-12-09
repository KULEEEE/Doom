# Doom

[English](README.md) · [한국어](README.ko.md) · [简体中文](README.zh-CN.md)

**Doom is a local Codex harness that manages other agents’ work sessions and stores project decisions alongside the original conversations in SQLite on your Mac.**

“Did we ever finish that graph work we paused?” Doom can find the conversation where work stopped, follow its link to the session where work resumed, and tell you what was implemented and verified. An administrator can open both records in the graph and read the original questions and answers.

![Example Doom chat about recording a project decision and its rationale](docs/images/doom-chat.png)

Illustrative examples of database management and bot creation.

![Database management illustration](docs/images/database-illustration.png)

![Bot creation illustration](docs/images/bot-illustration.png)

## What Doom means by Harness 2.0

Doom uses “Harness 2.0” to describe how a parent agent manages both its workers’ sessions and the records those sessions produce. Doom picks a bot for each request and delegates the work in a topic-specific window. When you return to the same topic with the same bot, it resumes the saved Codex thread. Doom brings progress and results back to the conversation where you asked. If no bot matches, Doom handles the request itself.

Doom saves each question and answer verbatim in SQLite. When you keep a project decision, rule, or exception in long-term memory, you can link it to the exchange that explains it. Ask “Why did we decide that?” in a later session, and Doom supplies Codex with the rules that still apply and conversations relevant to your question.

Doom implements ideas from four papers on AI agent memory.

| Research | Implementation in Doom |
| --- | --- |
| [MemoryOS](https://arxiv.org/abs/2506.06326) | Include mandatory rules and recent exchanges first, then use the remaining input budget for relevant past conversations and long-term memories. |
| [HippoRAG](https://arxiv.org/abs/2405.14831) | Follow one relationship from a search result. Finding the exchange where a task stopped can also surface the record of its resumption. |
| [SYNAPSE](https://arxiv.org/abs/2601.02744v3) | Store each question and answer as a graph node and link consecutive exchanges in the same work window. Open a node to read the original wording. |
| [Selective Forgetting](https://arxiv.org/abs/2608.28978) | Score retention of administrator conversation records by recency and frequency of use, link count, and the number of subsequent exchanges. Periodically remove low-scoring records and their links. |

## Run locally

Install Rust (including Cargo) and the Codex CLI on the computer running Doom. In the project directory, sign in to Codex with your ChatGPT account and create your local Doom account before starting the server.

```sh
git clone https://github.com/KULEEEE/Doom.git
cd Doom
codex login
codex login status
cargo run -- account-setup
cargo run
```

Run account setup in a local terminal while the server is stopped. Set a username and a password of at least 12 characters. Setup preserves existing accounts. If you set `DOOM_DATA_DIR`, use the same value for setup and the server. Open `http://127.0.0.1:4317` on the computer running Doom and sign in. On iPhone, use your Tailscale HTTPS address. Logging out invalidates the current session. Sessions also expire after 12 hours or when the server restarts. Passwords are stored using PBKDF2-HMAC-SHA256 with a random salt. Account data lives in tables separate from conversations and usage.

Doom chat receives response chunks from the Codex CLI app-server over stdio and saves them. Bots run `codex exec --json` in their work directories. Doom uses the CLI’s default model. Set `DOOM_MODEL` to choose a model or `DOOM_CODEX_BIN` to specify the CLI executable. The database defaults to `.doom/doom.sqlite3`. Use `DOOM_DATA_DIR` and `DOOM_PORT` to run with a separate data directory and port.

Administrator Doom chat runs directly with the permissions of the operating system account that launched Doom on macOS or Windows.

The first local account is the administrator and owns existing bots, work windows, conversations, and usage records. Under Account management (계정 관리), the administrator can create member accounts and grant or revoke access using each bot’s checkbox. Members see only assigned bots and use their own conversations, memories, schedules, text files, and outputs. Member tasks run Codex read-only in the bot directory without internal Doom MCP tools. Revocation takes effect on the next poll or output save. In-progress results end with status `revoked`. Account migration adds SQLite tables and keeps existing data with the administrator.

Tasks keep running if the browser disconnects. Reconnect to read a response in progress or one that has finished. If the server restarts, Doom keeps the partial response and marks it interrupted. Bots default to read-only. In the bot editor, enable “호스트 권한으로 실행” to run interactive bot tasks with the permissions of the account running Doom. Reopening a topic for the same bot uses its saved Codex thread ID. For conversations created in stage 1, Doom starts the first thread from the saved original exchange. The usage view shows Doom turn counts and token counts reported by the CLI.

## Chat and the control tower

Press Enter to send and Shift+Enter for a new line. When using a Korean input method, the input waits for composition to finish before sending. During a task, the input area shows when the agent is thinking, using a tool, or writing its answer.

Attach up to four photos and videos per message, totaling up to 24 MiB. Download originals from the server database by selecting their filenames in chat history. The model receives JPEG previews of photos and video frames taken at 10%, 50%, and 90% of the duration. Audio is excluded. The browser must be able to decode the format.

Use Bots to create or edit a bot or open a work window. The control tower shows Doom sessions, bots you opened directly, and delegated and scheduled tasks. It refreshes active sessions about every 1.4 seconds. Completed work remains available in the original conversation and the DB view.

Choose a profile photo or restore the default from the Doom chat header. Doom stores the photo in SQLite and applies it to its icons on devices signed in as the administrator.

## Remote access from iPhone

In your Tailscale policy, allow traffic from the registered iPhone’s Tailscale IP to the Mac’s Tailscale IP on `tcp:443`. Check for broader rules that also allow this destination and port. Verify that other devices cannot access the port, then start the private HTTPS proxy with Tailscale Serve.

```sh
tailscale serve --bg --https=443 http://127.0.0.1:4317
```

Set the server’s `DOOM_REMOTE_ORIGIN` to the exact `https://….ts.net` address Serve prints, without a trailing slash, and start Doom. Open that address in iPhone Safari and sign in to your Doom account. Check access over cellular, reconnection after locking the screen, and blocking of other devices.

## Verification

```sh
cargo test
```

Rust integration tests start a Doom server on a temporary port. HTTP tests use a temporary database to check tokens, Origin handling, bot CRUD, work-window limits, closing and reopening windows, and restoration after restart. A mock CLI verifies message and token storage. To verify a live model call, sign in to ChatGPT through the CLI, send a message in a server work window, and check streaming output and request and token counts in the usage view.

## Doom chat and the database

- Name a registered bot and topic in your request to delegate work through stdio MCP. Open the task in Bots or ask Doom to check progress or stop it. Doom checks declared paths for overlaps, including ancestor and descendant paths. A write-enabled task with no declared files reserves the entire bot directory.
- The DB sessions tab shows the topic, status, CLI thread, and latest result. A memory can specify its type, applicable bot, expiry, lock, tags, and supporting source IDs. Doom preserves edits and archives and includes active core memories in turns within their scope.
- Open DB to explore the memory graph, select memories, follow relationships, and inspect source records and revision history. Source search uses SQLite FTS5. Adding relationships between memories lets searches expand one hop. Select a source ID to read the full prompt and answer.
- Schedule a task at `HH:MM` in the Mac’s local time or every N minutes with `every:N`. Doom processes schedules while running. A schedule missed during sleep or shutdown runs once on return. If chat is busy, Doom handles it on a later check. Scheduled tasks use read-only tools. A response of exactly `NOTHING` is hidden from chat.
- The DB measurements tab shows aggregated model turns and tokens alongside earlier measurements. Retrieval comparisons use the same question and UTF-8 byte budget to check whether the retrieved excerpt contains the decision passage from the expected source. Experimental excerpts and actual CLI-reported token counts are recorded separately.

## Stage 2 and 3 tests

`cargo test --bin doom` uses a mock Codex to check source migration from an existing DB, memory locking and history, topic resumption, Doom’s streaming protocol, task delegation, conflicts and status queries, read-only schedules, and silent responses. `cargo test` also runs HTTP tests on a loopback port.

To verify a live subscription session and MCP round trip using a temporary database, run the following test. It consumes subscription usage.

```sh
cargo test --test stage1 real_codex_doom_memory_roundtrip -- --ignored
```

## Send notifications from a bot

Each installation uses its own accounts and SQLite database. Complete local setup above, create a bot, and select **Bots → Bot 편집 → 알림 발신 키 발급·교체** to issue or rotate its notification key. On its next task, the bot can notify the administrator with `publish_notification`. A standalone bot program can send with the same permissions. Save the key shown once in that program’s local settings.

```sh
curl --fail-with-body http://127.0.0.1:4317/internal/notifications \
  -H "Authorization: Bearer $DOOM_NOTIFICATION_KEY" \
  -H 'Content-Type: application/json' \
  -d '{"key":"report-001","title":"Report ready","body":"This week’s report is ready."}'
```

When retrying the same event, send the same event key and content. The server identifies the sending bot and recipient account from the credentials. Rotating or revoking the sender key immediately invalidates the old key. For a bot assigned to a member, an administrator can issue an account-specific key with `PUT /api/bots/{bot}/notification-senders/{account}` and revoke it with `DELETE` on the same path.
