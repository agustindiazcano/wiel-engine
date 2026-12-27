# Neutral architectural and material research checkpoints

This experimental integration branch collects the independent decorative-material and geometry witnesses. It is not a production renderer or gameplay integration.

## Reconciliation base

- Upstream `main`: `f5131701e5eba97304afaac11bc7e30521288d13` (tree `af40a3e0c0497f37b636a1d2d0d212b7ccd1b88c`).
- Previous cumulative branch: `38f7298e01fd5542b0f32574529b38d9f067076f`.
- Masonry normal-frame study: `81cce1c6e7a4943be30846f8cca4c25b946b5ab7` (PR #50).
- Civilian car geometry study: `522c570b000185fa74575979ff50911703dd86c1` (PR #51).
- Ceramic planter geometry and optical study: `7fa0a689485360dd023dcdfefaa3c9f430ffe4d5` (PR #54).

All 127 imported source/evidence blobs are preserved exactly from those branches. Upstream files are untouched. This explicitly keeps the maintainer's current shared engine, dependency, workflow, and project-context files rather than reverting them to an older branch. Previous context appendices remain recoverable from the previous cumulative commit. The examples are standalone source witnesses, not assertions of compatibility with current engine APIs. The PRs remain separate and available for review.

## Validation boundaries

The original isolated witness documentation contains the individual methods, screenshots' metrics, and limitations. Reconciliation itself does not constitute a new game build, a production shader change, a live GPU measurement, or evidence of photorealism. Runtime integration and current API compatibility are not claimed. No raw third-party assets are added by this checkpoint.
