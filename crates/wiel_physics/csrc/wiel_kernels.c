/* Memory, scene and choice of instruction set. The hot code is in phys/phys_kernel.c. */
#include "phys/phys_state.h"
#include "phys/struct_graph.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#if !defined(WK_ONLY_SCALAR) && defined(_MSC_VER)
#include <intrin.h>
#endif

uint32_t wk_abi(void) { return WK_ABI; }

uint32_t wk_best_isa(void) {
#if defined(WK_ONLY_SCALAR)
    return WK_ISA_SCALAR;
#elif defined(_MSC_VER)
    int r[4];
    __cpuid(r, 0);
    if (r[0] < 7) return WK_ISA_SSE2;
    __cpuid(r, 1);
    /* FMA, and AVX registers saved by the system */
    if (!(r[2] & 1 << 12) || !(r[2] & 1 << 27) || (_xgetbv(0) & 6) != 6) return WK_ISA_SSE2;
    __cpuidex(r, 7, 0);
    return r[1] & 1 << 5 ? WK_ISA_AVX2 : WK_ISA_SSE2;
#else
    __builtin_cpu_init();
    return __builtin_cpu_supports("avx2") && __builtin_cpu_supports("fma") ? WK_ISA_AVX2 : WK_ISA_SSE2;
#endif
}

/* Zeroed memory. Whatever fails is noticed once, at the end. */
static void *room(size_t count, size_t size, int *failed) {
    void *m = calloc(count ? count : 1, size);
    if (!m) *failed = 1;
    return m;
}

WkPhys *wk_phys_create(uint32_t capacity, uint32_t boxes, uint32_t isa) {
    WkPhys *p = calloc(1, sizeof *p);
    if (!p) return NULL;
    int bad = 0;
    /* One more than fit, for the empty lanes, and eight to read past the end. */
    size_t n = (size_t)capacity + 9;
    p->capacity = capacity;
    p->box_capacity = boxes;
    p->isa = isa < wk_best_isa() ? isa : wk_best_isa();
    p->heights = room((size_t)HEIGHT_SIDE * HEIGHT_SIDE, sizeof(float), &bad);
    p->boxes = room(boxes, sizeof(WkBox), &bad);
    p->nodes = room((size_t)boxes + 1, sizeof(Node4), &bad);
    p->motion = room(n * 8, sizeof(float), &bad);
    p->place = room(n * 8, sizeof(float), &bad);
    p->quat = room(n * 4, sizeof(float), &bad);
    p->first = room(n, sizeof(uint32_t), &bad);
    p->parts = room(n, sizeof(uint32_t), &bad);
    p->body_asleep = room(n, 1, &bad);
    p->loose = room(n, 1, &bad);
    p->touched = room(n, 1, &bad);
    p->used = room(n, sizeof(uint64_t), &bad);
    for (int k = 0; k < FIXED_KINDS; k++) p->slots[k] = room(n, 1, &bad);
    p->ball = room(n * 8, sizeof(float), &bad);
    p->body_of = room(n, sizeof(uint32_t), &bad);
    p->searched = room(n, sizeof(uint32_t), &bad);
    p->reach = room(n, sizeof(float), &bad);
    p->surface = room(n, sizeof(float), &bad);
    p->whole = room(n, sizeof(float), &bad);
    for (int k = 0; k < 3; k++) {
        p->up[k] = room(n, sizeof(float), &bad);
        p->flow[k] = room(n, sizeof(float), &bad);
    }
    for (int k = 0; k < 8; k++) p->tmp[k] = room(n, sizeof(float), &bad);
    p->cell_of = room(n, sizeof(uint32_t), &bad);
    p->cells = room(GRID_CELLS + 1, sizeof(uint32_t), &bad);
    for (int k = 0; k < 8; k++) p->sorted[k] = room(n, sizeof(float), &bad);
    p->sorted_id = room(n, sizeof(uint32_t), &bad);
    p->queue = room(n, sizeof(uint32_t), &bad);
    p->max_pairs = capacity * PAIRS_PER_SPHERE;
    p->max_fixed = capacity * FIXED_PER_SPHERE + 64;
    for (int k = 0; k < 2; k++) {
        Book *books[2] = {&p->pairs[k], &p->fixed[k]};
        for (int j = 0; j < 2; j++) {
            books[j]->list = room(j ? p->max_fixed : p->max_pairs, sizeof(Kept), &bad);
            books[j]->first = room(n, sizeof(uint32_t), &bad);
            books[j]->count = room(n, sizeof(uint32_t), &bad);
        }
    }
    p->pair_slot = room(p->max_pairs, sizeof(uint32_t), &bad);
    p->fixed_slot = room(p->max_fixed, sizeof(uint32_t), &bad);
    p->color = room(p->max_pairs > p->max_fixed ? p->max_pairs : p->max_fixed, sizeof(uint16_t), &bad);
    p->pair_batches = room(p->max_pairs / 8 + COLORS + SPILL + 1, sizeof(Pairs8), &bad);
    p->fixed_batches = room(p->max_fixed / 8 + FIXED_KINDS * FIXED_SLOTS + 1, sizeof(Fixed8), &bad);
    if (bad) {
        wk_phys_destroy(p);
        return NULL;
    }
    return p;
}

void wk_phys_destroy(WkPhys *p) {
    if (!p) return;
    free(p->heights); free(p->boxes); free(p->nodes);
    free(p->motion); free(p->place); free(p->quat); free(p->first); free(p->parts);
    free(p->body_asleep); free(p->loose); free(p->touched); free(p->used);
    for (int k = 0; k < FIXED_KINDS; k++) free(p->slots[k]);
    free(p->ball); free(p->body_of); free(p->searched); free(p->reach);
    free(p->surface); free(p->whole);
    for (int k = 0; k < 3; k++) { free(p->up[k]); free(p->flow[k]); }
    for (int k = 0; k < 8; k++) free(p->tmp[k]);
    free(p->cell_of); free(p->cells);
    for (int k = 0; k < 8; k++) free(p->sorted[k]);
    free(p->sorted_id); free(p->queue);
    for (int k = 0; k < 2; k++) {
        free(p->pairs[k].list); free(p->pairs[k].first); free(p->pairs[k].count);
        free(p->fixed[k].list); free(p->fixed[k].first); free(p->fixed[k].count);
    }
    free(p->pair_slot); free(p->fixed_slot); free(p->color);
    free(p->pair_batches); free(p->fixed_batches);
    free(p);
}

void wk_phys_reset(WkPhys *p) { p->known = 0; }

/* ---- Tree of the boxes: four children per node, cut in halves along the widest side, twice. ---- */

static float middle(const WkBox *b, int axis) { return b->lo[axis] + b->hi[axis]; }

/* Leaves the lower half of the boxes, along the widest side, before the others. */
static uint32_t halve(WkBox *b, uint32_t n) {
    if (n < 2) return n;
    int axis = 0;
    float widest = -1.0f;
    for (int k = 0; k < 3; k++) {
        float lo = middle(b, k), hi = lo;
        for (uint32_t i = 1; i < n; i++) {
            float m = middle(b + i, k);
            lo = m < lo ? m : lo;
            hi = m > hi ? m : hi;
        }
        if (hi - lo > widest) { widest = hi - lo; axis = k; }
    }
    for (uint32_t gap = n / 2; gap > 0; gap /= 2) {
        for (uint32_t i = gap; i < n; i++) {
            WkBox moving = b[i];
            uint32_t j = i;
            for (; j >= gap && middle(b + j - gap, axis) > middle(&moving, axis); j -= gap) b[j] = b[j - gap];
            b[j] = moving;
        }
    }
    return n / 2;
}

static int32_t grow(WkPhys *p, uint32_t from, uint32_t n) {
    uint32_t at = p->node_count++;
    uint32_t half = halve(p->boxes + from, n);
    uint32_t a = halve(p->boxes + from, half), b = halve(p->boxes + from + half, n - half);
    uint32_t start[4] = {from, from + a, from + half, from + half + b}, len[4] = {a, half - a, b, n - half - b};
    for (int k = 0; k < 4; k++) {
        float lo[3] = {INFINITY, INFINITY, INFINITY}, hi[3] = {-INFINITY, -INFINITY, -INFINITY};
        for (uint32_t i = start[k]; i < start[k] + len[k]; i++) {
            for (int c = 0; c < 3; c++) {
                lo[c] = fminf(lo[c], p->boxes[i].lo[c]);
                hi[c] = fmaxf(hi[c], p->boxes[i].hi[c]);
            }
        }
        int32_t child = len[k] == 0 ? EMPTY : len[k] == 1 ? ~(int32_t)start[k] : grow(p, start[k], len[k]);
        Node4 *node = &p->nodes[at];
        node->child[k] = child;
        for (int c = 0; c < 3; c++) { node->lo[c][k] = lo[c]; node->hi[c][k] = hi[c]; }
    }
    return (int32_t)at;
}

uint32_t wk_phys_scene(WkPhys *p, const float *heights, uint32_t side, float extent, const WkBox *boxes, uint32_t box_count) {
    if (side < 2 || side > HEIGHT_SIDE || box_count > p->box_capacity) return 0;
    memcpy(p->heights, heights, (size_t)side * side * sizeof(float));
    p->side = side;
    p->extent = extent;
    p->per_meter = (float)(side - 1) / (2.0f * extent);
    if (box_count) memcpy(p->boxes, boxes, box_count * sizeof(WkBox));
    p->box_count = box_count;
    p->node_count = 0;
    if (box_count) grow(p, 0, box_count);
    /* The boxes changed places: their contacts do not mean the same. */
    p->known = 0;
    return 1;
}

void wk_phys_step(WkPhys *p, const WkStep *step, WkBodies *b) {
    if (b->count == 0 || b->count > p->capacity) return;
#ifndef WK_ONLY_SCALAR
    if (p->isa == WK_ISA_AVX2) { wk_step_avx2(p, step, b); return; }
    if (p->isa == WK_ISA_SSE2) { wk_step_sse2(p, step, b); return; }
#endif
    wk_step_scalar(p, step, b);
}

void wk_ragdoll_step(uint32_t isa, const WkRagdollStep *step, WkRagdoll8 *r, uint32_t count) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_ragdolls_avx2(step, r, count); return; }
    if (isa == WK_ISA_SSE2) { wk_ragdolls_sse2(step, r, count); return; }
#endif
    (void)isa;
    wk_ragdolls_scalar(step, r, count);
}

void wk_water_sample(const WkWater *w, uint32_t isa, uint32_t count, const float *pos, float *out) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_water_avx2(w, count, pos, out); return; }
    if (isa == WK_ISA_SSE2) { wk_water_sse2(w, count, pos, out); return; }
#endif
    (void)isa;
    wk_water_scalar(w, count, pos, out);
}

void wk_crowd_sep(uint32_t isa, const WkCrowd *c, WkCrowdScratch *s) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_crowd_sep_avx2(c, s); return; }
    if (isa == WK_ISA_SSE2) { wk_crowd_sep_sse2(c, s); return; }
#endif
    (void)isa;
    wk_crowd_sep_scalar(c, s);
}

void wk_crowd_build(uint32_t isa, const WkCrowd *c, WkCrowdScratch *s) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_crowd_build_avx2(c, s); return; }
    if (isa == WK_ISA_SSE2) { wk_crowd_build_sse2(c, s); return; }
#endif
    (void)isa;
    wk_crowd_build_scalar(c, s);
}

void wk_crowd_sep_range(uint32_t isa, const WkCrowd *c, const WkCrowdScratch *s, uint32_t from, uint32_t to) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_crowd_sep_range_avx2(c, s, from, to); return; }
    if (isa == WK_ISA_SSE2) { wk_crowd_sep_range_sse2(c, s, from, to); return; }
#endif
    (void)isa;
    wk_crowd_sep_range_scalar(c, s, from, to);
}

void wk_space_step(uint32_t isa, const WkSpaceParams *p, WkSpaceBodies *b, WkSpaceScratch *s) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_space_step_avx2(p, b, s); return; }
    if (isa == WK_ISA_SSE2) { wk_space_step_sse2(p, b, s); return; }
#endif
    (void)isa;
    wk_space_step_scalar(p, b, s);
}

void wk_space_integrate_range(uint32_t isa, const WkSpaceParams *p, WkSpaceBodies *b, uint32_t from, uint32_t to) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_space_integrate_range_avx2(p, b, from, to); return; }
    if (isa == WK_ISA_SSE2) { wk_space_integrate_range_sse2(p, b, from, to); return; }
#endif
    (void)isa;
    wk_space_integrate_range_scalar(p, b, from, to);
}

void wk_space_grid_build(uint32_t isa, const WkSpaceParams *p, const WkSpaceBodies *b, WkSpaceScratch *s) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_space_grid_build_avx2(p, b, s); return; }
    if (isa == WK_ISA_SSE2) { wk_space_grid_build_sse2(p, b, s); return; }
#endif
    (void)isa;
    wk_space_grid_build_scalar(p, b, s);
}

void wk_space_collide_range(uint32_t isa, const WkSpaceParams *p, WkSpaceBodies *b, const WkSpaceScratch *s, uint32_t from, uint32_t to) {
#ifndef WK_ONLY_SCALAR
    uint32_t best = wk_best_isa();
    isa = isa < best ? isa : best;
    if (isa == WK_ISA_AVX2) { wk_space_collide_range_avx2(p, b, s, from, to); return; }
    if (isa == WK_ISA_SSE2) { wk_space_collide_range_sse2(p, b, s, from, to); return; }
#endif
    (void)isa;
    wk_space_collide_range_scalar(p, b, s, from, to);
}

void wk_blast(uint32_t count, const float *pos, const float *share, const float at[3], float reach, float power, float lift, float max_speed, float *kick) {
    for (uint32_t i = 0; i < count; i++) {
        float x = pos[3 * i] - at[0], y = pos[3 * i + 1] - at[1], z = pos[3 * i + 2] - at[2];
        float d = sqrtf(x * x + y * y + z * z);
        float fall = fmaxf(1.0f - d / reach, 0.0f);
        float out = power * fall / (d + 0.25f) * share[i];
        /* Right on top of it: straight up */
        float per = d > 1e-6f ? out / d : 0.0f;
        x *= per;
        y = (d > 1e-6f ? fabsf(y * per) : out) + lift * fall * share[i];
        z *= per;
        float speed = sqrtf(x * x + y * y + z * z);
        float keep = speed > max_speed ? max_speed / speed : 1.0f;
        kick[3 * i] = x * keep;
        kick[3 * i + 1] = y * keep;
        kick[3 * i + 2] = z * keep;
    }
}
