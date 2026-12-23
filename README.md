# Doom

**English** · [한국어](README.ko.md) · [简体中文](README.zh-CN.md)　|　[Quick start](#quick-start) · [Operator guide](docs/guide.md)

> Give the order once. I’ll bring back the reports.

Doom is a self-hosted workspace for Codex agents. Give several bots different jobs in one chat, ask another question while they work, and get a single report tied to your original request.

![Doom delegates an invite test and a writing task, shows both bots in the control room, then returns their findings below a newer conversation.](docs/images/doom-en.gif)

*Captured with sample data. Multi-bot reports and the Library are included in [Doom v1.0.0](https://github.com/KULEEEE/Doom/releases/tag/v1.0.0).*

## Two bots. One loose end.

You’re about to ship a new invitation flow. Tell Doom:

> Have Dev test expired invites and Docs write the recovery message.

While they work, ask why the team chose a 24-hour expiry. If you saved that decision with its source, you can follow it back to the conversation that settled it.

When the bots finish, the test result and the proposed copy arrive together at the bottom of the chat. Click the quoted request to jump back. Expand **Original bot replies** to inspect each report.

## The source graph behind Doom’s memory

> Why 24 hours? Read the order that settled it.

Suppose turn **#42** says, “If an invite leaks, it should stop working within a day.” Weeks later, you ask why in **#87**. Open #87 in **Source graph**. If Doom sent #42 to the model, select it under **Sources delivered to this answer** to read the original question and reply.

| Link | What Doom records |
|---|---|
| Conversation order | Each question and reply forms one SQLite record. Doom links consecutive turns in the same workspace. |
| Resumed work | Start a request with `Resume turn 42` in that workspace. Doom links the new turn directly to #42 across intervening conversations. |
| Delivery and citation | A source sent to the model is marked **Delivered to answer**. If the completed reply also contains `#42`, the link is marked **Cited in answer**. |

A citation records an ID match. Open the source to check the claim. Save a rule such as “Invites expire after 24 hours” with its source, then inspect the link in **Memory graph**. Retention rules can remove older source records.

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
