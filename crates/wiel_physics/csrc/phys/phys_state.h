/* State of the C17 solver. A ball is a body with one sphere; a box, a rigid body that touches the
 * world with the eight spheres at its corners. */
#ifndef WIEL_PHYS_STATE_H
#define WIEL_PHYS_STATE_H

#include "../wiel_kernels.h"

/* Cells of the broad phase. It wraps around: what is far apart may share a cell, never be missed. */
#define GRID_X 64
#define GRID_Z 64
#define GRID_CELLS (GRID_X * GRID_Z)

#define PAIRS_PER_SPHERE 12
#define FIXED_PER_SPHERE 4
#define COLORS 64
/* Contacts that found no color: each one goes alone. */
#define SPILL 256
/* Points of the ground on a side: a lab of 400 m with one every half meter needs 801. */
#define HEIGHT_SIDE 832

/* What a sphere can touch that never moves. */
enum { FIXED_GROUND, FIXED_WALL, FIXED_BOX, FIXED_WALKER, FIXED_KINDS };
/* Contacts of a kind for each body, one per batch. */
#define FIXED_SLOTS 24

/* Contact as it is kept from one step to the next: its impulses give the solver a start. */
typedef struct {
    uint32_t a, b; /* spheres; for a fixed contact, `b` says what it touches */
    float push, rub[3], roll[3];
} Kept;

/* Contacts by sphere: those of `s` are `count[s]` from `first[s]` on. */
typedef struct {
    Kept *list;
    uint32_t *first, *count;
    uint32_t len;
} Book;

/* Eight contacts between bodies that do not share any. The normal goes from b to a. */
typedef struct {
    int32_t a[8], b[8], sa[8], sb[8];
    float wa[8], wb[8], ia[8], ib[8];
    float n[3][8], ra[3][8], rb[3][8];
    float gap[8], mn[8], mt[8], mr[8], grip[8];
    float push[8], rub[3][8], roll[3][8];
    float closing[8], bounce[8], peak[8];
} Pairs8;

/* Eight contacts with what never moves, all of the same kind. */
typedef struct {
    int32_t a[8], sa[8];
    uint32_t kind;
    float shape[6][8]; /* corners of a box, or normal and distance of a wall */
    float wa[8], ia[8];
    float n[3][8], ra[3][8];
    float gap[8], mn[8], mt[8], mr[8], grip[8];
    float push[8], rub[3][8], roll[3][8];
    float closing[8], bounce[8], peak[8];
} Fixed8;

typedef struct {
    float lo[3][4], hi[3][4];
    int32_t child[4]; /* node, ~box or EMPTY */
} Node4;
#define EMPTY INT32_MIN

struct WkPhys {
    uint32_t capacity, isa, box_capacity;
    /* Contacts were forgotten or the bodies are others. */
    uint32_t known;

    float *heights;
    uint32_t side;
    float extent, per_meter;
    WkBox *boxes;
    uint32_t box_count, node_count;
    Node4 *nodes;

    /* By body, rows of eight floats: speed and turn; then center, 1/mass and 1/inertia. */
    float *motion, *place;
    float *quat;
    uint32_t *first, *parts;
    uint8_t *body_asleep, *loose, *touched;
    uint64_t *used;
    uint8_t *slots[FIXED_KINDS];
    uint32_t bodies;

    /* By sphere, a row of eight floats: center, radius and arm from the center of the body. */
    float *ball;
    uint32_t *body_of, *searched;
    float *reach; /* how far it may go in this step */
    /* Water, by sphere */
    float *surface, *up[3], *flow[3], *whole;
    float *tmp[8];

    uint32_t *cell_of, *cells;
    float *sorted[8]; /* x y z, radius, reach and speed */
    uint32_t *sorted_id;
    float cell, widest;
    uint32_t *queue, queued, stamp;

    Book pairs[2], fixed[2];
    uint32_t turn;
    uint32_t *pair_slot, *fixed_slot;
    uint16_t *color;
    uint32_t max_pairs, max_fixed;
    Pairs8 *pair_batches;
    Fixed8 *fixed_batches;
    uint32_t pair_batch_count, fixed_batch_count;
};

void wk_ragdolls_scalar(const WkRagdollStep *step, WkRagdoll8 *r, uint32_t count);
void wk_step_scalar(WkPhys *p, const WkStep *step, WkBodies *b);
void wk_water_scalar(const WkWater *w, uint32_t count, const float *pos, float *out);
void wk_crowd_sep_scalar(const WkCrowd *c, WkCrowdScratch *s);
void wk_crowd_build_scalar(const WkCrowd *c, WkCrowdScratch *s);
void wk_crowd_sep_range_scalar(const WkCrowd *c, const WkCrowdScratch *s, uint32_t from, uint32_t to);
void wk_space_step_scalar(const WkSpaceParams *p, WkSpaceBodies *b, WkSpaceScratch *s);
void wk_space_integrate_range_scalar(const WkSpaceParams *p, WkSpaceBodies *b, uint32_t from, uint32_t to);
void wk_space_grid_build_scalar(const WkSpaceParams *p, const WkSpaceBodies *b, WkSpaceScratch *s);
void wk_space_collide_range_scalar(const WkSpaceParams *p, WkSpaceBodies *b, const WkSpaceScratch *s, uint32_t from, uint32_t to);
#ifndef WK_ONLY_SCALAR
void wk_ragdolls_sse2(const WkRagdollStep *step, WkRagdoll8 *r, uint32_t count);
void wk_ragdolls_avx2(const WkRagdollStep *step, WkRagdoll8 *r, uint32_t count);
void wk_step_sse2(WkPhys *p, const WkStep *step, WkBodies *b);
void wk_step_avx2(WkPhys *p, const WkStep *step, WkBodies *b);
void wk_water_sse2(const WkWater *w, uint32_t count, const float *pos, float *out);
void wk_water_avx2(const WkWater *w, uint32_t count, const float *pos, float *out);
void wk_crowd_sep_sse2(const WkCrowd *c, WkCrowdScratch *s);
void wk_crowd_sep_avx2(const WkCrowd *c, WkCrowdScratch *s);
void wk_crowd_build_sse2(const WkCrowd *c, WkCrowdScratch *s);
void wk_crowd_build_avx2(const WkCrowd *c, WkCrowdScratch *s);
void wk_crowd_sep_range_sse2(const WkCrowd *c, const WkCrowdScratch *s, uint32_t from, uint32_t to);
void wk_crowd_sep_range_avx2(const WkCrowd *c, const WkCrowdScratch *s, uint32_t from, uint32_t to);
void wk_space_step_sse2(const WkSpaceParams *p, WkSpaceBodies *b, WkSpaceScratch *s);
void wk_space_step_avx2(const WkSpaceParams *p, WkSpaceBodies *b, WkSpaceScratch *s);
void wk_space_integrate_range_sse2(const WkSpaceParams *p, WkSpaceBodies *b, uint32_t from, uint32_t to);
void wk_space_integrate_range_avx2(const WkSpaceParams *p, WkSpaceBodies *b, uint32_t from, uint32_t to);
void wk_space_grid_build_sse2(const WkSpaceParams *p, const WkSpaceBodies *b, WkSpaceScratch *s);
void wk_space_grid_build_avx2(const WkSpaceParams *p, const WkSpaceBodies *b, WkSpaceScratch *s);
void wk_space_collide_range_sse2(const WkSpaceParams *p, WkSpaceBodies *b, const WkSpaceScratch *s, uint32_t from, uint32_t to);
void wk_space_collide_range_avx2(const WkSpaceParams *p, WkSpaceBodies *b, const WkSpaceScratch *s, uint32_t from, uint32_t to);
#endif

#endif
