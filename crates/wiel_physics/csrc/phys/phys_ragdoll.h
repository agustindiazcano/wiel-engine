/* Ragdolls, eight at a time: all of them have the same bones, so each lane is one body and no
 * coloring is needed. Positions are corrected directly in small steps (XPBD without give): bones
 * keep their length, what may only come near keeps a least distance, and knees bend one way. They
 * touch the ground and the boxes that each one carries with it, which Rust looks up on the map, and
 * neither each other nor the bodies of the solver.
 * `src/game/ragdoll.rs` has the same steps in Rust: change both. */

/* Whoever gets inside a box with less than this over them comes out by the top, or would go from step to step. */
#define STEP_UP 0.3f

static const uint8_t LINK[WK_LINKS][2] = {
    /* Trunk, neck, arms and legs */
    {1, 2}, {3, 4}, {1, 3}, {2, 4}, {1, 4}, {2, 3}, {0, 1}, {0, 2},
    {1, 5}, {2, 6}, {5, 7}, {6, 8}, {3, 9}, {4, 10}, {9, 11}, {10, 12},
    /* What only keeps its distance: neck, folded arms and legs, and limbs against the trunk */
    {0, 3}, {0, 4}, {1, 7}, {2, 8}, {3, 11}, {4, 12}, {9, 10}, {11, 12},
    {0, 5}, {0, 6}, {2, 5}, {1, 6}, {1, 9}, {2, 10}, {4, 9}, {3, 10}, {3, 5}, {4, 6},
};
static const float LIMB_RADIUS[WK_LIMBS] = {0.11f, 0.12f, 0.12f, 0.12f, 0.12f, 0.05f, 0.05f, 0.05f, 0.05f, 0.065f, 0.065f, 0.06f, 0.06f};
static const float LIMB_WEIGHT[WK_LIMBS] = {1 / 6.0f, 1 / 14.0f, 1 / 14.0f, 1 / 13.0f, 1 / 13.0f, 1 / 2.5f, 1 / 2.5f, 1 / 1.5f, 1 / 1.5f, 1 / 4.5f, 1 / 4.5f, 1 / 2.0f, 1 / 2.0f};
/* How far behind the first point the second one can go, seen from the trunk: thighs and head. */
static const uint8_t AHEAD[4][2] = {{3, 9}, {4, 10}, {1, 0}, {2, 0}};
static const float BEHIND[4] = {-0.20f, -0.20f, -0.10f, -0.10f};
/* Hip, knee and foot */
static const uint8_t KNEE[2][3] = {{3, 9, 11}, {4, 10, 12}};

/* Height of the ground of each one and its slopes. */
WK_INLINE f8 ground8(const WkRagdoll8 *r, f8 x, f8 z, f8 *sx, f8 *sz) {
    static const float LANE[8] = {0, 1, 2, 3, 4, 5, 6, 7};
    const f8 zero = f8_set(0.0f), per = f8_set(WK_PER_METER), last = f8_set((float)(WK_PATCH - 1)), before = f8_set((float)(WK_PATCH - 2));
    f8 u = f8_clamp(f8_mul(f8_sub(x, f8_load(r->corner[0])), per), zero, last), v = f8_clamp(f8_mul(f8_sub(z, f8_load(r->corner[1])), per), zero, last);
    f8 i = f8_min(f8_floor(u), before), j = f8_min(f8_floor(v), before), s = f8_sub(u, i), t = f8_sub(v, j);
    f8 at = f8_mad(f8_mad(j, f8_set((float)WK_PATCH), i), f8_set(8.0f), f8_load(LANE));
    const float *g = r->ground[0];
    f8 a = f8_look(g, at), b = f8_look(g + 8, at), c = f8_look(g + 8 * WK_PATCH, at), d = f8_look(g + 8 * WK_PATCH + 8, at);
    f8 both = f8_add(f8_sub(a, b), f8_sub(d, c));
    *sx = f8_mul(f8_mad(both, t, f8_sub(b, a)), per);
    *sz = f8_mul(f8_mad(both, s, f8_sub(c, a)), per);
    return f8_mad(f8_mul(both, s), t, f8_mad(f8_sub(b, a), s, f8_mad(f8_sub(c, a), t, a)));
}

/* Pushes a point out along `n` by `deep` where that is over zero, and holds it by friction. */
WK_INLINE v8 push_out(v8 at, v8 from, v8 n, f8 deep, f8 friction) {
    f8 in = f8_max(deep, f8_set(0.0f));
    v8 slid = v8_sub(at, from);
    slid = v8_nmad(n, v8_dot(slid, n), slid);
    f8 far = f8_sqrt(v8_dot(slid, slid)), held = f8_min(f8_set(1.0f), f8_div(f8_mul(friction, in), f8_max(far, f8_set(1e-9f))));
    return v8_nmad(slid, held, v8_mad(n, in, at));
}

WK_INLINE v8 meet_box(v8 at, v8 *from, f8 r, const float lo[3][8], const float hi[3][8], f8 friction) {
    const f8 zero = f8_set(0.0f), one = f8_set(1.0f);
    v8 a = v8_load(lo), b = v8_load(hi);
    v8 q = v8_of(f8_clamp(at.x, a.x, b.x), f8_clamp(at.y, a.y, b.y), f8_clamp(at.z, a.z, b.z)), to = v8_sub(at, q);
    f8 d = f8_sqrt(v8_dot(to, to)), out = f8_lt(f8_set(1e-6f), d);
    v8 n = v8_mul(to, f8_div(one, f8_max(d, f8_set(1e-6f))));
    /* Inside: over the step if there is little left, or by the nearest side. It comes out without any speed for it. */
    f8 left = f8_sub(at.x, a.x), right = f8_sub(b.x, at.x), back = f8_sub(at.z, a.z), front = f8_sub(b.z, at.z), up = f8_sub(b.y, at.y);
    f8 dx = f8_min(left, right), dz = f8_min(back, front), least = f8_min(up, f8_min(dx, dz));
    f8 over = f8_lt(up, f8_set(STEP_UP));
    f8 by_x = f8_pick(over, zero, f8_and(f8_lt(dx, up), f8_lt(dx, dz))), by_y = f8_pick(over, zero, f8_lt(least, up));
    f8 nx = f8_and(by_x, f8_pick(f8_lt(left, right), f8_set(-1.0f), one));
    f8 nz = f8_pick(by_x, zero, f8_and(by_y, f8_pick(f8_lt(back, front), f8_set(-1.0f), one)));
    f8 ny = f8_pick(by_y, zero, one);
    f8 far = f8_pick(out, zero, f8_add(f8_pick(over, up, least), r));
    v8 away = v8_mul(v8_of(nx, ny, nz), far);
    v8 met = push_out(at, *from, n, f8_pick(out, f8_sub(r, d), zero), friction);
    *from = v8_add(*from, away);
    return v8_add(met, away);
}

static void step_ragdolls(const WkRagdollStep *step, WkRagdoll8 *r) {
    const f8 zero = f8_set(0.0f), one = f8_set(1.0f), friction = f8_set(step->friction), half = f8_set(step->half);
    const uint32_t substeps = step->substeps ? step->substeps : 1;
    const float dt = step->dt / (float)substeps;
    const f8 h = f8_set(dt), per_h = f8_set(1.0f / dt), fall = f8_set(step->gravity * dt), drag = f8_set(wk_max(1.0f - step->air_drag * dt, 0.0f));
    const f8 top = f8_set(step->max_speed), awake = f8_lt(zero, f8_load(r->awake)), size = f8_load(r->size);
    v8 pos[WK_LIMBS], vel[WK_LIMBS], from[WK_LIMBS];
    f8 lo[WK_LINKS], hi[WK_LINKS];
    for (int i = 0; i < WK_LIMBS; i++) { pos[i] = v8_load(r->pos[i]); vel[i] = v8_load(r->vel[i]); }
    for (int l = 0; l < WK_LINKS; l++) { lo[l] = f8_load(r->least[l]); hi[l] = f8_load(r->most[l]); }
    for (uint32_t n = 0; n < substeps; n++) {
        for (int i = 0; i < WK_LIMBS; i++) {
            vel[i].y = f8_sub(vel[i].y, fall);
            vel[i] = v8_mul(vel[i], drag);
            from[i] = pos[i];
            pos[i] = v8_mad(vel[i], h, pos[i]);
        }
        for (int l = 0; l < WK_LINKS; l++) {
            int a = LINK[l][0], b = LINK[l][1];
            v8 to = v8_sub(pos[b], pos[a]);
            f8 d = f8_max(f8_sqrt(v8_dot(to, to)), f8_set(1e-6f)), off = f8_sub(d, f8_clamp(d, lo[l], hi[l]));
            f8 k = f8_div(off, f8_mul(d, f8_set(LIMB_WEIGHT[a] + LIMB_WEIGHT[b])));
            pos[a] = v8_mad(to, f8_mul(k, f8_set(LIMB_WEIGHT[a])), pos[a]);
            pos[b] = v8_nmad(to, f8_mul(k, f8_set(LIMB_WEIGHT[b])), pos[b]);
        }
        /* Knees: the shin only folds back, around the line between both hips and both shoulders. */
        v8 side = v8_add(v8_sub(pos[2], pos[1]), v8_sub(pos[4], pos[3]));
        side = v8_mul(side, f8_div(one, f8_max(f8_sqrt(v8_dot(side, side)), f8_set(1e-6f))));
        for (int s = 0; s < 2; s++) {
            int a = KNEE[s][0], b = KNEE[s][1], c = KNEE[s][2];
            v8 thigh = v8_sub(pos[b], pos[a]), shin = v8_sub(pos[c], pos[b]);
            v8 gc = v8_cross(side, thigh), ga = v8_cross(side, shin), gb = v8_sub(v8_sub(v8_of(zero, zero, zero), ga), gc);
            f8 bent = v8_dot(shin, gc);
            f8 w = f8_mad(v8_dot(ga, ga), f8_set(LIMB_WEIGHT[a]), f8_mad(v8_dot(gb, gb), f8_set(LIMB_WEIGHT[b]), f8_mul(v8_dot(gc, gc), f8_set(LIMB_WEIGHT[c]))));
            f8 k = f8_div(f8_max(f8_neg(bent), zero), f8_max(w, f8_set(1e-6f)));
            pos[a] = v8_mad(ga, f8_mul(k, f8_set(LIMB_WEIGHT[a])), pos[a]);
            pos[b] = v8_mad(gb, f8_mul(k, f8_set(LIMB_WEIGHT[b])), pos[b]);
            pos[c] = v8_mad(gc, f8_mul(k, f8_set(LIMB_WEIGHT[c])), pos[c]);
        }
        v8 front = v8_cross(side, v8_sub(v8_add(pos[1], pos[2]), v8_add(pos[3], pos[4])));
        front = v8_mul(front, f8_div(one, f8_max(f8_sqrt(v8_dot(front, front)), f8_set(1e-6f))));
        for (int s = 0; s < 4; s++) {
            int a = AHEAD[s][0], b = AHEAD[s][1];
            f8 lack = f8_max(f8_sub(f8_set(BEHIND[s]), v8_dot(v8_sub(pos[b], pos[a]), front)), zero);
            f8 k = f8_div(lack, f8_set(LIMB_WEIGHT[a] + LIMB_WEIGHT[b]));
            pos[a] = v8_nmad(front, f8_mul(k, f8_set(LIMB_WEIGHT[a])), pos[a]);
            pos[b] = v8_mad(front, f8_mul(k, f8_set(LIMB_WEIGHT[b])), pos[b]);
        }
        for (int i = 0; i < WK_LIMBS; i++) {
            const f8 radius = f8_mul(f8_set(LIMB_RADIUS[i]), size), wall = f8_sub(half, radius);
            f8 sx, sz, height = ground8(r, pos[i].x, pos[i].z, &sx, &sz);
            f8 per = f8_div(one, f8_sqrt(f8_mad(sx, sx, f8_mad(sz, sz, one))));
            v8 up = v8_of(f8_mul(f8_neg(sx), per), per, f8_mul(f8_neg(sz), per));
            pos[i] = push_out(pos[i], from[i], up, f8_sub(radius, f8_mul(f8_sub(pos[i].y, height), per)), friction);
            for (uint32_t b = 0; b < r->boxes; b++) pos[i] = meet_box(pos[i], &from[i], radius, r->lo[b], r->hi[b], friction);
            pos[i].x = f8_clamp(pos[i].x, f8_neg(wall), wall);
            pos[i].z = f8_clamp(pos[i].z, f8_neg(wall), wall);
            vel[i] = v8_mul(v8_sub(pos[i], from[i]), per_h);
            f8 speed = f8_sqrt(v8_dot(vel[i], vel[i]));
            vel[i] = v8_mul(vel[i], f8_min(one, f8_div(top, f8_max(speed, f8_set(1e-6f)))));
        }
    }
    f8 fastest = zero;
    for (int i = 0; i < WK_LIMBS; i++) {
        v8 a = v8_load(r->pos[i]), v = v8_load(r->vel[i]);
        fastest = f8_max(fastest, v8_dot(vel[i], vel[i]));
        v8_store(r->pos[i], v8_of(f8_pick(awake, pos[i].x, a.x), f8_pick(awake, pos[i].y, a.y), f8_pick(awake, pos[i].z, a.z)));
        v8_store(r->vel[i], v8_of(f8_pick(awake, vel[i].x, v.x), f8_pick(awake, vel[i].y, v.y), f8_pick(awake, vel[i].z, v.z)));
    }
    f8_store(r->speed, f8_and(awake, f8_sqrt(fastest)));
}

void WK_FN(wk_ragdolls)(const WkRagdollStep *step, WkRagdoll8 *r, uint32_t count) {
    for (uint32_t i = 0; i < count; i++) {
        int any = 0;
        for (int k = 0; k < 8; k++) any |= r[i].awake[k] != 0.0f;
        if (any) step_ragdolls(step, &r[i]);
    }
}
