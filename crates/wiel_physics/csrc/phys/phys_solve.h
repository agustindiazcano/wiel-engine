/* Contacts by soft impulses in small steps (the "TGS Soft" of Box2D v3): each sub-step starts from
 * the impulses of the one before, pushes with a damped spring, moves, and then takes away the speed
 * that the spring added. Contacts keep their impulses between steps, which is why piles do not
 * creep: friction already holds what it held a step ago. */

/* Stiffness of the contacts against the sub-steps per second, and damping ratio. */
#ifndef WK_HERTZ
#define WK_HERTZ 0.25f
#endif
#ifndef WK_DAMPING
#define WK_DAMPING 10.0f
#endif
/* Fastest that an overlap is undone, in m/s. */
#define PUSH_SPEED 3.0f
#define SLEEP_TIME 0.25f
/* A body that floats in calm water rests when it is this slow, for this long. */
#define FLOAT_SPEED 0.012f
#define FLOAT_TIME 1.0f

typedef struct { float rate, mass, give; } Soft;
typedef struct { v8 v, w; f8 spare[2]; } Motion8;

static Soft softness(float hertz, float damping, float h) {
    float omega = 6.28318531f * hertz, a1 = 2.0f * damping + h * omega, a2 = h * omega * a1, a3 = 1.0f / (1.0f + a2);
    Soft s = {omega / a1, a2 * a3, a3};
    return s;
}

WK_INLINE Motion8 take(const WkPhys *p, const int32_t body[8]) {
    f8 r[8];
    Motion8 m;
    f8_gather_rows(p->motion, body, r);
    m.v = v8_of(r[0], r[1], r[2]);
    m.w = v8_of(r[3], r[4], r[5]);
    m.spare[0] = r[6];
    m.spare[1] = r[7];
    return m;
}

WK_INLINE void put(WkPhys *p, const int32_t body[8], Motion8 m) {
    f8 r[8] = {m.v.x, m.v.y, m.v.z, m.w.x, m.w.y, m.w.z, m.spare[0], m.spare[1]};
    f8_scatter_rows(p->motion, body, r);
}

WK_INLINE void kick(Motion8 *m, v8 impulse, v8 arm, f8 w, f8 i) {
    m->v = v8_mad(impulse, w, m->v);
    m->w = v8_mad(v8_cross(arm, impulse), i, m->w);
}

WK_INLINE f8 inverse(f8 k) { return f8_and(f8_lt(f8_set(0.0f), k), f8_div(f8_set(1.0f), f8_max(k, f8_set(1e-20f)))); }

/* ---- Lanes ---- */

static void fill_pairs(WkPhys *p, const WkStep *step, const WkBodies *b) {
    Book *now = &p->pairs[p->turn];
    uint32_t start[COLORS + 1], room[COLORS] = {0}, spill = 0;
    memset(p->used, 0, p->bodies * sizeof(uint64_t));
    for (uint32_t i = 0; i < now->len; i++) {
        uint32_t a = p->body_of[now->list[i].a], c = p->body_of[now->list[i].b];
        /* A sleeper does not move: any number of lanes may read it. */
        uint64_t taken = (p->body_asleep[a] ? 0 : p->used[a]) | (p->body_asleep[c] ? 0 : p->used[c]);
        if (taken == ~(uint64_t)0) {
            p->color[i] = (uint16_t)(COLORS + spill++);
            continue;
        }
        uint32_t color = wk_ctz64(~taken);
        p->used[a] |= (uint64_t)1 << color;
        p->used[c] |= (uint64_t)1 << color;
        p->color[i] = (uint16_t)color;
        room[color]++;
    }
    uint32_t batches = 0;
    for (uint32_t c = 0; c < COLORS; c++) {
        start[c] = batches * 8;
        batches += (room[c] + 7) / 8;
        if (room[c] % 8) {
            Pairs8 *last = &p->pair_batches[batches - 1];
            memset(last, 0, sizeof *last);
            for (int k = 0; k < 8; k++) last->a[k] = last->b[k] = last->sa[k] = last->sb[k] = (int32_t)p->capacity;
        }
    }
    start[COLORS] = batches * 8;
    if (spill > SPILL) spill = SPILL;
    for (uint32_t s = 0; s < spill; s++) {
        Pairs8 *alone = &p->pair_batches[batches++];
        memset(alone, 0, sizeof *alone);
        for (int k = 0; k < 8; k++) alone->a[k] = alone->b[k] = alone->sa[k] = alone->sb[k] = (int32_t)p->capacity;
    }
    p->pair_batch_count = batches;
    for (uint32_t i = 0; i < now->len; i++) {
        uint32_t color = p->color[i], at;
        if (color < COLORS) at = start[color]++;
        else if (color - COLORS < SPILL) at = start[COLORS] + 8 * (color - COLORS);
        else { p->pair_slot[i] = UINT32_MAX; continue; }
        p->pair_slot[i] = at;
        const Kept *c = &now->list[i];
        Pairs8 *q = &p->pair_batches[at / 8];
        uint32_t k = at % 8, x = p->body_of[c->a], y = p->body_of[c->b];
        q->sa[k] = (int32_t)c->a; q->sb[k] = (int32_t)c->b;
        q->a[k] = (int32_t)x; q->b[k] = (int32_t)y;
        q->wa[k] = p->place[8 * x + 3]; q->ia[k] = p->place[8 * x + 4];
        q->wb[k] = p->place[8 * y + 3]; q->ib[k] = p->place[8 * y + 4];
        /* Boxes do not roll on each other. */
        int ball_a = p->parts[x] == 1, ball_b = p->parts[y] == 1;
        float ra = ball_a ? b->radius[c->a] : INFINITY, rb = ball_b ? b->radius[c->b] : INFINITY, turn = q->ia[k] + q->ib[k];
        q->mr[k] = (ball_a || ball_b) && turn > 0.0f ? 1.0f / turn : 0.0f;
        q->grip[k] = ball_a || ball_b ? step->rolling * wk_min(ra, rb) : 0.0f;
        q->bounce[k] = wk_min(b->bounciness[c->a], b->bounciness[c->b]);
        q->push[k] = c->push;
        q->peak[k] = 0.0f;
        for (int d = 0; d < 3; d++) { q->rub[d][k] = c->rub[d]; q->roll[d][k] = c->roll[d]; }
    }
}

static void fill_fixed(WkPhys *p, const WkStep *step, const WkBodies *b) {
    static const float LIVELY[FIXED_KINDS] = {1.0f, 0.55f, 0.55f, 0.0f};
    Book *now = &p->fixed[p->turn];
    uint32_t start[FIXED_KINDS * FIXED_SLOTS], room[FIXED_KINDS * FIXED_SLOTS] = {0}, batches = 0;
    for (uint32_t i = 0; i < now->len; i++) room[p->color[i]]++;
    for (uint32_t c = 0; c < FIXED_KINDS * FIXED_SLOTS; c++) {
        start[c] = batches * 8;
        for (uint32_t k = 0; k < room[c]; k += 8) {
            Fixed8 *q = &p->fixed_batches[batches++];
            if (room[c] - k < 8) {
                memset(q, 0, sizeof *q);
                for (int l = 0; l < 8; l++) q->a[l] = q->sa[l] = (int32_t)p->capacity;
            }
            q->kind = c / FIXED_SLOTS;
        }
    }
    p->fixed_batch_count = batches;
    for (uint32_t i = 0; i < now->len; i++) {
        uint32_t at = start[p->color[i]]++, k = at % 8;
        p->fixed_slot[i] = at;
        const Kept *c = &now->list[i];
        Fixed8 *q = &p->fixed_batches[at / 8];
        uint32_t x = p->body_of[c->a], which = c->b & 0x0fffffffu;
        q->sa[k] = (int32_t)c->a;
        q->a[k] = (int32_t)x;
        q->wa[k] = p->place[8 * x + 3];
        q->ia[k] = p->place[8 * x + 4];
        int ball = p->parts[x] == 1;
        q->mr[k] = ball && q->ia[k] > 0.0f ? 1.0f / q->ia[k] : 0.0f;
        q->grip[k] = ball ? step->rolling * b->radius[c->a] : 0.0f;
        q->bounce[k] = b->bounciness[c->a] * LIVELY[q->kind];
        q->push[k] = c->push;
        q->peak[k] = 0.0f;
        for (int d = 0; d < 3; d++) { q->rub[d][k] = c->rub[d]; q->roll[d][k] = c->roll[d]; }
        for (int d = 0; d < 6; d++) q->shape[d][k] = 0.0f;
        if (q->kind == FIXED_WALL) {
            q->shape[which < 2 ? 0 : 2][k] = which & 1 ? -1.0f : 1.0f;
            q->shape[3][k] = -step->half;
        } else if (q->kind == FIXED_BOX) {
            for (int d = 0; d < 3; d++) { q->shape[d][k] = p->boxes[which].lo[d]; q->shape[3 + d][k] = p->boxes[which].hi[d]; }
        }
    }
}

/* ---- Geometry, again after every move ---- */

/* Leaves only what rubs along the surface. */
WK_INLINE void flatten(float rub[3][8], v8 n) {
    v8 r = v8_load(rub);
    v8_store(rub, v8_nmad(n, v8_dot(r, n), r));
}

static void measure(WkPhys *p, const WkStep *step) {
    for (uint32_t i = 0; i < p->pair_batch_count; i++) {
        Pairs8 *c = &p->pair_batches[i];
        f8 a[8], b[8];
        f8_gather_rows(p->ball, c->sa, a);
        f8_gather_rows(p->ball, c->sb, b);
        v8 to = v8_of(f8_sub(a[0], b[0]), f8_sub(a[1], b[1]), f8_sub(a[2], b[2]));
        f8 d = f8_sqrt(v8_dot(to, to)), ok = f8_lt(f8_set(1e-5f), d);
        v8 n = v8_mul(to, f8_div(f8_set(1.0f), f8_max(d, f8_set(1e-5f))));
        v8 ra = v8_nmad(n, a[3], v8_of(a[4], a[5], a[6])), rb = v8_mad(n, b[3], v8_of(b[4], b[5], b[6]));
        f8 wa = f8_load(c->wa), wb = f8_load(c->wb), ia = f8_load(c->ia), ib = f8_load(c->ib);
        f8 la = v8_dot(ra, ra), lb = v8_dot(rb, rb), na = v8_dot(ra, n), nb = v8_dot(rb, n), w = f8_add(wa, wb);
        f8 straight = f8_mad(ia, f8_max(f8_nmad(na, na, la), f8_set(0.0f)), f8_mad(ib, f8_max(f8_nmad(nb, nb, lb), f8_set(0.0f)), w));
        /* The most that it can yield sideways: exact for balls */
        f8 across = f8_mad(ia, la, f8_mad(ib, lb, w));
        f8_store(c->gap, f8_sub(d, f8_add(a[3], b[3])));
        f8_store(c->mn, f8_and(ok, inverse(straight)));
        f8_store(c->mt, f8_and(ok, inverse(across)));
        v8_store(c->n, n);
        v8_store(c->ra, ra);
        v8_store(c->rb, rb);
        flatten(c->rub, n);
    }
    for (uint32_t i = 0; i < p->fixed_batch_count; i++) {
        Fixed8 *c = &p->fixed_batches[i];
        f8 a[8], gap;
        v8 n;
        f8_gather_rows(p->ball, c->sa, a);
        measure_fixed(p, step, c, v8_of(a[0], a[1], a[2]), a[3], &n, &gap);
        v8 ra = v8_nmad(n, a[3], v8_of(a[4], a[5], a[6]));
        f8 wa = f8_load(c->wa), ia = f8_load(c->ia), la = v8_dot(ra, ra), na = v8_dot(ra, n);
        f8_store(c->gap, gap);
        f8_store(c->mn, inverse(f8_mad(ia, f8_max(f8_nmad(na, na, la), f8_set(0.0f)), wa)));
        f8_store(c->mt, inverse(f8_mad(ia, la, wa)));
        v8_store(c->n, n);
        v8_store(c->ra, ra);
        flatten(c->rub, n);
    }
}

/* ---- Impulses ---- */

WK_INLINE v8 slip_of(const Motion8 *a, v8 ra) { return v8_add(a->v, v8_cross(a->w, ra)); }

static void start_from_kept(WkPhys *p) {
    for (uint32_t i = 0; i < p->pair_batch_count; i++) {
        Pairs8 *c = &p->pair_batches[i];
        Motion8 a = take(p, c->a), b = take(p, c->b);
        v8 push = v8_mad(v8_load(c->n), f8_load(c->push), v8_load(c->rub)), roll = v8_load(c->roll);
        f8 wa = f8_load(c->wa), wb = f8_load(c->wb), ia = f8_load(c->ia), ib = f8_load(c->ib);
        kick(&a, push, v8_load(c->ra), wa, ia);
        kick(&b, push, v8_load(c->rb), f8_neg(wb), f8_neg(ib));
        a.w = v8_mad(roll, ia, a.w);
        b.w = v8_nmad(roll, ib, b.w);
        put(p, c->a, a);
        put(p, c->b, b);
    }
    for (uint32_t i = 0; i < p->fixed_batch_count; i++) {
        Fixed8 *c = &p->fixed_batches[i];
        Motion8 a = take(p, c->a);
        f8 wa = f8_load(c->wa), ia = f8_load(c->ia);
        kick(&a, v8_mad(v8_load(c->n), f8_load(c->push), v8_load(c->rub)), v8_load(c->ra), wa, ia);
        a.w = v8_mad(v8_load(c->roll), ia, a.w);
        put(p, c->a, a);
    }
}

/* Impulse that is missing, kept shorter than `most`. Returns what changes. */
WK_INLINE v8 bounded(float kept[3][8], v8 slip, f8 mass, f8 most) {
    v8 old = v8_load(kept), wanted = v8_nmad(slip, mass, old);
    f8 len = f8_sqrt(v8_dot(wanted, wanted));
    v8 now = v8_mul(wanted, f8_min(f8_set(1.0f), f8_div(most, f8_max(len, f8_set(1e-12f)))));
    v8_store(kept, now);
    return v8_sub(now, old);
}

/* Change of the push: `soft` pushes overlaps out, without it only the speed is stopped. */
WK_INLINE f8 pushed(float push[8], float peak[8], f8 vn, f8 gap, f8 mn, const Soft *soft, f8 per_h) {
    const f8 zero = f8_set(0.0f), one = f8_set(1.0f);
    f8 apart = f8_lt(zero, gap), old = f8_load(push);
    f8 bias = f8_mul(gap, per_h), scale = one, give = zero;
    if (soft) {
        bias = f8_pick(apart, bias, f8_max(f8_mul(gap, f8_set(soft->rate)), f8_set(-PUSH_SPEED)));
        scale = f8_pick(apart, one, f8_set(soft->mass));
        give = f8_pick(apart, zero, f8_set(soft->give));
    } else {
        bias = f8_and(apart, bias);
    }
    f8 change = f8_nmad(f8_mul(mn, scale), f8_add(vn, bias), f8_neg(f8_mul(give, old)));
    f8 now = f8_max(f8_add(old, change), zero);
    f8_store(push, now);
    f8_store(peak, f8_max(f8_load(peak), now));
    return f8_sub(now, old);
}

static void solve(WkPhys *p, const WkStep *step, const Soft *pair_soft, const Soft *fixed_soft, float h) {
    const f8 friction = f8_set(step->friction), per_h = f8_set(1.0f / h);
    for (uint32_t i = 0; i < p->pair_batch_count; i++) {
        Pairs8 *c = &p->pair_batches[i];
        Motion8 a = take(p, c->a), b = take(p, c->b);
        v8 n = v8_load(c->n), ra = v8_load(c->ra), rb = v8_load(c->rb);
        f8 wa = f8_load(c->wa), wb = f8_neg(f8_load(c->wb)), ia = f8_load(c->ia), ib = f8_neg(f8_load(c->ib)), push = f8_load(c->push);
        v8 roll = bounded(c->roll, v8_sub(a.w, b.w), f8_load(c->mr), f8_mul(push, f8_load(c->grip)));
        a.w = v8_mad(roll, ia, a.w);
        b.w = v8_mad(roll, ib, b.w);
        v8 slip = v8_sub(slip_of(&a, ra), slip_of(&b, rb));
        slip = v8_nmad(n, v8_dot(slip, n), slip);
        v8 rub = bounded(c->rub, slip, f8_load(c->mt), f8_mul(push, friction));
        kick(&a, rub, ra, wa, ia);
        kick(&b, rub, rb, wb, ib);
        f8 vn = v8_dot(v8_sub(slip_of(&a, ra), slip_of(&b, rb)), n);
        v8 out = v8_mul(n, pushed(c->push, c->peak, vn, f8_load(c->gap), f8_load(c->mn), pair_soft, per_h));
        kick(&a, out, ra, wa, ia);
        kick(&b, out, rb, wb, ib);
        put(p, c->a, a);
        put(p, c->b, b);
    }
    for (uint32_t i = 0; i < p->fixed_batch_count; i++) {
        Fixed8 *c = &p->fixed_batches[i];
        Motion8 a = take(p, c->a);
        v8 n = v8_load(c->n), ra = v8_load(c->ra);
        f8 wa = f8_load(c->wa), ia = f8_load(c->ia), push = f8_load(c->push);
        a.w = v8_mad(bounded(c->roll, a.w, f8_load(c->mr), f8_mul(push, f8_load(c->grip))), ia, a.w);
        v8 slip = slip_of(&a, ra);
        slip = v8_nmad(n, v8_dot(slip, n), slip);
        kick(&a, bounded(c->rub, slip, f8_load(c->mt), f8_mul(push, friction)), ra, wa, ia);
        f8 vn = v8_dot(slip_of(&a, ra), n);
        kick(&a, v8_mul(n, pushed(c->push, c->peak, vn, f8_load(c->gap), f8_load(c->mn), fixed_soft, per_h)), ra, wa, ia);
        put(p, c->a, a);
    }
}

/* Speed at which each contact closes before anything is solved. */
static void note_closing(WkPhys *p) {
    for (uint32_t i = 0; i < p->pair_batch_count; i++) {
        Pairs8 *c = &p->pair_batches[i];
        Motion8 a = take(p, c->a), b = take(p, c->b);
        f8_store(c->closing, f8_neg(v8_dot(v8_sub(slip_of(&a, v8_load(c->ra)), slip_of(&b, v8_load(c->rb))), v8_load(c->n))));
    }
    for (uint32_t i = 0; i < p->fixed_batch_count; i++) {
        Fixed8 *c = &p->fixed_batches[i];
        Motion8 a = take(p, c->a);
        f8_store(c->closing, f8_neg(v8_dot(slip_of(&a, v8_load(c->ra)), v8_load(c->n))));
    }
}

/* Push that is missing for a contact to come apart as fast as it bounces. */
WK_INLINE f8 bounce_of(const float closing[8], const float bounce[8], const float peak[8], const float mn[8], f8 vn, f8 rest) {
    f8 fast = f8_load(closing), hit = f8_and(f8_lt(rest, fast), f8_lt(f8_set(0.0f), f8_load(peak)));
    f8 missing = f8_max(f8_sub(f8_mul(fast, f8_load(bounce)), vn), f8_set(0.0f));
    return f8_and(hit, f8_mul(f8_load(mn), missing));
}

static void give_back_bounces(WkPhys *p, const WkStep *step) {
    const f8 rest = f8_set(step->rest_speed);
    for (uint32_t i = 0; i < p->pair_batch_count; i++) {
        Pairs8 *c = &p->pair_batches[i];
        if (!f8_bits(f8_lt(rest, f8_load(c->closing)))) continue;
        Motion8 a = take(p, c->a), b = take(p, c->b);
        v8 n = v8_load(c->n), ra = v8_load(c->ra), rb = v8_load(c->rb);
        f8 vn = v8_dot(v8_sub(slip_of(&a, ra), slip_of(&b, rb)), n);
        v8 out = v8_mul(n, bounce_of(c->closing, c->bounce, c->peak, c->mn, vn, rest));
        kick(&a, out, ra, f8_load(c->wa), f8_load(c->ia));
        kick(&b, out, rb, f8_neg(f8_load(c->wb)), f8_neg(f8_load(c->ib)));
        put(p, c->a, a);
        put(p, c->b, b);
    }
    for (uint32_t i = 0; i < p->fixed_batch_count; i++) {
        Fixed8 *c = &p->fixed_batches[i];
        if (!f8_bits(f8_lt(rest, f8_load(c->closing)))) continue;
        Motion8 a = take(p, c->a);
        v8 n = v8_load(c->n), ra = v8_load(c->ra);
        kick(&a, v8_mul(n, bounce_of(c->closing, c->bounce, c->peak, c->mn, v8_dot(slip_of(&a, ra), n), rest)), ra, f8_load(c->wa), f8_load(c->ia));
        put(p, c->a, a);
    }
}

/* Impulses back to the lists, for the next step. */
static void keep_impulses(WkPhys *p) {
    Book *now = &p->pairs[p->turn];
    for (uint32_t i = 0; i < now->len; i++) {
        uint32_t at = p->pair_slot[i], k = at % 8;
        if (at == UINT32_MAX) continue;
        const Pairs8 *q = &p->pair_batches[at / 8];
        Kept *c = &now->list[i];
        c->push = q->push[k];
        for (int d = 0; d < 3; d++) { c->rub[d] = q->rub[d][k]; c->roll[d] = q->roll[d][k]; }
        if (q->peak[k] > 0.0f) p->touched[q->a[k]] = p->touched[q->b[k]] = 1;
    }
    now = &p->fixed[p->turn];
    for (uint32_t i = 0; i < now->len; i++) {
        uint32_t at = p->fixed_slot[i], k = at % 8;
        const Fixed8 *q = &p->fixed_batches[at / 8];
        Kept *c = &now->list[i];
        c->push = q->push[k];
        for (int d = 0; d < 3; d++) { c->rub[d] = q->rub[d][k]; c->roll[d] = q->roll[d][k]; }
        if (q->peak[k] > 0.0f) p->touched[q->a[k]] = 1;
    }
}

/* ---- Bodies ---- */

/* Places the eight spheres of a box from its center and its turn. */
static void place_corners(WkPhys *p, const WkBodies *b, uint32_t body) {
    uint32_t i = p->first[body];
    const float *q = p->quat + 4 * body, *at = p->place + 8 * body, *arm = b->arm + 3 * i;
    float x = q[0], y = q[1], z = q[2], w = q[3];
    float side[3][3] = {
        {(1.0f - 2.0f * (y * y + z * z)) * arm[0], 2.0f * (x * y + w * z) * arm[0], 2.0f * (x * z - w * y) * arm[0]},
        {2.0f * (x * y - w * z) * arm[1], (1.0f - 2.0f * (x * x + z * z)) * arm[1], 2.0f * (y * z + w * x) * arm[1]},
        {2.0f * (x * z + w * y) * arm[2], 2.0f * (y * z - w * x) * arm[2], (1.0f - 2.0f * (x * x + y * y)) * arm[2]},
    };
    for (uint32_t c = 0; c < 8; c++) {
        float *s = p->ball + 8 * (i + c);
        for (int d = 0; d < 3; d++) {
            s[4 + d] = (c & 1 ? side[0][d] : -side[0][d]) + (c & 2 ? side[1][d] : -side[1][d]) + (c & 4 ? side[2][d] : -side[2][d]);
            s[d] = at[d] + s[4 + d];
        }
    }
}

/* Turn whose axes are x, y and x cross y. */
static void quat_of(const float x[3], const float y[3], float q[4]) {
    float z[3] = {x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]};
    float trace = x[0] + y[1] + z[2];
    if (trace > 0.0f) {
        float s = sqrtf(trace + 1.0f) * 2.0f;
        q[3] = 0.25f * s; q[0] = (y[2] - z[1]) / s; q[1] = (z[0] - x[2]) / s; q[2] = (x[1] - y[0]) / s;
    } else if (x[0] > y[1] && x[0] > z[2]) {
        float s = sqrtf(1.0f + x[0] - y[1] - z[2]) * 2.0f;
        q[3] = (y[2] - z[1]) / s; q[0] = 0.25f * s; q[1] = (y[0] + x[1]) / s; q[2] = (z[0] + x[2]) / s;
    } else if (y[1] > z[2]) {
        float s = sqrtf(1.0f + y[1] - x[0] - z[2]) * 2.0f;
        q[3] = (z[0] - x[2]) / s; q[0] = (y[0] + x[1]) / s; q[1] = 0.25f * s; q[2] = (z[1] + y[2]) / s;
    } else {
        float s = sqrtf(1.0f + z[2] - x[0] - y[1]) * 2.0f;
        q[3] = (x[1] - y[0]) / s; q[0] = (z[0] + x[2]) / s; q[1] = (z[1] + y[2]) / s; q[2] = 0.25f * s;
    }
}

static float unit(float v[3], int axis) {
    float len = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    for (int d = 0; d < 3; d++) v[d] = len > 1e-9f ? v[d] / len : (d == axis ? 1.0f : 0.0f);
    return len;
}

/* A box comes as eight points with their speeds: whatever pushed them, it leaves as a rigid body. */
static void load_box(WkPhys *p, const WkBodies *b, uint32_t body) {
    uint32_t i = p->first[body];
    float *at = p->place + 8 * body, *m = p->motion + 8 * body, x[3] = {0}, y[3] = {0};
    for (uint32_t c = 0; c < 8; c++) {
        const float *s = b->pos + 3 * (i + c), *v = b->vel + 3 * (i + c);
        for (int d = 0; d < 3; d++) {
            at[d] += s[d] * 0.125f;
            m[d] += v[d] * 0.125f;
            x[d] += c & 1 ? s[d] : -s[d];
            y[d] += c & 2 ? s[d] : -s[d];
        }
    }
    unit(x, 0);
    float along = x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    for (int d = 0; d < 3; d++) y[d] -= along * x[d];
    unit(y, 1);
    quat_of(x, y, p->quat + 4 * body);
    place_corners(p, b, body);
    float l[3] = {0};
    for (uint32_t j = i; j < i + 8; j++) {
        const float *a = p->ball + 8 * j + 4, *v = b->vel + 3 * j;
        l[0] += a[1] * v[2] - a[2] * v[1];
        l[1] += a[2] * v[0] - a[0] * v[2];
        l[2] += a[0] * v[1] - a[1] * v[0];
    }
    /* Exact along each axis of the box. With the average of the three, a flat or long one would turn faster after
     * every step, until it flew away. */
    const float *arm = b->arm + 3 * i, z[3] = {x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]};
    const float *axes[3] = {x, y, z};
    for (int k = 0; k < 3; k++) {
        const float *e = axes[k], u = arm[(k + 1) % 3], v = arm[(k + 2) % 3];
        float turn = (e[0] * l[0] + e[1] * l[1] + e[2] * l[2]) / wk_max(8.0f * (u * u + v * v), 1e-9f);
        for (int d = 0; d < 3; d++) m[3 + d] += e[d] * turn;
    }
}

static void load(WkPhys *p, const WkStep *step, const WkBodies *b) {
    uint32_t n = b->count, bodies = 0;
    for (uint32_t i = 0; i < n;) {
        uint32_t body = bodies++, parts = b->arm[3 * i] > 0.0f ? 8 : 1;
        float *m = p->motion + 8 * body, *at = p->place + 8 * body;
        p->first[body] = i;
        p->parts[body] = parts;
        p->body_asleep[body] = b->asleep[i];
        p->touched[body] = p->loose[body] = 0;
        memset(m, 0, 32);
        memset(at, 0, 32);
        for (uint32_t j = i; j < i + parts; j++) {
            p->body_of[j] = body;
            float *s = p->ball + 8 * j;
            memset(s, 0, 32);
            s[3] = b->radius[j];
        }
        if (parts == 1) {
            float *s = p->ball + 8 * i, *q = p->quat + 4 * body;
            for (int d = 0; d < 3; d++) {
                s[d] = at[d] = b->pos[3 * i + d];
                m[d] = b->vel[3 * i + d];
                m[3 + d] = b->omega[3 * i + d];
                /* Of a ball, this is what it turns during the step. */
                q[d] = 0.0f;
            }
        } else {
            load_box(p, b, body);
        }
        set_weight(p, b, body);
        for (uint32_t j = i; j < i + parts; j++) set_reach(p, step, j);
        i += parts;
    }
    p->bodies = bodies;
    /* The body and the sphere of the empty lanes */
    memset(p->motion + 8 * p->capacity, 0, 32);
    memset(p->ball + 8 * p->capacity, 0, 32);
}

/* Weight, wells and air, or water. */
static void pull(WkPhys *p, const WkStep *step, const WkBodies *b, float h) {
    float drag = wk_max(1.0f - step->air_drag * h, 0.0f);
    for (uint32_t body = 0; body < p->bodies; body++) {
        if (p->body_asleep[body]) continue;
        float *m = p->motion + 8 * body, *at = p->place + 8 * body;
        int inside = 0;
        for (uint32_t k = 0; k < step->well_count; k++) {
            const WkWell *w = &step->wells[k];
            float to[3] = {w->at[0] - at[0], w->at[1] - at[1], w->at[2] - at[2]};
            float d = sqrtf(to[0] * to[0] + to[1] * to[1] + to[2] * to[2]);
            if (w->reach > 0.0f && d >= w->reach) continue;
            inside = 1;
            float fade = w->reach > 0.0f ? (1.0f - d / w->reach) : 1.0f;
            float force = w->strength * fade / (d + 0.25f) * h / wk_max(d, 1e-4f);
            for (int c = 0; c < 3; c++) m[c] += to[c] * force;
        }
        p->loose[body] = (uint8_t)inside;
        if (inside || step->water) continue;
        m[1] -= step->gravity * h;
        for (int c = 0; c < 3; c++) m[c] *= drag;
        if (p->parts[body] != 1) for (int c = 3; c < 6; c++) m[c] *= drag;
    }
    if (step->water) swim(p, step, b, h, drag);
}

static void move(WkPhys *p, const WkBodies *b, float h) {
    for (uint32_t body = 0; body < p->bodies; body++) {
        if (p->body_asleep[body]) continue;
        const float *m = p->motion + 8 * body;
        float *at = p->place + 8 * body, *q = p->quat + 4 * body;
        for (int d = 0; d < 3; d++) at[d] += m[d] * h;
        if (p->parts[body] == 1) {
            float *s = p->ball + 8 * p->first[body];
            for (int d = 0; d < 3; d++) { s[d] = at[d]; q[d] += m[3 + d] * h; }
            continue;
        }
        float x = m[3] * h * 0.5f, y = m[4] * h * 0.5f, z = m[5] * h * 0.5f;
        float r[4] = {
            q[0] + x * q[3] + y * q[2] - z * q[1], q[1] + y * q[3] + z * q[0] - x * q[2],
            q[2] + z * q[3] + x * q[1] - y * q[0], q[3] - x * q[0] - y * q[1] - z * q[2],
        };
        float per = 1.0f / sqrtf(r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3]);
        for (int d = 0; d < 4; d++) q[d] = r[d] * per;
        place_corners(p, b, body);
    }
}

static void store(WkPhys *p, WkBodies *b) {
    for (uint32_t body = 0; body < p->bodies; body++) {
        if (p->body_asleep[body]) continue;
        uint32_t i = p->first[body];
        const float *m = p->motion + 8 * body;
        for (uint32_t j = i; j < i + p->parts[body]; j++) {
            memcpy(b->pos + 3 * j, p->ball + 8 * j, 12);
            sphere_speed2(p, j, b->vel + 3 * j);
        }
        if (p->parts[body] != 1) continue;
        memcpy(b->omega + 3 * i, m + 3, 12);
        const float *t = p->quat + 4 * body;
        float angle = sqrtf(t[0] * t[0] + t[1] * t[1] + t[2] * t[2]);
        if (angle < 1e-9f) continue;
        /* The first terms of sine and cosine are enough for less than half a radian. */
        float s = angle < 0.5f ? 0.5f - angle * angle / 48.0f : sinf(angle * 0.5f) / angle;
        float w = angle < 0.5f ? 1.0f - angle * angle / 8.0f : cosf(angle * 0.5f), x = t[0] * s, y = t[1] * s, z = t[2] * s;
        float *q = b->rot + 4 * i;
        float r[4] = {
            w * q[0] + x * q[3] + y * q[2] - z * q[1], w * q[1] + y * q[3] + z * q[0] - x * q[2],
            w * q[2] + z * q[3] + x * q[1] - y * q[0], w * q[3] - x * q[0] - y * q[1] - z * q[2],
        };
        float per = 1.0f / sqrtf(r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3]);
        for (int d = 0; d < 4; d++) q[d] = r[d] * per;
    }
}

/* A body rests as a whole: something holds it and all of it has been slow for a while. */
static void fall_asleep(WkPhys *p, const WkStep *step, WkBodies *b, int calm) {
    for (uint32_t body = 0; body < p->bodies; body++) {
        if (p->body_asleep[body]) continue;
        uint32_t i = p->first[body], end = i + p->parts[body];
        int floats = 0;
        float fastest = 0.0f;
        for (uint32_t j = i; j < end; j++) {
            const float *v = b->vel + 3 * j;
            floats |= step->water && b->sunk[j] > 0.0f && b->sunk[j] < 1.0f;
            fastest = wk_max(fastest, v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
        }
        float limit = floats ? FLOAT_SPEED : step->sleep_speed, time = floats ? FLOAT_TIME : SLEEP_TIME;
        int held = floats ? calm : p->touched[body];
        b->slow_for[i] = held && fastest < limit * limit ? b->slow_for[i] + step->dt : 0.0f;
        if (b->slow_for[i] < time) continue;
        for (uint32_t j = i; j < end; j++) {
            b->asleep[j] = 1;
            memset(b->vel + 3 * j, 0, 12);
            memset(b->omega + 3 * j, 0, 12);
            memcpy(b->anchor + 3 * j, b->pos + 3 * j, 12);
        }
    }
}

/* What sleeps wakes when the waves reach it or the flow can drag it. */
static void wet_the_bodies(WkPhys *p, const WkStep *step, WkBodies *b, int calm) {
    const WkWater *w = step->water;
    look_at_the_water(p, w, b->count);
    for (uint32_t body = 0; body < p->bodies; body++) {
        uint32_t i = p->first[body], n = p->parts[body];
        float sum = 0.0f;
        int rises = 0;
        for (uint32_t j = i; j < i + n; j++) {
            float sunk = b->sunk[j] = share_under(p, j, n == 1, p->ball[8 * j + 1]);
            sum += sunk;
            if (calm || !p->body_asleep[body] || sunk <= 0.0f) continue;
            float r = b->radius[j], fx = p->flow[0][j], fy = p->flow[1][j], fz = p->flow[2][j];
            float weight = (1.0f / b->inv_mass[j] - w->density * b->volume[j]) * step->gravity;
            float force = 0.5f * w->density * (n == 1 ? 0.47f * 3.14159265f : 2.1f) * r * r * (fx * fx + fy * fy + fz * fz);
            rises |= sunk < 1.0f || force > step->friction * 0.5f * weight;
        }
        for (uint32_t j = i; j < i + n; j++) p->whole[j] = sum / (float)n;
        if (rises) wake(p, b, body);
    }
}

void WK_FN(wk_step)(WkPhys *p, const WkStep *step, WkBodies *b) {
    if (!p->known) {
        for (int k = 0; k < 2; k++) {
            p->pairs[k].len = p->fixed[k].len = 0;
            memset(p->pairs[k].count, 0, p->capacity * sizeof(uint32_t));
            memset(p->fixed[k].count, 0, p->capacity * sizeof(uint32_t));
        }
        p->known = 1;
    }
    uint32_t substeps = step->substeps ? step->substeps : 1;
    float h = step->dt / (float)substeps;
    int calm = step->water && water_is_calm(step->water);
    p->turn ^= 1;
    p->queued = 0;
    load(p, step, b);
    if (step->water) wet_the_bodies(p, step, b, calm);
    if (step->walker) {
        for (uint32_t i = 0; i < b->count; i++) {
            if (p->body_asleep[p->body_of[i]] && walker_reaches(step, p->ball + 8 * i)) wake(p, b, p->body_of[i]);
        }
    }
    build_grid(p, b->count);
    find_pairs(p, step, b);
    fill_pairs(p, step, b);
    find_fixed(p, step, b->count);
    fill_fixed(p, step, b);
    measure(p, step);
    note_closing(p);
    float hertz = WK_HERTZ / h;
    Soft pair = softness(hertz, WK_DAMPING, h), fixed = softness(hertz * 2.0f, WK_DAMPING, h);
    for (uint32_t k = 0; k < substeps; k++) {
        pull(p, step, b, h);
        start_from_kept(p);
        solve(p, step, &pair, &fixed, h);
        move(p, b, h);
        measure(p, step);
        solve(p, step, NULL, NULL, h);
    }
    give_back_bounces(p, step);
    keep_impulses(p);
    store(p, b);
    if (step->sleep) fall_asleep(p, step, b, calm);
}
