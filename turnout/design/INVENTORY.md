# Turnout design inventory (GPUI build)

Every Turnout screen from the Lunagraph project `jev-switch` (`Turnout` folder:
`Turnout · screens (from parts)` and `components/turnout/*.tsx`), rendered to PNGs in
`turnout/design/` and listed in `turnout/design/frames.txt`.

| Screen | Slug (`--screen`) | Size | Context crate |
| --- | --- | --- | --- |
| `1.1 · First run` | `first-run` | `1440×900` | `turnout-settings` |
| `1.2 · Session open in the terminal too` | `shared-terminal` | `1440×900` | `turnout-sessions`, `turnout-conversation`, `turnout-details` |
| `1.3 · Both panels folded` | `folded` | `1440×900` | `turnout-conversation` |
| `1.4 · Narrow window · 720` | `narrow` | `720×900` | `turnout-sessions`, `turnout-conversation` |
| `2.1 · Command menu` | `command-menu` | `1440×900` | `turnout-conversation` |
| `2.2 · Model, effort and orchestrate menu` | `model-menu` | `1440×900` | `turnout-conversation` |
| `2.3 · Attachments in the message box` | `attachments` | `1440×900` | `turnout-conversation` |
| `2.4 · Attachment types and overflow` | `attachment-types` | `1440×1099` | `turnout-conversation` |
| `3.1 · Sent with attachments` | `sent-attachments` | `1440×900` | `turnout-conversation` |
| `3.2 · Attachment preview` | `attachment-preview` | `1440×900` | `turnout-conversation` |
| `3.3 · AI working on its turn` | `working` | `1440×900` | `turnout-conversation` |
| `3.4 · Messages queued while it works` | `queued` | `1440×900` | `turnout-conversation` |
| `3.5 · Orchestrating helpers` | `orchestrating` | `1440×900` | `turnout-conversation`, `turnout-details` |
| `4.1 · Approve a command` | `approve-command` | `1440×900` | `turnout-conversation` |
| `4.2 · AI asks a question` | `ai-question` | `1440×900` | `turnout-conversation` |
| `5.1 · Model switched mid-turn` | `model-switched` | `1440×900` | `turnout-conversation` |
| `5.2 · Model switch, details open` | `model-switch-details` | `1440×900` | `turnout-conversation` |
| `5.3 · Step failed` | `step-failed` | `1440×900` | `turnout-conversation` |
| `5.4 · No model could finish` | `no-model-finished` | `1440×900` | `turnout-conversation` |
| `6.1 · Review changes` | `review-changes` | `1440×900` | `turnout-details` |
| `6.2 · Message and session actions` | `actions` | `1440×900` | `turnout-conversation` |
| `7.1 · Settings · Appearance` | `settings-appearance` | `900×620` | `turnout-settings` |
| `7.2 · Settings · What's new` | `settings-whats-new` | `900×620` | `turnout-settings` |
