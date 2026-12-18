# Launch pictures

Promotional images for posts and announcements. They are not used on the website.

| File | Size | Use |
| --- | --- | --- |
| `01-poster.jpg` | 1080 × 1350 | Portrait post (X, LinkedIn, Instagram) |
| `02-runs.jpg` | 2000 × 1125 | Mission Control and run history |
| `03-approve.jpg` | 2000 × 1125 | Approvals in the task pill |
| `04-voices.jpg` | 2000 × 1125 | Free natural talk-back voices |

## Rebuild

The scenes live in `source/launch.html` (`?s=poster`, `runs`, `approve` or `voices`). The font comes from the desktop app's installed Inter package, so run `npm ci` in `apps/desktop` first.

```bash
node marketing/launch/source/render.cjs
```

This writes `out-<scene>.png` into `marketing/launch/`. Convert to JPEG before posting.
