# Memory replay

Open **Memory and records → Metrics** as an administrator. The panel refreshes each minute while visible. Refresh manually to recalculate the trailing 30 days by request start time. The comparison runs locally without sending prompts to a model.

## Published sample

The README uses a 30-day window ending at 2026-12-23 13:29:30 UTC (exclusive). Source links in this sample start on December 17 KST. The private conversations are omitted. Your own snapshot will produce different numbers.

1. Select completed main-chat answers with retained source links. Count each linked source once per answer, including recent context. Count the full stored question, a newline and the reply using ordinary o200k_base encoding. A retrieved excerpt may be shorter, and a source may have been sent more than once.
2. For each answer, take up to N earlier completed main-chat turns by descending ID, finished by request start. Skip silent scheduled replies. Sum the same token counts for these turns.
3. Compute `100 × (Doom total / baseline total − 1)`. The ten-turn difference was 435,505 − 185,786 = **249,719 source tokens**. With only two turns the baseline used less history and missed older sources.
4. A citation means the reply contained the source ID. This does not establish correctness. Of 585 answer–source pairs, 126 were marked cited. Search hit rates come separately from labeled retrieval experiments. The replay compares input policies without generating alternative replies or measuring answer quality.

The usage panel counts completed model requests across workspaces, including requests without source links. Missing token reports are excluded from token sums. The optional price multiplies the absolute source-token difference by the entered USD rate per million. It ignores caching and other inputs. Automatic pruning counts start with the first sweep after this update. Pruning changes the history available for replay.

## Run against a private snapshot

Use a consistent SQLite backup that includes the source tracking tables. Set the end time in UTC. This opt-in test opens the database read-only and prints aggregates.

```sh
DOOM_REPLAY_DB=backup.sqlite3 DOOM_REPLAY_END='2026-12-23 13:29:30' \
  cargo test --locked --bin doom replay_snapshot -- --ignored --nocapture
```
