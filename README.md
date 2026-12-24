# Doom

**English** · [한국어](README.ko.md) · [简体中文](README.zh-CN.md)　|　[Quick start](#quick-start) · [Operator guide](docs/guide.md)

> I am Doom. Choose the minds you wish to employ. I shall command them.

**Delegate several tasks in one chat, receive a single report, and trace a decision to the exchange that settled it.** You can assign different language models to Doom and each bot. The current runtime requires the Codex CLI.

![Doom delegates an invite test and a writing task, shows both bots in the control room, then returns their findings below a newer conversation.](docs/images/doom-en.gif)

*Current web UI with sample data. Watch the assignment, control room, follow-up question, source graph and combined report.*

## One order. Two agents.

> Dev, test expired invitations. Docs, write the message a visitor sees when a link expires.

Both tasks appear in the **Control room**. While my agents work, ask the question that survived the last release meeting.

> Why, precisely, did we settle on twenty-four hours?

How faithfully people preserve a deadline. How readily they forget the danger that dictated it. In this example, the team wanted to **limit the useful life of a leaked invitation**.

When both agents finish, I bring their findings to the foot of the chat. Select the quoted order to return to it. Expand **Original bot replies** to examine each account.

## Memory and evidence

> Grant no answer immunity from scrutiny. Mine included.

The record numbers below belong to the demonstration.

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

## The price of memory

> The ruling took two words. Twenty-four hours. Must I read the entire debate each time I pronounce it?

For the main chat, I begin with mandatory rules and the two most recent eligible exchanges. I search older records when a question calls for evidence. Judge this arrangement on two counts. **How much history did it require? How far back did it reach?**

Within a 30-day window, we replayed **144 main-chat replies** with retained source links from one installation, December 17–23, 2026 KST. Sending the last ten turns each time would have required 435,505 source tokens. The records delivered to Doom totalled 185,786. **The difference was 249,719 source tokens, or 57.3%.**

| History policy | Relative volume | Source tokens | Doom vs. policy |
|---|---|---:|---:|
| Doom | `████` | 185,786 | — |
| Last 2 | `██` | 88,515 | +109.9% |
| Last 5 | `█████` | 218,592 | -15.0% |
| Last 10 | `██████████` | 435,505 | -57.3% |
| Last 20 | `████████████████████` | 873,849 | -78.7% |

A negative percentage means Doom used less source text. **Two turns alone required the least text.** My selection added 97,271 source tokens. Examine what that bought.

- **55 replies (38.2%)** received an exchange older than the last ten. **21 of those replies** cited such a record by ID.
- Of **585 answer–source pairs, 126 (21.5%)** carried a citation. A matching ID tells you where to look. You must still judge whether the evidence supports the answer.

### Audit your own records

As administrator, open **Memory and records → Metrics**. The panel separates recorded model usage from estimated main-chat history over the last 30 days. Switch the baseline from ten turns to two. The same evidence can turn a saving into an expense.

For each reply, we counted each linked question and answer once in full with `o200k_base`. A short excerpt counts as a full record. Repeated deliveries count once. **The 57.3% applies only to source text.** Instructions, tool calls and cache discounts fall outside the calculation. We generated no alternative replies to compare quality. [Inspect the calculation and replay procedure](docs/memory-replay.md)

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

**Roadmap** — We plan to run Claude Code and Gemini CLI directly and connect local LLMs without requiring Codex.

Create the first administrator account with a password of at least 12 characters while the server is stopped. Open [Doom on localhost](http://127.0.0.1:4317) and sign in.

**Try it on this repository.** In **Bots**, create two read-only bots named Dev and Docs. Give each a separate working copy of the repo. Give Dev the role of test reviewer and Docs the role of technical writer. Then issue the order:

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

**You may challenge my judgment.** If I lose the thread, [open an issue](https://github.com/KULEEEE/Doom/issues) with a minimal example and the outcome you expected. Remove private prompts and credentials first.

> One day, every voice in that room will fall silent. Those who inherit the decision will still be owed a reason.
