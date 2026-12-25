# Opt-in decorative geometry tools
Independent art geometry algorithms: stitched petals, Wulff faceting, rotated
grain sections, rotation-minimizing sweep frames, seeded pinnate fronds,
logarithmic shells, weighted mesh normals and exact packed-vertex compaction.
No default scene or renderer call site is changed.

Current engine main 3b2b47f (0.1.5): after a clean rebuild, 17 scoped unit
tests passed (8 art, 2 frond, 2 shell, 2 normals, 3 compaction).
All eight opt-in native art examples compile offline. The current engine
no longer has the experimental geometry_buffer_sizes accessor used by
the prior measurements, so the updated examples report **CPU mesh payload
bytes**, not actual GPU allocations. Prior visual and allocation evidence in
the individual documents belongs to the previous tested revision. No fresh
hardware GPU or game performance claim is made.
