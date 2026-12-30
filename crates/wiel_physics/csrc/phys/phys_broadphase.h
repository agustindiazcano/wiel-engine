/* Who may touch whom in this step: a counting-sort grid of columns whose rows along x are
 * contiguous, so that a search reads three runs of memory, eight spheres at a time. Cells do not
 * tell heights apart: comparing eight distances costs less than visiting cells that are empty. */

/* Closer than touching plus this, a pair is kept for the whole step. */
#define PAIR_MARGIN 0.04f
/* A contact deeper than this wakes the sleeper that an awake body presses on. */
#define WAKE_OVERLAP 0.008f
#define WAKE_TRAVEL 0.01f

static float sphere_speed2(const WkPhys *p, uint32_t s, float v[3]) {
    const float *m = p->motion + 8 * p->body_of[s], *a = p->ball + 8 * s + 4;
    v[0] = m[0] + m[4] * a[2] - m[5] * a[1];
    v[1] = m[1] + m[5] * a[0] - m[3] * a[2];
    v[2] = m[2] + m[3] * a[1] - m[4] * a[0];
    return v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
}

/* How far a sphere may go in the step. */
static void set_reach(WkPhys *p, const WkStep *step, uint32_t s) {
    float v[3];
    p->reach[s] = wk_min(sqrtf(sphere_speed2(p, s, v)) * step->dt, 1.0f) + PAIR_MARGIN * 0.5f;
}

/* Gives a body its weight for the solver. A sleeper weighs infinitely: it is a fixed support. */
static void set_weight(WkPhys *p, const WkBodies *b, uint32_t body) {
    uint32_t i = p->first[body];
    float *place = p->place + 8 * body;
    if (p->body_asleep[body]) {
        place[3] = place[4] = 0.0f;
        return;
    }
    const float *arm = b->arm + 3 * i;
    if (p->parts[body] == 1) {
        place[3] = b->inv_mass[i];
        place[4] = 2.5f * b->inv_mass[i] / (b->radius[i] * b->radius[i]);
    } else {
        /* Eight equal weights at the corners. Exact for a cube; a flat box turns as if it were
         * the cube with the same diagonal. */
        place[3] = b->inv_mass[i] * 0.125f;
        place[4] = place[3] * 1.5f / wk_max(arm[0] * arm[0] + arm[1] * arm[1] + arm[2] * arm[2], 1e-6f);
    }
}

static void wake(WkPhys *p, WkBodies *b, uint32_t body) {
    if (!p->body_asleep[body]) return;
    p->body_asleep[body] = 0;
    set_weight(p, b, body);
    for (uint32_t i = p->first[body]; i < p->first[body] + p->parts[body]; i++) {
        b->asleep[i] = 0;
        b->fresh[i] = 1;
        b->slow_for[i] = 0.0f;
        p->queue[p->queued++] = i;
    }
    b->any_fresh = 1;
}

static int leaves(const WkPhys *p, const WkStep *step, const WkBodies *b, uint32_t s) {
    float v[3];
    const float *at = p->ball + 8 * s, *from = b->anchor + 3 * s;
    float x = at[0] - from[0], y = at[1] - from[1], z = at[2] - from[2];
    return sphere_speed2(p, s, v) > step->sleep_speed * step->sleep_speed || x * x + y * y + z * z > WAKE_TRAVEL * WAKE_TRAVEL;
}

WK_INLINE int32_t cell_at(const WkPhys *p, float v) { return wk_floor(v * p->cell); }

static void build_grid(WkPhys *p, uint32_t n) {
    p->widest = 0.0f;
    for (uint32_t i = 0; i < n; i++) p->widest = wk_max(p->widest, p->ball[8 * i + 3]);
    p->cell = 1.0f / (2.0f * p->widest + 2.0f * PAIR_MARGIN);
    memset(p->cells, 0, (GRID_CELLS + 1) * sizeof(uint32_t));
    for (uint32_t i = 0; i < n; i++) {
        const float *s = p->ball + 8 * i;
        uint32_t c = (uint32_t)cell_at(p, s[2]) % GRID_Z * GRID_X + (uint32_t)cell_at(p, s[0]) % GRID_X;
        p->cell_of[i] = c;
        p->cells[c]++;
    }
    uint32_t sum = 0;
    for (uint32_t c = 0; c <= GRID_CELLS; c++) {
        sum += p->cells[c];
        p->cells[c] = sum;
    }
    for (uint32_t i = n; i-- > 0;) {
        uint32_t k = --p->cells[p->cell_of[i]];
        for (int c = 0; c < 4; c++) p->sorted[c][k] = p->ball[8 * i + c];
        p->sorted[4][k] = p->reach[i];
        float v[3];
        sphere_speed2(p, i, v);
        for (int c = 0; c < 3; c++) p->sorted[5 + c][k] = v[c];
        p->sorted_id[k] = i;
    }
}

/* Previous impulses of a contact, seen from `a`. */
static void recall(const Book *old, uint32_t a, uint32_t b, Kept *out) {
    for (uint32_t k = old->first[a], end = k + old->count[a]; k < end; k++) {
        if (old->list[k].b == b) {
            *out = old->list[k];
            return;
        }
    }
    for (uint32_t k = old->first[b], end = k + old->count[b]; k < end; k++) {
        if (old->list[k].b == a) {
            out->push = old->list[k].push;
            for (int c = 0; c < 3; c++) { out->rub[c] = -old->list[k].rub[c]; out->roll[c] = -old->list[k].roll[c]; }
            return;
        }
    }
}

/* Runs over the spheres that may touch `s`, either to list its pairs or, with `only_wake`, to wake
 * the sleepers it was holding. A pair is listed by whoever may go farther, or by the first of two
 * equals: a single fast body does not make the others look far. */
static void search(WkPhys *p, const WkStep *step, WkBodies *b, uint32_t s, int only_wake) {
    const float *at = p->ball + 8 * s;
    float x = at[0], y = at[1], z = at[2], r = at[3], reach = p->reach[s];
    Book *now = &p->pairs[p->turn], *old = &p->pairs[p->turn ^ 1];
    float extent = r + p->widest + 2.0f * reach;
    int32_t x0 = cell_at(p, x - extent), x1 = cell_at(p, x + extent);
    int32_t z0 = cell_at(p, z - extent), z1 = cell_at(p, z + extent);
    /* In 64 bits: from very far away the difference does not fit in 32, and the loop would hardly end */
    if ((int64_t)x1 - x0 >= GRID_X) x1 = x0 + GRID_X - 1;
    if ((int64_t)z1 - z0 >= GRID_Z) z1 = z0 + GRID_Z - 1;
    uint32_t xa = (uint32_t)x0 % GRID_X, xb = (uint32_t)x1 % GRID_X, body = p->body_of[s];
    const f8 px = f8_set(x), py = f8_set(y), pz = f8_set(z), pr = f8_set(r + reach), mine = f8_set(reach);
    float v[3];
    sphere_speed2(p, s, v);
    const f8 vx = f8_set(v[0]), vy = f8_set(v[1]), vz = f8_set(v[2]), dt = f8_set(step->dt), radius = f8_set(r);
    for (int32_t iz = z0; iz <= z1; iz++) {
        uint32_t row = (uint32_t)iz % GRID_Z * GRID_X;
        uint32_t runs[2][2] = {{p->cells[row + xa], p->cells[row + xb + 1]}, {0, 0}};
        if (xa > xb) {
            runs[0][1] = p->cells[row + GRID_X];
            runs[1][0] = p->cells[row];
            runs[1][1] = p->cells[row + xb + 1];
        }
        for (int q = 0; q < 2; q++) {
            for (uint32_t k = runs[q][0]; k < runs[q][1]; k += 8) {
                f8 dx = f8_sub(px, f8_load(p->sorted[0] + k)), dy = f8_sub(py, f8_load(p->sorted[1] + k)), dz = f8_sub(pz, f8_load(p->sorted[2] + k));
                f8 theirs = f8_load(p->sorted[4] + k), far = f8_add(pr, f8_add(f8_load(p->sorted[3] + k), theirs));
                uint32_t bits = f8_bits(f8_lt(f8_mad(dx, dx, f8_mad(dy, dy, f8_mul(dz, dz))), f8_mul(far, far)));
                if (!only_wake) bits &= ~f8_bits(f8_lt(mine, theirs));
                if (runs[q][1] - k < 8) bits &= (1u << (runs[q][1] - k)) - 1u;
                if (!bits) continue;
                /* Close enough for how fast they come together? */
                f8 d8 = f8_sqrt(f8_mad(dx, dx, f8_mad(dy, dy, f8_mul(dz, dz))));
                f8 come = f8_mul(f8_sub(f8_load(p->sorted[5] + k), vx), dx);
                come = f8_mad(f8_sub(f8_load(p->sorted[6] + k), vy), dy, come);
                come = f8_mad(f8_sub(f8_load(p->sorted[7] + k), vz), dz, come);
                come = f8_div(come, f8_max(d8, f8_set(1e-5f)));
                f8 gap8 = f8_sub(f8_sub(d8, radius), f8_load(p->sorted[3] + k));
                if (!only_wake) bits &= f8_bits(f8_lt(gap8, f8_mad(f8_max(come, f8_set(0.0f)), dt, f8_set(PAIR_MARGIN))));
                if (!bits) continue;
                float gaps[8], closing[8], apart[8];
                f8_store(gaps, gap8);
                f8_store(closing, come);
                f8_store(apart, d8);
                for (; bits; bits &= bits - 1) {
                    uint32_t lane = wk_ctz32(bits), o = p->sorted_id[k + lane], other = p->body_of[o];
                    if (other == body || (p->searched[o] == p->stamp && p->reach[o] == reach)) continue;
                    if (only_wake) {
                        if (p->body_asleep[other] && gaps[lane] < 2.0f * PAIR_MARGIN) wake(p, b, other);
                        continue;
                    }
                    if (apart[lane] < 1e-5f || now->len == p->max_pairs) continue;
                    Kept *pair = &now->list[now->len++];
                    memset(pair, 0, sizeof *pair);
                    recall(old, s, o, pair);
                    pair->a = s;
                    pair->b = o;
                    if (closing[lane] > step->rest_speed * 0.5f || gaps[lane] < -WAKE_OVERLAP) wake(p, b, other);
                }
            }
        }
    }
}

static void find_pairs(WkPhys *p, const WkStep *step, WkBodies *b) {
    uint32_t n = b->count;
    /* A body that moves away wakes the sleepers that were touching it, which may rest on it. */
    Book *old = &p->pairs[p->turn ^ 1];
    p->queued = 0;
    for (uint32_t k = 0; k < old->len; k++) {
        uint32_t i = old->list[k].a, j = old->list[k].b;
        uint32_t bi = p->body_of[i], bj = p->body_of[j];
        if (p->body_asleep[bi] == p->body_asleep[bj]) continue;
        if (p->body_asleep[bi] ? leaves(p, step, b, j) : leaves(p, step, b, i)) wake(p, b, p->body_asleep[bi] ? bi : bj);
    }
    if (b->any_fresh) {
        /* Pairs of two sleepers are not listed: whoever was just woken looks around once. The ones
         * woken here look around in the next step. */
        b->any_fresh = 0;
        uint32_t looking = 0;
        for (uint32_t i = 0; i < n; i++) if (b->fresh[i]) { b->fresh[i] = 0; p->cell_of[looking++] = i; }
        p->stamp++;
        for (uint32_t k = 0; k < looking; k++) {
            uint32_t s = p->cell_of[k];
            if (!p->body_asleep[p->body_of[s]] && leaves(p, step, b, s)) search(p, step, b, s, 1);
        }
    }
    p->queued = 0;
    for (uint32_t i = 0; i < n; i++) if (!p->body_asleep[p->body_of[i]]) p->queue[p->queued++] = i;
    p->stamp++;
    Book *now = &p->pairs[p->turn];
    memset(now->count, 0, p->capacity * sizeof(uint32_t));
    now->len = 0;
    /* The list grows with whoever is woken on the way. */
    for (uint32_t k = 0; k < p->queued; k++) {
        uint32_t s = p->queue[k];
        p->searched[s] = p->stamp;
        now->first[s] = now->len;
        search(p, step, b, s, 0);
        now->count[s] = now->len - now->first[s];
    }
}
