# Doom

**English** · [한국어](README.ko.md) · [简体中文](README.zh-CN.md)　|　[Quick start](#quick-start) · [Operator guide](docs/guide.md)

> Give the order once. I’ll bring back the reports.

Doom is a self-hosted workspace for Codex agents. **Delegate work in one chat and trace an answer back to the conversation that shaped it.**

![Doom delegates an invite test and a writing task, shows both bots in the control room, then returns their findings below a newer conversation.](docs/images/doom-en.gif)

*Current web UI with sample data. Watch the assignment, control room, follow-up question, source graph and combined report.*

## Two bots. One loose end.

You’re about to ship a new invitation flow. Tell Doom:

> Have Dev test expired invites and Docs write the recovery message.

While they work, ask why the team chose a 24-hour expiry. If you saved that decision with its source, you can follow it back to the conversation that settled it.

When the bots finish, the test result and the proposed copy arrive together at the bottom of the chat. Click the quoted request to jump back. Expand **Original bot replies** to inspect each report.

## The source graph behind Doom’s memory

> Why 24 hours? Read the order that settled it.

Open **Memory and records → Memory graph**. Select **Invite expiry** to see the 24-hour rule and its source, **#42**.

![Invite expiry rule with a link to source 42](docs/images/memory-en.png)

Now open **Source graph** and select **#87**, the later answer. Doom sent the model both #42 and #43. Only **#42** appears in the answer. Select **#42 · cited**, then **Open source #42** to read the [original exchange](docs/images/original-en.png).

![Answer 87 cites 42 and also received 43](docs/images/sources-en.png)

| Link | What Doom records |
|---|---|
| Conversation order | Each question and reply forms one SQLite record. Doom links consecutive turns in the same workspace. |
| Resumed work | Start a request with `Resume turn 42` in that workspace. Doom links the new turn directly to #42 across intervening conversations. |
| Delivery and citation | A source sent to the model is marked **Delivered to answer**. If the completed reply also contains `#42`, the link is marked **Cited in answer**. |

A citation means the reply contains the source ID. Check the original to verify the claim. Retention rules may remove older records.

### Research behind Doom’s memory

These papers informed specific choices in Doom’s SQLite implementation. Doom makes no claim to reproduce the full algorithms or benchmark results.

| Paper | How Doom applies the idea |
| --- | --- |
| [Memory OS of AI Agent](https://arxiv.org/abs/2506.06326) | Doom supplies mandatory rules and recent exchanges first. It searches older records on demand. |
| [HippoRAG](https://arxiv.org/abs/2405.14831) | With relationship expansion enabled, search follows one link from a matching source and lists work resumption links first. |
| [SYNAPSE](https://arxiv.org/abs/2601.02744v3) | Each question and reply forms one node. Consecutive exchanges in the same workspace are linked. |
| [Selective Forgetting](https://arxiv.org/abs/2608.28978) | Doom scores each source using recency, opens and citations, work resumption links and the number of subsequent turns. |

## How much history reaches the model?

In a replay of **144 main-chat replies** from one installation (Dec 17–23, 2026 KST), Doom selected **57.3% fewer source-text tokens** than sending the last ten turns every time. In 55 replies it reached further back than ten turns. **21** cited at least one such source by ID.

| History policy | Relative volume | Source tokens | Doom vs. policy |
|---|---|---:|---:|
| Doom | `████` | 185,786 | — |
| Last 2 | `██` | 88,515 | +109.9% |
| Last 5 | `█████` | 218,592 | -15.0% |
| Last 10 | `██████████` | 435,505 | -57.3% |
| Last 20 | `████████████████████` | 873,849 | -78.7% |

Each row uses the same replies. We counted each retained question and answer once per source per reply with `o200k_base`. The comparison uses the last N eligible completed exchanges. Negative means less text with Doom. This estimates history size only. Tool calls, instructions, repeated inputs and caching affect actual billing. [Replay method](docs/memory-replay.md)

## Quick start

Install Rust with Cargo and the Codex CLI. From a local terminal, run:

```sh
git clone https://github.com/KULEEEE/Doom.git
cd Doom
codex login
cargo run -- account-setup
cargo run
```

**Model choice.** Doom uses the Codex CLI to run agents. You can also offer Claude, Gemini and local LLMs through a gateway or server that supports streaming `POST /responses`. Memory lookup and delegation require tool calling. Set the provider’s `BASE_URL` and `MODELS` before startup, for example `DOOM_LOCAL_BASE_URL` and `DOOM_LOCAL_MODELS`.

Create the first administrator account with a password of at least 12 characters while the server is stopped. Open [Doom on localhost](http://127.0.0.1:4317) and sign in.

**Try it on this repository.** In **Bots**, create two read-only bots named Dev and Docs. Give each a separate working copy of the repo. Give Dev the role of test reviewer and Docs the role of technical writer. Then paste this into Doom:

> Dev, find the HTTP test that restarts Doom and tell me what survives. Docs, explain in two sentences what a user should expect after a restart. Bring me both answers and the test name.

## What stays under your command

| When you need to… | Open… |
| --- | --- |
| See which bot is still working | **Control room** for active sessions, tool activity and available console output. |
| Recover the reasoning behind a decision | **Memory and records** to inspect saved rules and their linked conversations in SQLite. |
| Find a file without remembering the chat | **Library** to filter images, videos and files by bot, filename or conversation number. |
| Change who handles a task | **Bots** to set a working directory, role, language model and tools for each specialist. |

**Know the boundary.** Administrator tasks can use the OS permissions of the account running Doom. Keep the server private. Conversations live in local SQLite, and selected context can go to your configured model provider. Closing the browser leaves jobs running. Restarting the server interrupts them.

[Set up iPhone access](docs/guide.md#remote-access-from-iphone) · [Configure bot notifications](docs/guide.md#send-notifications-from-a-bot) · [Run the tests](docs/guide.md#verification)

**Put Doom to the test.** If a bot loses the thread, [open an issue](https://github.com/KULEEEE/Doom/issues) with a minimal example and the outcome you expected. Remove private prompts and credentials first.
