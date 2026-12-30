/* What never moves: ground, walls, boxes (through their tree) and somebody on foot. */

/* Height of the ground and its slope along x and z. */
WK_INLINE float ground_at(const WkPhys *p, float x, float z, float slope[2]) {
    float last = (float)(p->side - 1);
    float u = wk_min(wk_max((x + p->extent) * p->per_meter, 0.0f), last), v = wk_min(wk_max((z + p->extent) * p->per_meter, 0.0f), last);
    uint32_t i = (uint32_t)u, j = (uint32_t)v;
    i = i < p->side - 2 ? i : p->side - 2;
    j = j < p->side - 2 ? j : p->side - 2;
    float s = u - (float)i, t = v - (float)j;
    const float *h = p->heights + (size_t)j * p->side + i;
    float a = h[0], b = h[1], c = h[p->side], d = h[p->side + 1];
    slope[0] = (b - a + (a - b - c + d) * t) * p->per_meter;
    slope[1] = (c - a + (a - b - c + d) * s) * p->per_meter;
    return a + (b - a) * s + (c - a) * t + (a - b - c + d) * s * t;
}

static void touch(WkPhys *p, uint32_t s, uint32_t kind, uint32_t which) {
    Book *now = &p->fixed[p->turn], *old = &p->fixed[p->turn ^ 1];
    uint32_t body = p->body_of[s], slot = p->slots[kind][body];
    if (slot == FIXED_SLOTS || now->len == p->max_fixed) return;
    p->slots[kind][body]++;
    uint32_t key = kind << 28 | which;
    p->color[now->len] = (uint16_t)(kind * FIXED_SLOTS + slot);
    Kept *c = &now->list[now->len++];
    memset(c, 0, sizeof *c);
    for (uint32_t k = old->first[s], end = k + old->count[s]; k < end; k++) if (old->list[k].b == key) *c = old->list[k];
    c->a = s;
    c->b = key;
}

static void touch_boxes(WkPhys *p, uint32_t s, const float at[3], float reach) {
    if (!p->box_count) return;
    int32_t stack[64];
    int top = 0;
    stack[top++] = 0;
    while (top) {
        const Node4 *node = &p->nodes[stack[--top]];
        float d2[4];
        /* Four boxes at once: plain loops that every compiler turns into vectors */
        for (int k = 0; k < 4; k++) d2[k] = 0.0f;
        for (int c = 0; c < 3; c++) {
            for (int k = 0; k < 4; k++) {
                float under = node->lo[c][k] - at[c], over = at[c] - node->hi[c][k];
                float out = under > over ? under : over;
                out = out > 0.0f ? out : 0.0f;
                d2[k] += out * out;
            }
        }
        for (int k = 0; k < 4; k++) {
            if (node->child[k] == EMPTY || d2[k] >= reach * reach) continue;
            if (node->child[k] < 0) touch(p, s, FIXED_BOX, (uint32_t)~node->child[k]);
            else if (top < 64) stack[top++] = node->child[k];
        }
    }
}

static void find_fixed(WkPhys *p, const WkStep *step, uint32_t n) {
    Book *now = &p->fixed[p->turn];
    memset(now->count, 0, p->capacity * sizeof(uint32_t));
    now->len = 0;
    for (int k = 0; k < FIXED_KINDS; k++) memset(p->slots[k], 0, p->bodies);
    for (uint32_t s = 0; s < n; s++) {
        now->first[s] = now->len;
        if (p->body_asleep[p->body_of[s]]) continue;
        const float *at = p->ball + 8 * s;
        /* Also what gravity may add in a step */
        float r = at[3], reach = r + p->reach[s] + PAIR_MARGIN, slope[2];
        /* Nothing slopes more than 60 degrees: twice as high no ground can touch it. */
        if (at[1] - ground_at(p, at[0], at[2], slope) < 2.0f * reach) touch(p, s, FIXED_GROUND, 0);
        touch_boxes(p, s, at, reach);
        if (at[0] + step->half < reach) touch(p, s, FIXED_WALL, 0);
        if (step->half - at[0] < reach) touch(p, s, FIXED_WALL, 1);
        if (at[2] + step->half < reach) touch(p, s, FIXED_WALL, 2);
        if (step->half - at[2] < reach) touch(p, s, FIXED_WALL, 3);
        if (step->walker) {
            float x = at[0] - step->feet[0], z = at[2] - step->feet[2], far = reach + step->walker_radius;
            if (x * x + z * z < far * far && at[1] > step->feet[1] - far && at[1] < step->feet[1] + 1.8f + far) touch(p, s, FIXED_WALKER, 0);
        }
        now->count[s] = now->len - now->first[s];
    }
}

/* Whether somebody on foot pushes a sphere. */
static int walker_reaches(const WkStep *step, const float *s) {
    float x = s[0] - step->feet[0], z = s[2] - step->feet[2], r = step->walker_radius;
    float y = s[1] - wk_min(wk_max(s[1], step->feet[1] + r), step->feet[1] + 1.8f - r);
    float far = s[3] + r;
    return x * x + y * y + z * z < far * far;
}

/* Distance and direction from the surface to each of eight spheres. */
static void measure_fixed(const WkPhys *p, const WkStep *step, const Fixed8 *c, v8 at, f8 r, v8 *n, f8 *gap) {
    const f8 zero = f8_set(0.0f), one = f8_set(1.0f);
    if (c->kind == FIXED_GROUND) {
        /* `ground_at`, eight at a time */
        f8 per_meter = f8_set(p->per_meter), extent = f8_set(p->extent), last = f8_set((float)(p->side - 1)), corner = f8_set((float)(p->side - 2));
        f8 u = f8_clamp(f8_mul(f8_add(at.x, extent), per_meter), zero, last), v = f8_clamp(f8_mul(f8_add(at.z, extent), per_meter), zero, last);
        f8 i = f8_min(f8_floor(u), corner), j = f8_min(f8_floor(v), corner), s = f8_sub(u, i), t = f8_sub(v, j);
        f8 cell = f8_mad(j, f8_set((float)p->side), i);
        f8 h00 = f8_look(p->heights, cell), h10 = f8_look(p->heights + 1, cell);
        f8 h01 = f8_look(p->heights + p->side, cell), h11 = f8_look(p->heights + p->side + 1, cell);
        f8 a = f8_sub(h10, h00), b = f8_sub(h01, h00), c4 = f8_sub(f8_sub(h11, h10), b);
        f8 sx = f8_mul(f8_mad(c4, t, a), per_meter), sz = f8_mul(f8_mad(c4, s, b), per_meter);
        f8 ground = f8_mad(f8_mul(c4, s), t, f8_mad(b, t, f8_mad(a, s, h00)));
        f8 per = f8_div(one, f8_sqrt(f8_mad(sx, sx, f8_mad(sz, sz, one))));
        *n = v8_of(f8_neg(f8_mul(sx, per)), per, f8_neg(f8_mul(sz, per)));
        *gap = f8_sub(f8_mul(f8_sub(at.y, ground), per), r);
        return;
    }
    if (c->kind == FIXED_WALL) {
        *n = v8_of(f8_load(c->shape[0]), f8_load(c->shape[1]), f8_load(c->shape[2]));
        *gap = f8_sub(f8_sub(v8_dot(at, *n), f8_load(c->shape[3])), r);
        return;
    }
    if (c->kind == FIXED_WALKER) {
        f8 low = f8_set(step->feet[1] + step->walker_radius), high = f8_set(step->feet[1] + 1.8f - step->walker_radius);
        v8 to = v8_sub(at, v8_of(f8_set(step->feet[0]), f8_clamp(at.y, low, high), f8_set(step->feet[2])));
        f8 d = f8_sqrt(v8_dot(to, to)), per = f8_div(one, f8_max(d, f8_set(1e-5f)));
        *n = v8_mul(to, per);
        n->x = f8_pick(f8_lt(d, f8_set(1e-5f)), one, n->x);
        *gap = f8_sub(d, f8_add(r, f8_set(step->walker_radius)));
        return;
    }
    v8 lo = v8_of(f8_load(c->shape[0]), f8_load(c->shape[1]), f8_load(c->shape[2]));
    v8 hi = v8_of(f8_load(c->shape[3]), f8_load(c->shape[4]), f8_load(c->shape[5]));
    v8 to = v8_sub(at, v8_of(f8_clamp(at.x, lo.x, hi.x), f8_clamp(at.y, lo.y, hi.y), f8_clamp(at.z, lo.z, hi.z)));
    f8 d = f8_sqrt(v8_dot(to, to)), outside = f8_lt(f8_set(1e-5f), d);
    v8 out = v8_mul(to, f8_div(one, f8_max(d, f8_set(1e-5f))));
    /* Center inside: out through the closest face, never down. */
    f8 best = f8_sub(hi.y, at.y);
    v8 face = v8_of(zero, one, zero);
    f8 sides[4] = {f8_sub(hi.x, at.x), f8_sub(at.x, lo.x), f8_sub(hi.z, at.z), f8_sub(at.z, lo.z)};
    for (int k = 0; k < 4; k++) {
        f8 closer = f8_lt(sides[k], best), sign = f8_set(k & 1 ? -1.0f : 1.0f);
        best = f8_pick(closer, sides[k], best);
        face.x = f8_pick(closer, k < 2 ? sign : zero, face.x);
        face.y = f8_pick(closer, zero, face.y);
        face.z = f8_pick(closer, k < 2 ? zero : sign, face.z);
    }
    *n = v8_of(f8_pick(outside, out.x, face.x), f8_pick(outside, out.y, face.y), f8_pick(outside, out.z, face.z));
    *gap = f8_sub(f8_pick(outside, d, f8_neg(best)), r);
}
