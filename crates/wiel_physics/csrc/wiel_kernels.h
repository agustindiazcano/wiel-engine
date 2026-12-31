/* The only door between the game and its C17 kernels. `src/game/kernels.rs` mirrors every struct:
 * change both. Buffers go over once per step, never once per body. */
#ifndef WIEL_KERNELS_H
#define WIEL_KERNELS_H

#include <stdint.h>

#define WK_ABI 6u
#define WK_WAVES 8
#define WK_WHIRLPOOLS 2

/* Instruction sets, from the slowest. */
enum { WK_ISA_SCALAR = 0, WK_ISA_SSE2 = 1, WK_ISA_AVX2 = 2 };

typedef struct { float at[3], strength, reach; } WkWell;
typedef struct { float lo[3], hi[3]; } WkBox;
typedef struct { float x, z, radius, depth, turn, saturation; } WkWhirlpool;

typedef struct {
    float number_x[WK_WAVES], number_z[WK_WAVES];
    float phase[WK_WAVES], height[WK_WAVES], pressure[WK_WAVES];
    float speed[WK_WAVES]; /* radians per second */
    WkWhirlpool whirlpools[WK_WHIRLPOOLS];
    float hooke, silk;
    float current[2];
    float density, gravity;
    uint32_t standard; /* 0: the author's formulas */
} WkWater;

/* What a step needs besides the bodies. */
typedef struct {
    float dt;
    uint32_t substeps;
    float gravity, friction, rolling, air_drag;
    float rest_speed, sleep_speed;
    uint32_t sleep;
    float half; /* of the square closed by walls */
    uint32_t walker;
    float feet[3], walker_radius;
    const WkWell *wells;
    uint32_t well_count;
    const WkWater *water; /* or null */
} WkStep;

/* Arrays of the game, one entry per sphere. The first sphere of a box speaks for it: `owner` names
 * it and `arm` has its half sides without the radius. A ball has an `arm` of zeros. */
typedef struct {
    uint32_t count;
    uint32_t any_fresh;
    float *pos, *vel, *omega; /* x y z */
    float *rot;               /* x y z w */
    float *anchor;            /* x y z */
    const float *arm;         /* x y z */
    const float *radius, *volume, *inv_mass, *bounciness;
    const uint32_t *owner;
    float *slow_for, *sunk;
    uint8_t *asleep, *fresh;
} WkBodies;

typedef struct WkPhys WkPhys;

uint32_t wk_abi(void);
/* Best instruction set of this processor. */
uint32_t wk_best_isa(void);

/* Everything is allocated here: a step allocates nothing. Null without memory. */
WkPhys *wk_phys_create(uint32_t capacity, uint32_t boxes, uint32_t isa);
void wk_phys_destroy(WkPhys *p);
/* Forgets the contacts, when the bodies are others. */
void wk_phys_reset(WkPhys *p);
/* `heights` has side * side samples from -extent to extent, row by row along x; they are copied.
 * Returns 0 when something does not fit. */
uint32_t wk_phys_scene(WkPhys *p, const float *heights, uint32_t side, float extent, const WkBox *boxes, uint32_t box_count);
void wk_phys_step(WkPhys *p, const WkStep *step, WkBodies *bodies);
/* Speed that a blast gives to each sphere, `share` being its part of the impulse per kilogram. */
/* Eight ragdolls: thirteen points each (head; right and left shoulder, hip, elbow, hand, knee and
 * foot) and the least and most length of what joins them. */
#define WK_LIMBS 13
#define WK_LINKS 34
/* Points on a side of the ground that each one carries, how many go in a meter, and the boxes around it. */
#define WK_PATCH 13
#define WK_PER_METER 2.0f
#define WK_NEAR 8
typedef struct {
    float pos[WK_LIMBS][3][8], vel[WK_LIMBS][3][8];
    float least[WK_LINKS][8], most[WK_LINKS][8];
    float awake[8]; /* 0 or 1 */
    float speed[8]; /* out: of its fastest point */
    float size[8];  /* times the thickness of a person */
    float corner[2][8]; /* x and z of the first point of its ground, whose rows go along x */
    float ground[WK_PATCH * WK_PATCH][8];
    float lo[WK_NEAR][3][8], hi[WK_NEAR][3][8]; /* far away where there is no box */
    uint32_t boxes; /* the most that one of the eight has */
} WkRagdoll8;
typedef struct {
    float dt;
    uint32_t substeps;
    float gravity, friction, air_drag, half, max_speed;
} WkRagdollStep;
/* Moves each one over its own ground and boxes, so a map can be of any size. */
void wk_ragdoll_step(uint32_t isa, const WkRagdollStep *step, WkRagdoll8 *ragdolls, uint32_t count);

/* Buildings: what holds what. The edges of part i go from first[i] to first[i + 1]. */
#define WK_NOT_HELD 255
typedef struct {
    uint32_t count;
    const uint32_t *first;
    const uint16_t *to;
    const uint8_t *cost, *limit;
} WkStruts;
/* feet: 0 gone, 1 there, 2 on the ground. Fills `depth` and gives how many parts are held. */
uint32_t wk_struct_hold(const WkStruts *struts, const uint8_t *feet, uint8_t *depth, uint16_t *queue);

void wk_blast(uint32_t count, const float *pos, const float *share, const float at[3], float reach, float power, float lift, float max_speed, float *kick);
/* The water at `count` points: height of the surface, its normal and the flow, seven floats each. */
void wk_water_sample(const WkWater *water, uint32_t isa, uint32_t count, const float *pos, float *out);

/* Living crowd 2D separation & volumetric repulsion over a 64x64 CSR grid. */
typedef struct {
    uint32_t count;
    uint32_t mode; /* 0: linear separation, 1: inverse-Archimedes spherical-cap pressure */
    float crowd_radius, pack_radius, height_limit, stiffness;
    const float *pos_x, *pos_z, *lift, *radius;
    const uint8_t *active;
    float *sep_x, *sep_z, *crowd_x, *crowd_z;
    uint32_t *pack_near;
} WkCrowd;

typedef struct {
    uint32_t *cell_of, *cells, *sorted_id;
    float *sx, *sz, *slift, *sr, *sactive;
    float inv_cell;
} WkCrowdScratch;

void wk_crowd_sep(uint32_t isa, const WkCrowd *crowd, WkCrowdScratch *scratch);
void wk_crowd_build(uint32_t isa, const WkCrowd *crowd, WkCrowdScratch *scratch);
void wk_crowd_sep_range(uint32_t isa, const WkCrowd *crowd, const WkCrowdScratch *scratch, uint32_t from, uint32_t to);

/* 6-DoF Zero-G / Tunable-Gravity Spacecraft & Flying Units. */
typedef struct {
    float dt;
    float gravity[3];
    float air_drag;
    float assist; /* 0.0 = pure Newtonian (FA-Off), 1.0 = full RCS stabilization */
    float lin_damp, ang_damp;
    float max_speed; /* <= 0 means unlimited */
    float bounds_half, bounce; /* bounds_half <= 0 means unbounded */
    const WkWell *wells;
    uint32_t well_count;
    uint32_t collision_mode; /* 0 = none, 1 = linear 3D, 2 = inverse-Archimedes 3D volumetric */
    float repel_stiffness;
} WkSpaceParams;

typedef struct {
    uint32_t count;
    float *px, *py, *pz;
    float *vx, *vy, *vz;
    float *qx, *qy, *qz, *qw;
    float *wx, *wy, *wz;
    const float *inv_mass, *inv_ix, *inv_iy, *inv_iz;
    const float *thrust_x, *thrust_y, *thrust_z;
    const float *torque_x, *torque_y, *torque_z;
    const float *cmd_x, *cmd_y, *cmd_z;
    const float *cmd_rx, *cmd_ry, *cmd_rz;
    const float *radius;
} WkSpaceBodies;

typedef struct {
    uint32_t *cell_of, *cells, *sorted_id;
    float *sx, *sy, *sz, *sr;
    float inv_cell;
} WkSpaceScratch;

void wk_space_step(uint32_t isa, const WkSpaceParams *params, WkSpaceBodies *bodies, WkSpaceScratch *scratch);
void wk_space_integrate_range(uint32_t isa, const WkSpaceParams *params, WkSpaceBodies *bodies, uint32_t from, uint32_t to);
void wk_space_grid_build(uint32_t isa, const WkSpaceParams *params, const WkSpaceBodies *bodies, WkSpaceScratch *scratch);
void wk_space_collide_range(uint32_t isa, const WkSpaceParams *params, WkSpaceBodies *bodies, const WkSpaceScratch *scratch, uint32_t from, uint32_t to);

#endif
