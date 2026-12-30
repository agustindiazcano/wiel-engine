/* Water of WATER LAB, eight points at a time: the formulas of `wiel_engine::sea` and of
 * `lab/water.rs`. A test compares them. */

#define WHIRL_REACH 5.0f

typedef struct { f8 surface; v8 up, flow; } Wet8;

WK_INLINE f8 whirl_fade(const WkWhirlpool *w, f8 r) {
    f8 s = f8_mul(r, f8_set(1.0f / w->radius));
    return f8_sub(f8_set(1.0f), f8_smoothstep(f8_set(WHIRL_REACH * 0.5f), f8_set(WHIRL_REACH), s));
}

WK_CALL f8 whirl_height(const WkWhirlpool *w, f8 x, f8 z) {
    const f8 one = f8_set(1.0f);
    x = f8_sub(x, f8_set(w->x));
    z = f8_sub(z, f8_set(w->z));
    f8 r = f8_sqrt(f8_mad(x, x, f8_mul(z, z)));
    f8 s = f8_mul(r, f8_set(1.0f / wk_max(w->radius, 0.01f)));
    /* sin(3 angle + b) without the angle */
    f8 per = f8_div(one, f8_max(r, f8_set(1e-6f)));
    f8 c1 = f8_mul(x, per), s1 = f8_mul(z, per);
    f8 c3 = f8_mul(c1, f8_mad(f8_set(4.0f), f8_mul(c1, c1), f8_set(-3.0f)));
    f8 s3 = f8_mul(s1, f8_nmad(f8_set(4.0f), f8_mul(s1, s1), f8_set(3.0f)));
    f8 sb, cb;
    f8_sincos(f8_sub(f8_mul(f8_set(3.77f), s), f8_set(w->turn)), &sb, &cb);
    f8 arms = f8_mul(f8_mul(f8_set(0.06f), f8_mad(s3, cb, f8_mul(c3, sb))), f8_smoothstep(f8_set(0.15f), one, s));
    f8 flat = f8_set(1.0f + w->saturation);
    f8 bowl = f8_div(flat, f8_add(flat, f8_pow(f8_max(s, f8_set(1e-6f)), f8_set(1.65f))));
    f8 h = f8_mul(f8_mul(f8_set(w->depth), f8_sub(arms, bowl)), whirl_fade(w, r));
    return f8_and(f8_lt(s, f8_set(WHIRL_REACH)), h);
}

/* Speed that keeps the slope of the funnel. */
static float whirl_speed(const WkWater *w, const WkWhirlpool *p) {
    return sqrtf(wk_max(w->gravity * p->depth * 1.65f / 4.0f, 0.0f));
}

WK_CALL v8 whirl_flow(const WkWater *w, const WkWhirlpool *p, f8 x, f8 z) {
    const f8 one = f8_set(1.0f), zero = f8_set(0.0f);
    x = f8_sub(x, f8_set(p->x));
    z = f8_sub(z, f8_set(p->z));
    f8 r = f8_sqrt(f8_mad(x, x, f8_mul(z, z)));
    f8 fade = whirl_fade(p, r);
    if (!w->standard) {
        /* `28 s / sqrt(r)` around and, by the pitch of a golden spiral, inwards */
        f8 rn = f8_mul(r, f8_set(14.5f / p->radius));
        f8 around = f8_mul(f8_div(f8_set(28.0f * p->depth * (1.25f / 20.0f)), f8_sqrt(f8_sqrt(f8_mad(rn, rn, f8_set(32.0f))))), fade);
        f8 inward = f8_mul(around, f8_set(2.0f * 0.481211825f / 3.14159265f * 1.35f));
        f8 per = f8_div(one, f8_add(r, f8_set(0.001f)));
        f8 ox = f8_mul(x, per), oz = f8_mul(z, per);
        return v8_of(f8_neg(f8_mad(oz, around, f8_mul(ox, inward))), zero, f8_nmad(oz, inward, f8_mul(ox, around)));
    }
    f8 s = f8_mul(r, f8_set(1.0f / p->radius));
    f8 per = f8_div(one, f8_max(r, f8_set(1e-3f)));
    f8 ox = f8_mul(x, per), oz = f8_mul(z, per);
    f8 fast = f8_set(whirl_speed(w, p));
    f8 v = f8_mul(f8_mul(fast, fade), f8_min(f8_mul(s, f8_set(3.0f)), one));
    v = f8_div(v, f8_sqrt(f8_sqrt(f8_mad(s, s, f8_set(0.15f)))));
    f8 inward = f8_mul(v, f8_set(0.41f));
    f8 sink = f8_mul(f8_mul(fast, f8_set(0.6f)), f8_max(f8_sub(one, s), zero));
    f8 near = f8_lt(s, f8_set(WHIRL_REACH));
    return v8_of(f8_and(near, f8_neg(f8_mad(oz, v, f8_mul(ox, inward)))), f8_and(near, f8_neg(sink)), f8_and(near, f8_nmad(oz, inward, f8_mul(ox, v))));
}

WK_CALL Wet8 water_at(const WkWater *w, f8 x, f8 y, f8 z) {
    const f8 zero = f8_set(0.0f), one = f8_set(1.0f);
    f8 h = zero, dx = zero, dz = zero;
    f8 sines[WK_WAVES], cosines[WK_WAVES];
    int plain = w->hooke == 0.0f && w->silk == 0.0f;
    for (int i = 0; i < WK_WAVES; i++) {
        if (w->height[i] == 0.0f) continue;
        f8 nx = f8_set(w->number_x[i]), nz = f8_set(w->number_z[i]), top = f8_set(w->height[i]);
        f8 s, c;
        f8_sincos(f8_sub(f8_mad(nx, x, f8_mul(nz, z)), f8_set(w->phase[i])), &s, &c);
        sines[i] = s;
        cosines[i] = c;
        if (!plain) {
            /* The author's crests: (1 - |sin|)^pressure, and a second harmonic in the troughs */
            f8 s2 = f8_mul(f8_mul(f8_set(2.0f), s), c), c2 = f8_nmad(f8_mul(f8_set(2.0f), s), s, one);
            f8 u = f8_max(f8_sub(one, f8_abs(s)), f8_set(1e-4f));
            f8 raised = f8_pow(u, f8_set(w->pressure[i]));
            f8 smooth = f8_mad(f8_set(w->silk * 0.8f), c2, s);
            f8 sharp = f8_mul(f8_sub(raised, f8_set(0.45f)), f8_set(2.15f));
            f8 d_smooth = f8_nmad(f8_set(w->silk * 1.6f), s2, c);
            f8 side = f8_pick(f8_lt(s, zero), f8_set(-1.0f), one);
            f8 d_sharp = f8_mul(f8_mul(f8_mul(f8_set(-2.15f * w->pressure[i]), f8_div(raised, u)), side), c);
            f8 hooke = f8_set(w->hooke);
            s = f8_mad(f8_sub(sharp, smooth), hooke, smooth);
            c = f8_mad(f8_sub(d_sharp, d_smooth), hooke, d_smooth);
        }
        h = f8_mad(s, top, h);
        dx = f8_mad(f8_mul(c, nx), top, dx);
        dz = f8_mad(f8_mul(c, nz), top, dz);
    }
    v8 flow = v8_of(f8_set(w->current[0]), zero, f8_set(w->current[1]));
    for (int i = 0; i < WK_WHIRLPOOLS; i++) {
        const WkWhirlpool *p = &w->whirlpools[i];
        if (p->depth == 0.0f) continue;
        f8 qx = f8_sub(x, f8_set(p->x)), qz = f8_sub(z, f8_set(p->z)), far = f8_set(p->radius * WHIRL_REACH);
        f8 near = f8_lt(f8_mad(qx, qx, f8_mul(qz, qz)), f8_mul(far, far));
        if (!f8_bits(near)) continue;
        const f8 e = f8_set(0.1f), per = f8_set(10.0f);
        f8 deep = whirl_height(p, x, z);
        h = f8_add(h, f8_and(near, deep));
        dx = f8_add(dx, f8_and(near, f8_mul(f8_sub(whirl_height(p, f8_add(x, e), z), deep), per)));
        dz = f8_add(dz, f8_and(near, f8_mul(f8_sub(whirl_height(p, x, f8_add(z, e)), deep), per)));
        if (p->depth > 0.0f) flow = v8_add(flow, whirl_flow(w, p, x, z));
    }
    if (w->standard) {
        /* Under a wave the water goes round in circles that shrink with the depth. */
        f8 deep = f8_min(f8_sub(y, h), zero);
        for (int i = 0; i < WK_WAVES; i++) {
            if (w->height[i] <= 0.001f) continue;
            float k = sqrtf(w->number_x[i] * w->number_x[i] + w->number_z[i] * w->number_z[i]);
            f8 v = f8_mul(f8_set(w->height[i] * w->speed[i]), f8_exp(f8_mul(f8_set(k), deep)));
            f8 ahead = f8_mul(sines[i], v);
            flow.x = f8_mad(f8_set(w->number_x[i] / k), ahead, flow.x);
            flow.y = f8_nmad(cosines[i], v, flow.y);
            flow.z = f8_mad(f8_set(w->number_z[i] / k), ahead, flow.z);
        }
    }
    Wet8 out;
    f8 per = f8_div(one, f8_sqrt(f8_mad(dx, dx, f8_mad(dz, dz, one))));
    out.surface = h;
    out.up = v8_of(f8_neg(f8_mul(dx, per)), per, f8_neg(f8_mul(dz, per)));
    out.flow = flow;
    return out;
}

void WK_FN(wk_water)(const WkWater *w, uint32_t count, const float *pos, float *out) {
    for (uint32_t from = 0; from < count; from += 8) {
        float p[3][8] = {{0}}, r[7][8];
        uint32_t n = count - from < 8 ? count - from : 8;
        for (uint32_t k = 0; k < n; k++) for (int c = 0; c < 3; c++) p[c][k] = pos[3 * (from + k) + c];
        Wet8 wet = water_at(w, f8_load(p[0]), f8_load(p[1]), f8_load(p[2]));
        f8_store(r[0], wet.surface);
        v8_store(r + 1, wet.up);
        v8_store(r + 4, wet.flow);
        for (uint32_t k = 0; k < n; k++) for (int c = 0; c < 7; c++) out[7 * (from + k) + c] = r[c][k];
    }
}

/* Nothing moves the water: what floats may rest. */
static int water_is_calm(const WkWater *w) {
    float top = 0.0f;
    for (int i = 0; i < WK_WAVES; i++) top += fabsf(w->height[i]);
    for (int i = 0; i < WK_WHIRLPOOLS; i++) top += fabsf(w->whirlpools[i].depth);
    return top < 0.004f && w->current[0] * w->current[0] + w->current[1] * w->current[1] < 1e-4f;
}

/* Looks the water up around every sphere, once per step. */
static void look_at_the_water(WkPhys *p, const WkWater *w, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) for (int c = 0; c < 3; c++) p->tmp[c][i] = p->ball[8 * i + c];
    for (uint32_t i = 0; i < n; i += 8) {
        Wet8 wet = water_at(w, f8_load(p->tmp[0] + i), f8_load(p->tmp[1] + i), f8_load(p->tmp[2] + i));
        /* The arrays have room for the last, incomplete eight. */
        f8_store(p->surface + i, wet.surface);
        f8_store(p->up[0] + i, wet.up.x); f8_store(p->up[1] + i, wet.up.y); f8_store(p->up[2] + i, wet.up.z);
        f8_store(p->flow[0] + i, wet.flow.x); f8_store(p->flow[1] + i, wet.flow.y); f8_store(p->flow[2] + i, wet.flow.z);
    }
}

/* Share under water of a sphere, or of an eighth of a box, with its center at `y`. */
static float share_under(const WkPhys *p, uint32_t i, int is_ball, float y) {
    float r = p->ball[8 * i + 3];
    float d = wk_min(wk_max(p->surface[i] - y + r, 0.0f), 2.0f * r);
    return is_ball ? d * d * (3.0f * r - d) / (4.0f * r * r * r) : d / (2.0f * r);
}

/* Weight, Archimedes' push and the drag of the water on every sphere; a box adds up its eight.
 * The same formulas as `Solver::swim`. */
static void swim(WkPhys *p, const WkStep *step, const WkBodies *b, float h, float drag) {
    const WkWater *w = step->water;
    const f8 zero = f8_set(0.0f), one = f8_set(1.0f), g = f8_set(step->gravity), hh = f8_set(h), density = f8_set(w->density);
    uint32_t n = b->count;
    float **t = p->tmp;
    for (uint32_t i = 0; i < n; i++) {
        uint32_t body = p->body_of[i];
        const float *m = p->motion + 8 * body, *s = p->ball + 8 * i;
        t[0][i] = m[0] + m[4] * s[6] - m[5] * s[5];
        t[1][i] = m[1] + m[5] * s[4] - m[3] * s[6];
        t[2][i] = m[2] + m[3] * s[5] - m[4] * s[4];
        t[3][i] = s[1];
        t[4][i] = p->parts[body] == 1 ? 1.0f : 0.0f;
        t[5][i] = s[3];
    }
    for (uint32_t i = 0; i < n; i += 8) {
        float vol[8] = {0}, inv[8] = {0};
        uint32_t lanes = n - i < 8 ? n - i : 8;
        memcpy(vol, b->volume + i, lanes * 4);
        memcpy(inv, b->inv_mass + i, lanes * 4);
        f8 volume = f8_load(vol), mass = f8_div(one, f8_max(f8_load(inv), f8_set(1e-9f)));
        f8 r = f8_max(f8_load(t[5] + i), f8_set(1e-6f)), is_ball = f8_lt(zero, f8_load(t[4] + i));
        f8 two_r = f8_add(r, r), r2 = f8_mul(r, r);
        f8 d = f8_clamp(f8_add(f8_sub(f8_load(p->surface + i), f8_load(t[3] + i)), r), zero, two_r);
        f8 cap = f8_div(f8_mul(f8_mul(d, d), f8_sub(f8_mul(f8_set(3.0f), r), d)), f8_mul(f8_set(4.0f), f8_mul(r2, r)));
        f8 sunk = f8_pick(is_ball, cap, f8_div(d, two_r));
        f8 face = f8_mul(r2, f8_pick(is_ball, f8_set(0.47f * 3.14159265f), f8_set(2.1f)));
        f8 full = f8_mul(density, volume), displaced = f8_mul(full, sunk);
        f8 moved = f8_mad(f8_mul(f8_set(0.5f), full), f8_load(p->whole + i), mass);
        f8 push = f8_div(f8_mul(g, hh), moved);
        v8 up = v8_of(f8_load(p->up[0] + i), f8_load(p->up[1] + i), f8_load(p->up[2] + i));
        v8 flow = v8_of(f8_load(p->flow[0] + i), f8_load(p->flow[1] + i), f8_load(p->flow[2] + i));
        v8 v = v8_of(f8_load(t[0] + i), f8_load(t[1] + i), f8_load(t[2] + i));
        v = v8_mad(up, f8_mul(displaced, push), v);
        v.y = f8_nmad(mass, push, v.y);
        v8 slip = v8_sub(v, flow);
        f8 pull = f8_mul(f8_mul(f8_mul(f8_set(0.5f), density), face), f8_mul(sunk, f8_sqrt(v8_dot(slip, slip))));
        /* CALMING of solver.rs is 1 per second. */
        pull = f8_div(f8_add(pull, displaced), moved);
        v8 dragged = v8_mad(slip, f8_div(one, f8_mad(pull, hh, one)), flow);
        f8 wet = f8_lt(zero, displaced), air = f8_set(drag);
        f8_store(t[0] + i, f8_mul(f8_pick(wet, dragged.x, v.x), air));
        f8_store(t[1] + i, f8_mul(f8_pick(wet, dragged.y, v.y), air));
        f8_store(t[2] + i, f8_mul(f8_pick(wet, dragged.z, v.z), air));
        f8_store(t[6] + i, sunk);
    }
    for (uint32_t body = 0; body < p->bodies; body++) {
        if (p->body_asleep[body] || p->loose[body]) continue;
        uint32_t i = p->first[body];
        float *m = p->motion + 8 * body;
        if (p->parts[body] == 1) {
            float still = 1.0f / (1.0f + 1.5f * t[6][i] * h);
            for (int c = 0; c < 3; c++) { m[c] = t[c][i]; m[3 + c] *= still; }
            b->sunk[i] = t[6][i];
            continue;
        }
        float v[3] = {0}, l[3] = {0}, size = 0.0f;
        for (uint32_t j = i; j < i + 8; j++) {
            const float *a = p->ball + 8 * j + 4;
            float x = t[0][j], y = t[1][j], z = t[2][j];
            v[0] += x; v[1] += y; v[2] += z;
            l[0] += a[1] * z - a[2] * y; l[1] += a[2] * x - a[0] * z; l[2] += a[0] * y - a[1] * x;
            size += a[0] * a[0] + a[1] * a[1] + a[2] * a[2];
            b->sunk[j] = t[6][j];
        }
        float per = size > 0.0f ? 1.5f / size : 0.0f;
        for (int c = 0; c < 3; c++) { m[c] = v[c] * 0.125f; m[3 + c] = l[c] * per; }
    }
}
