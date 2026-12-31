/* 6-DoF Zero-G / Tunable-Gravity Spacecraft & Flying Unit Physics in C17 SIMD (8 units at a time).
 * Split into lock-free parallelizable stages:
 *   1) wk_space_integrate_range(p, b, from, to)  (parallel across threads)
 *   2) wk_space_grid_build(p, b, s)              (fast single-thread CSR build)
 *   3) wk_space_collide_range(p, b, s, from, to) (parallel across threads, bit-for-bit identical)
 */
#ifndef WIEL_PHYS_ZERO_G_H
#define WIEL_PHYS_ZERO_G_H

#define SPACE_GRID 16
#define SPACE_CELLS (SPACE_GRID * SPACE_GRID * SPACE_GRID)

/* Rotates vector v by unit quaternion q = (x, y, z, w). */
WK_INLINE v8 quat_rot8(f8 qx, f8 qy, f8 qz, f8 qw, v8 v) {
    v8 qv = v8_of(qx, qy, qz);
    v8 t = v8_mul(v8_cross(qv, v), f8_set(2.0f));
    return v8_add(v, v8_add(v8_mul(t, qw), v8_cross(qv, t)));
}

/* Rotates vector v by inverse (conjugate) unit quaternion q* = (-x, -y, -z, w). */
WK_INLINE v8 quat_inv_rot8(f8 qx, f8 qy, f8 qz, f8 qw, v8 v) {
    return quat_rot8(f8_neg(qx), f8_neg(qy), f8_neg(qz), qw, v);
}

void WK_FN(wk_space_grid_build)(const WkSpaceParams *p, const WkSpaceBodies *b, WkSpaceScratch *s) {
    uint32_t n = b->count;
    if (n < 2 || p->collision_mode == 0 || s == NULL) return;
    float max_r = 0.5f;
    for (uint32_t i = 0; i < n; i++) {
        if (b->radius[i] > max_r) max_r = b->radius[i];
    }
    float inv_cell = 1.0f / wk_max(2.2f * max_r, 1.0f);
    s->inv_cell = inv_cell;
    memset(s->cells, 0, (SPACE_CELLS + 1) * sizeof(uint32_t));
    for (uint32_t i = 0; i < n; i++) {
        uint32_t cx = (uint32_t)wk_floor(b->px[i] * inv_cell) & (SPACE_GRID - 1);
        uint32_t cy = (uint32_t)wk_floor(b->py[i] * inv_cell) & (SPACE_GRID - 1);
        uint32_t cz = (uint32_t)wk_floor(b->pz[i] * inv_cell) & (SPACE_GRID - 1);
        uint32_t cell = (cz * SPACE_GRID + cy) * SPACE_GRID + cx;
        s->cell_of[i] = cell;
        s->cells[cell]++;
    }
    uint32_t sum = 0;
    for (uint32_t k = 0; k <= SPACE_CELLS; k++) {
        sum += s->cells[k];
        s->cells[k] = sum;
    }
    for (uint32_t i = n; i-- > 0;) {
        uint32_t k = --s->cells[s->cell_of[i]];
        s->sx[k] = b->px[i];
        s->sy[k] = b->py[i];
        s->sz[k] = b->pz[i];
        s->sr[k] = b->radius[i];
        s->sorted_id[k] = i;
    }
}

void WK_FN(wk_space_collide_range)(const WkSpaceParams *p, WkSpaceBodies *b, const WkSpaceScratch *s, uint32_t from_i, uint32_t to_i) {
    uint32_t n = b->count;
    if (n < 2 || p->collision_mode == 0 || s == NULL || from_i >= to_i) return;
    if (to_i > n) to_i = n;
    const float inv_cell = s->inv_cell;

    const f8 zero = f8_set(0.0f), one = f8_set(1.0f), eps = f8_set(1e-6f);
    const f8 stiff = f8_set(p->repel_stiffness > 0.0f ? p->repel_stiffness : 40.0f);
    const f8 dt = f8_set(p->dt);
    const uint32_t mode = p->collision_mode;

    for (uint32_t i = from_i; i < to_i; i++) {
        float px = b->px[i], py = b->py[i], pz = b->pz[i], r = b->radius[i];
        int32_t gx = wk_floor(px * inv_cell), gy = wk_floor(py * inv_cell), gz = wk_floor(pz * inv_cell);
        f8 fpx = f8_set(px), fpy = f8_set(py), fpz = f8_set(pz), fr = f8_set(r);
        f8 acc_x = zero, acc_y = zero, acc_z = zero;

        for (int32_t dz = -1; dz <= 1; dz++) {
            uint32_t zoff = ((uint32_t)(gz + dz) & (SPACE_GRID - 1)) * SPACE_GRID;
            for (int32_t dy = -1; dy <= 1; dy++) {
                uint32_t row = (zoff + ((uint32_t)(gy + dy) & (SPACE_GRID - 1))) * SPACE_GRID;
                uint32_t x0 = (uint32_t)(gx - 1) & (SPACE_GRID - 1);
                uint32_t x1 = (uint32_t)(gx + 1) & (SPACE_GRID - 1);
                uint32_t runs[2][2] = {{s->cells[row + x0], s->cells[row + x1 + 1]}, {0, 0}};
                if (x0 > x1) {
                    runs[0][1] = s->cells[row + SPACE_GRID];
                    runs[1][0] = s->cells[row];
                    runs[1][1] = s->cells[row + x1 + 1];
                }
                for (int q = 0; q < 2; q++) {
                    uint32_t from = runs[q][0], to = runs[q][1];
                    for (uint32_t k = from; k < to; k += 8) {
                        uint32_t rem = to - k;
                        f8 mask;
                        if (rem < 8) {
                            float tail[8] = {0};
                            for (uint32_t l = 0; l < rem; l++) tail[l] = 1.0f;
                            mask = f8_lt(zero, f8_load(tail));
                        } else {
                            mask = f8_lt(zero, one);
                        }
                        f8 dx = f8_sub(fpx, f8_load(s->sx + k));
                        f8 dyv = f8_sub(fpy, f8_load(s->sy + k));
                        f8 dzv = f8_sub(fpz, f8_load(s->sz + k));
                        f8 d2 = f8_mad(dx, dx, f8_mad(dyv, dyv, f8_mul(dzv, dzv)));
                        f8 min_d = f8_add(fr, f8_load(s->sr + k));
                        f8 hit = f8_and(mask, f8_and(f8_lt(eps, d2), f8_lt(d2, f8_mul(min_d, min_d))));
                        if (!f8_bits(hit)) continue;

                        f8 d = f8_sqrt(f8_max(d2, eps));
                        f8 inv_d = f8_div(one, d);
                        f8 h = f8_max(f8_sub(min_d, d), zero);
                        f8 push;
                        if (mode == 2) {
                            /* Diaz-Cano Inverse-Archimedes 3D volumetric overlap cap. */
                            f8 re = f8_mul(min_d, f8_set(0.5f));
                            f8 re3 = f8_max(f8_mul(f8_set(4.0f), f8_mul(re, f8_mul(re, re))), eps);
                            f8 v_cap = f8_div(f8_mul(f8_mul(h, h), f8_max(f8_nmad(one, h, f8_mul(f8_set(3.0f), re)), zero)), re3);
                            push = f8_and(hit, f8_mul(f8_mul(f8_mul(stiff, v_cap), dt), inv_d));
                        } else {
                            push = f8_and(hit, f8_mul(f8_mul(f8_mul(stiff, h), dt), inv_d));
                        }
                        acc_x = f8_mad(dx, push, acc_x);
                        acc_y = f8_mad(dyv, push, acc_y);
                        acc_z = f8_mad(dzv, push, acc_z);
                    }
                }
            }
        }
        float ax[8], ay[8], az[8];
        f8_store(ax, acc_x); f8_store(ay, acc_y); f8_store(az, acc_z);
        float dvx = 0.0f, dvy = 0.0f, dvz = 0.0f;
        for (int l = 0; l < 8; l++) { dvx += ax[l]; dvy += ay[l]; dvz += az[l]; }
        float im = b->inv_mass[i];
        b->vx[i] += dvx * im;
        b->vy[i] += dvy * im;
        b->vz[i] += dvz * im;
    }
}

void WK_FN(wk_space_integrate_range)(const WkSpaceParams *p, WkSpaceBodies *b, uint32_t from_i, uint32_t to_i) {
    uint32_t n = b->count;
    if (n == 0 || from_i >= to_i) return;
    if (to_i > n) to_i = n;

    const f8 zero = f8_set(0.0f), one = f8_set(1.0f), half = f8_set(0.5f), eps = f8_set(1e-6f);
    const f8 dt = f8_set(p->dt);
    const f8 gx = f8_set(p->gravity[0]), gy = f8_set(p->gravity[1]), gz = f8_set(p->gravity[2]);
    const f8 air = f8_set(wk_max(1.0f - p->air_drag * p->dt, 0.0f));
    const f8 assist = f8_set(wk_min(wk_max(p->assist, 0.0f), 1.0f));
    const f8 lin_damp = f8_set(p->lin_damp);
    const f8 ang_damp = f8_set(p->ang_damp);
    const f8 max_spd = f8_set(p->max_speed);
    const int has_cap = p->max_speed > 0.0f;
    const int has_bounds = p->bounds_half > 0.0f;
    const f8 b_half = f8_set(p->bounds_half);
    const f8 bounce = f8_set(p->bounce);

    for (uint32_t i = from_i; i < to_i; i += 8) {
        uint32_t lanes = to_i - i < 8 ? to_i - i : 8;
        float t_px[8]={0}, t_py[8]={0}, t_pz[8]={0};
        float t_vx[8]={0}, t_vy[8]={0}, t_vz[8]={0};
        float t_qx[8]={0}, t_qy[8]={0}, t_qz[8]={0}, t_qw[8]={1,1,1,1,1,1,1,1};
        float t_wx[8]={0}, t_wy[8]={0}, t_wz[8]={0};
        float t_im[8]={0}, t_ix[8]={0}, t_iy[8]={0}, t_iz[8]={0};
        float t_tx[8]={0}, t_ty[8]={0}, t_tz[8]={0};
        float t_rx[8]={0}, t_ry[8]={0}, t_rz[8]={0};
        float t_cx[8]={0}, t_cy[8]={0}, t_cz[8]={0};
        float t_crx[8]={0}, t_cry[8]={0}, t_crz[8]={0};
        float t_rad[8]={0};

        #define LD8(dst, src) memcpy(dst, (src) + i, lanes * sizeof(float))
        LD8(t_px, b->px); LD8(t_py, b->py); LD8(t_pz, b->pz);
        LD8(t_vx, b->vx); LD8(t_vy, b->vy); LD8(t_vz, b->vz);
        LD8(t_qx, b->qx); LD8(t_qy, b->qy); LD8(t_qz, b->qz); LD8(t_qw, b->qw);
        LD8(t_wx, b->wx); LD8(t_wy, b->wy); LD8(t_wz, b->wz);
        LD8(t_im, b->inv_mass); LD8(t_ix, b->inv_ix); LD8(t_iy, b->inv_iy); LD8(t_iz, b->inv_iz);
        LD8(t_tx, b->thrust_x); LD8(t_ty, b->thrust_y); LD8(t_tz, b->thrust_z);
        LD8(t_rx, b->torque_x); LD8(t_ry, b->torque_y); LD8(t_rz, b->torque_z);
        LD8(t_cx, b->cmd_x); LD8(t_cy, b->cmd_y); LD8(t_cz, b->cmd_z);
        LD8(t_crx, b->cmd_rx); LD8(t_cry, b->cmd_ry); LD8(t_crz, b->cmd_rz);
        LD8(t_rad, b->radius);
        #undef LD8

        v8 pos = v8_of(f8_load(t_px), f8_load(t_py), f8_load(t_pz));
        v8 vel = v8_of(f8_load(t_vx), f8_load(t_vy), f8_load(t_vz));
        f8 qx = f8_load(t_qx), qy = f8_load(t_qy), qz = f8_load(t_qz), qw = f8_load(t_qw);
        v8 omega = v8_of(f8_load(t_wx), f8_load(t_wy), f8_load(t_wz));
        f8 im = f8_load(t_im);
        f8 mass = f8_div(one, f8_max(im, eps));
        v8 inv_i = v8_of(f8_load(t_ix), f8_load(t_iy), f8_load(t_iz));
        v8 max_t = v8_of(f8_load(t_tx), f8_load(t_ty), f8_load(t_tz));
        v8 max_q = v8_of(f8_load(t_rx), f8_load(t_ry), f8_load(t_rz));
        v8 cmd_l = v8_of(f8_load(t_cx), f8_load(t_cy), f8_load(t_cz));
        v8 cmd_r = v8_of(f8_load(t_crx), f8_load(t_cry), f8_load(t_crz));

        v8 v_loc = quat_inv_rot8(qx, qy, qz, qw, vel);
        v8 w_loc = quat_inv_rot8(qx, qy, qz, qw, omega);

        f8 lin_k = f8_mul(f8_mul(assist, lin_damp), mass);
        v8 f_loc = v8_of(
            f8_clamp(f8_nmad(v_loc.x, lin_k, f8_mul(cmd_l.x, max_t.x)), f8_neg(max_t.x), max_t.x),
            f8_clamp(f8_nmad(v_loc.y, lin_k, f8_mul(cmd_l.y, max_t.y)), f8_neg(max_t.y), max_t.y),
            f8_clamp(f8_nmad(v_loc.z, lin_k, f8_mul(cmd_l.z, max_t.z)), f8_neg(max_t.z), max_t.z)
        );
        v8 f_world = quat_rot8(qx, qy, qz, qw, f_loc);

        v8 acc = v8_of(
            f8_mad(f_world.x, im, gx),
            f8_mad(f_world.y, im, gy),
            f8_mad(f_world.z, im, gz)
        );
        for (uint32_t k = 0; k < p->well_count; k++) {
            const WkWell *w = &p->wells[k];
            v8 to = v8_of(f8_sub(f8_set(w->at[0]), pos.x), f8_sub(f8_set(w->at[1]), pos.y), f8_sub(f8_set(w->at[2]), pos.z));
            f8 d = f8_sqrt(f8_max(v8_dot(to, to), f8_set(1e-8f)));
            f8 fade = w->reach > 0.0f ? f8_max(f8_sub(one, f8_div(d, f8_set(w->reach))), zero) : one;
            f8 pull = f8_div(f8_mul(f8_set(w->strength), fade), f8_mul(f8_add(d, f8_set(0.25f)), f8_max(d, f8_set(1e-4f))));
            acc = v8_mad(to, pull, acc);
        }

        vel = v8_mul(v8_mad(acc, dt, vel), air);
        if (has_cap) {
            f8 spd = f8_sqrt(f8_max(v8_dot(vel, vel), eps));
            f8 keep = f8_min(one, f8_div(max_spd, spd));
            vel = v8_mul(vel, keep);
        }
        pos = v8_mad(vel, dt, pos);

        v8 I_loc = v8_of(f8_div(one, f8_max(inv_i.x, eps)), f8_div(one, f8_max(inv_i.y, eps)), f8_div(one, f8_max(inv_i.z, eps)));
        f8 ang_k = f8_mul(assist, ang_damp);
        v8 tau_loc = v8_of(
            f8_clamp(f8_nmad(f8_mul(w_loc.x, I_loc.x), ang_k, f8_mul(cmd_r.x, max_q.x)), f8_neg(max_q.x), max_q.x),
            f8_clamp(f8_nmad(f8_mul(w_loc.y, I_loc.y), ang_k, f8_mul(cmd_r.y, max_q.y)), f8_neg(max_q.y), max_q.y),
            f8_clamp(f8_nmad(f8_mul(w_loc.z, I_loc.z), ang_k, f8_mul(cmd_r.z, max_q.z)), f8_neg(max_q.z), max_q.z)
        );
        v8 L_loc = v8_of(f8_mul(I_loc.x, w_loc.x), f8_mul(I_loc.y, w_loc.y), f8_mul(I_loc.z, w_loc.z));
        v8 gyro = v8_cross(w_loc, L_loc);
        v8 w_dot_loc = v8_of(
            f8_mul(f8_sub(tau_loc.x, gyro.x), inv_i.x),
            f8_mul(f8_sub(tau_loc.y, gyro.y), inv_i.y),
            f8_mul(f8_sub(tau_loc.z, gyro.z), inv_i.z)
        );
        w_loc = v8_mul(v8_mad(w_dot_loc, dt, w_loc), air);
        omega = quat_rot8(qx, qy, qz, qw, w_loc);

        f8 hdt = f8_mul(dt, half);
        f8 ox = f8_mul(omega.x, hdt), oy = f8_mul(omega.y, hdt), oz = f8_mul(omega.z, hdt);
        f8 nqx = f8_add(qx, f8_sub(f8_mad(ox, qw, f8_mul(oy, qz)), f8_mul(oz, qy)));
        f8 nqy = f8_add(qy, f8_sub(f8_mad(oy, qw, f8_mul(oz, qx)), f8_mul(ox, qz)));
        f8 nqz = f8_add(qz, f8_sub(f8_mad(oz, qw, f8_mul(ox, qy)), f8_mul(oy, qx)));
        f8 nqw = f8_sub(qw, f8_mad(ox, qx, f8_mad(oy, qy, f8_mul(oz, qz))));
        f8 qlen = f8_sqrt(f8_max(f8_mad(nqx, nqx, f8_mad(nqy, nqy, f8_mad(nqz, nqz, f8_mul(nqw, nqw)))), eps));
        f8 qinv = f8_div(one, qlen);
        qx = f8_mul(nqx, qinv); qy = f8_mul(nqy, qinv); qz = f8_mul(nqz, qinv); qw = f8_mul(nqw, qinv);

        if (has_bounds) {
            f8 lim = f8_max(f8_sub(b_half, f8_load(t_rad)), zero);
            f8 nlim = f8_neg(lim);
            f8 ox_hi = f8_lt(lim, pos.x), ox_lo = f8_lt(pos.x, nlim);
            f8 oy_hi = f8_lt(lim, pos.y), oy_lo = f8_lt(pos.y, nlim);
            f8 oz_hi = f8_lt(lim, pos.z), oz_lo = f8_lt(pos.z, nlim);
            pos.x = f8_clamp(pos.x, nlim, lim);
            pos.y = f8_clamp(pos.y, nlim, lim);
            pos.z = f8_clamp(pos.z, nlim, lim);
            vel.x = f8_pick(ox_hi, f8_neg(f8_mul(f8_abs(vel.x), bounce)), f8_pick(ox_lo, f8_mul(f8_abs(vel.x), bounce), vel.x));
            vel.y = f8_pick(oy_hi, f8_neg(f8_mul(f8_abs(vel.y), bounce)), f8_pick(oy_lo, f8_mul(f8_abs(vel.y), bounce), vel.y));
            vel.z = f8_pick(oz_hi, f8_neg(f8_mul(f8_abs(vel.z), bounce)), f8_pick(oz_lo, f8_mul(f8_abs(vel.z), bounce), vel.z));
        }

        f8_store(t_px, pos.x); f8_store(t_py, pos.y); f8_store(t_pz, pos.z);
        f8_store(t_vx, vel.x); f8_store(t_vy, vel.y); f8_store(t_vz, vel.z);
        f8_store(t_qx, qx); f8_store(t_qy, qy); f8_store(t_qz, qz); f8_store(t_qw, qw);
        f8_store(t_wx, omega.x); f8_store(t_wy, omega.y); f8_store(t_wz, omega.z);

        #define ST8(dst, src) memcpy((dst) + i, src, lanes * sizeof(float))
        ST8(b->px, t_px); ST8(b->py, t_py); ST8(b->pz, t_pz);
        ST8(b->vx, t_vx); ST8(b->vy, t_vy); ST8(b->vz, t_vz);
        ST8(b->qx, t_qx); ST8(b->qy, t_qy); ST8(b->qz, t_qz); ST8(b->qw, t_qw);
        ST8(b->wx, t_wx); ST8(b->wy, t_wy); ST8(b->wz, t_wz);
        #undef ST8
    }
}

void WK_FN(wk_space_step)(const WkSpaceParams *p, WkSpaceBodies *b, WkSpaceScratch *s) {
    if (b->count == 0) return;
    WK_FN(wk_space_integrate_range)(p, b, 0, b->count);
    if (p->collision_mode != 0 && s != NULL) {
        WK_FN(wk_space_grid_build)(p, b, s);
        WK_FN(wk_space_collide_range)(p, b, s, 0, b->count);
    }
}

#endif
