# Optional art and appearance research
This batch provides independent, opt-in art models and reproducible examples.
No production render path, material ID, game state, or default scene is changed.
The new modules cover:
- Spectral pigments, thin-film interference, anisotropy, birefringence, rainbows and translucent ceramic.
- Correct linear-premultiplied mip filtering, footprint filtering, weave relief, patina and glaze.
- Decorative crackle, droplets, folded mineral strata, leaf venation and cloth drape.

Each example is intentionally separate; its linked experiment documentation records scope, prior measurements, and limitations. Current main checkpoint: independent Rust harness, 34 focused tests passed. Real hardware GPU performance is not claimed.

## Research directions from December 2026
- [Yu et al., Toward Richer Material Generation via Procedural Data Enhancement](https://research.nvidia.com/labs/rtr/publication/yu2026toward/) (2026): opt-in layered reflectance can represent surfaces more faithfully than a single GGX component. Test independently on real-looking nonmetallic art materials before evaluating renderer integration.
- [Procedural Neural Shading of Mesoscale Detail, SIGGRAPH Asia 2026](https://doi.org/10.1145/3829340.3842341): separate appearance at coarse and stochastic fine scales, then test material statistics and native image comparisons. A fully learned model is not assumed available.
- [Wang et al., Real-Time Level-of-Detail Rendering with ReSTIR](https://research.nvidia.com/labs/rtr/publication/wang2026levelofdetail/) (2026): topology changes complicate sample reuse; relevant as a research direction for offline decorative asset stability, not a drop-in replacement for the present forward renderer.
- [Disney Animation, A Texture Streaming Pipeline for Real-Time GPU Ray Tracing](https://cdn.disneyanimation.com/uploads/publications/SIGGRAPH2025_A_Texture_Streaming_Pipeline.pdf) (2025): prioritize texture residency and demand-driven data access instead of escalating all resources together. Actual hardware tests are needed.
