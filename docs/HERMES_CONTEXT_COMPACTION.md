# Hermes context and compaction

Status: configured for the active model; new sessions/requests use the values below. This is
not a mid-conversation switch — the current turn keeps its already loaded context.

## Active model

- Model: `upstage/solar-mini-4-5:free`
- OpenRouter metadata: `context_length = 524288` (524k)
- Hermes `model.context_length` set to `524288`
- Hermes `compression.threshold` set to `0.90`
- `compression.target_ratio` left at `0.20`
- Hermes `agent.max_turns` set to `300` (was `150`); `500` remains available.

The previous live values were `compression.threshold = 0.50` and
`compression.target_ratio = 0.20`. That threshold starts compaction at half the context,
which matches the early compaction observed here. At `0.90` compaction only starts with
10% of the context left; `0.85` would leave 15%. `target_ratio = 0.20` controls how much
of the context remains after a compaction, not when it happens.

For a 1M context model, set `model.context_length = 1048576` as well; the threshold stays
`0.90` (or `0.85` if you prefer the 15% margin). Do not set 1M for the 524k active model:
the value is a hard cap for the current model/provider.

Commands:

```bash
cp ~/.hermes/config.yaml /tmp/hermes-config.before-YYYYmmddTHHMMSSZ.yaml
hermes config set model.context_length 524288
hermes config set compression.threshold 0.90
hermes config check
hermes config get model.context_length
hermes config get compression.threshold
hermes config get compression.target_ratio
```

The config was backed up before the change. `hermes config check` was clean. Gateway/model
configuration can be cached by the running gateway; open a new session or restart the
gateway before assuming the new cap applies to an already running process. The Hermes skill
for this environment says not to change model/context mid-conversation; this document is
for the next turn/session.

## Caveats

- OpenRouter advertises 524288 for this model, but a provider/router can still enforce a
  slightly lower usable limit (the observed cut around 520k). If a request is rejected at
  the provider boundary, lower `model.context_length` rather than assuming Hermes is
  compacting early.
- The threshold is a fraction of the configured context. If the provider returns a smaller
  real context than configured, the effective percentage shifts; keep the model metadata
  and the configured value aligned.
- Compaction is still a quality/latency tradeoff: the threshold controls timing, while the
  summary quality and tools preserved by Hermes control the loss. No compaction can restore
  text already dropped by the provider.