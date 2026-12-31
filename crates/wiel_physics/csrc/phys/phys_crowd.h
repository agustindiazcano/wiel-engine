/* Living crowd 2D separation, soft dispersion, and pack-neighbor sweep in C17 SIMD (8 neighbors
 * at a time). Zero heap allocations per tick: caller passes pre-allocated scratch buffers.
 * Split into `wk_crowd_build_*` (single-threaded CSR build) + `wk_crowd_sep_range_*` (lock-free,
 * bit-for-bit deterministic across any number of worker threads).
 *
 * Supports two repulsion laws:
 *   mode 0: classic linear separation ((min_d - d) / min_d) * (stiffness / d)
 *   mode 1: Diaz-Cano Inverse-Archimedes volumetric overlap pressure V_cap = h^2 * (3*r - h) / (4*r^3)
 */
#ifndef WIEL_PHYS_CROWD_H
#define WIEL_PHYS_CROWD_H

#define CROWD_GRID 128
#define CROWD_CELLS (CROWD_GRID * CROWD_GRID)

static float crowd_inv_cell(const WkCrowd *c) {
    float max_r = 0.3f;
    for (uint32_t i = 0; i < c->count; i++) {
        if (c->radius[i] > max_r) max_r = c->radius[i];
    }
    float search_r = 2.2f * max_r;
    if (c->crowd_radius > search_r) search_r = c->crowd_radius;
    if (c->pack_radius > search_r) search_r = c->pack_radius;
    return 1.0f / wk_max(search_r, 0.9f);
}

void WK_FN(wk_crowd_build)(const WkCrowd *c, WkCrowdScratch *s) {
    uint32_t n = c->count;
    if (n == 0) return;
    float inv_cell = crowd_inv_cell(c);
    s->inv_cell = inv_cell;
    memset(s->cells, 0, (CROWD_CELLS + 1) * sizeof(uint32_t));
    for (uint32_t i = 0; i < n; i++) {
        uint32_t cx = (uint32_t)wk_floor(c->pos_x[i] * inv_cell) & (CROWD_GRID - 1);
        uint32_t cz = (uint32_t)wk_floor(c->pos_z[i] * inv_cell) & (CROWD_GRID - 1);
        uint32_t cell = cz * CROWD_GRID + cx;
        s->cell_of[i] = cell;
        s->cells[cell]++;
    }
    uint32_t sum = 0;
    for (uint32_t k = 0; k <= CROWD_CELLS; k++) {
        sum += s->cells[k];
        s->cells[k] = sum;
    }
    for (uint32_t i = n; i-- > 0;) {
        uint32_t k = --s->cells[s->cell_of[i]];
        s->sx[k] = c->pos_x[i];
        s->sz[k] = c->pos_z[i];
        s->slift[k] = c->lift[i];
        s->sr[k] = c->radius[i];
        s->sactive[k] = c->active[i] ? 1.0f : 0.0f;
        s->sorted_id[k] = i;
    }
}

void WK_FN(wk_crowd_sep_range)(const WkCrowd *c, const WkCrowdScratch *s, uint32_t from_i, uint32_t to_i) {
    uint32_t n = c->count;
    if (n == 0 || from_i >= to_i) return;
    if (to_i > n) to_i = n;
    const float inv_cell = s->inv_cell;

    const f8 zero = f8_set(0.0f), one = f8_set(1.0f), eps = f8_set(1e-6f);
    const f8 height_lim = f8_set(c->height_limit > 0.0f ? c->height_limit : 1.75f);
    const int do_crowd = c->crowd_radius > 0.0f;
    const int do_pack = c->pack_radius > 0.0f;
    const f8 crowd_r2 = f8_set(c->crowd_radius * c->crowd_radius);
    const f8 pack_r2 = f8_set(c->pack_radius * c->pack_radius);
    const f8 stiff = f8_set(c->stiffness > 0.0f ? c->stiffness : 4.5f);
    const uint32_t mode = c->mode;

    for (uint32_t i = from_i; i < to_i; i++) {
        if (!c->active[i]) {
            c->sep_x[i] = c->sep_z[i] = c->crowd_x[i] = c->crowd_z[i] = 0.0f;
            c->pack_near[i] = 0;
            continue;
        }
        float px = c->pos_x[i], pz = c->pos_z[i], lift = c->lift[i], r = c->radius[i];
        int32_t gx = wk_floor(px * inv_cell), gz = wk_floor(pz * inv_cell);
        f8 fpx = f8_set(px), fpz = f8_set(pz), flift = f8_set(lift), fr = f8_set(r);
        f8 acc_sx = zero, acc_sz = zero, acc_cx = zero, acc_cz = zero, acc_pack = zero;

        for (int32_t dz = -1; dz <= 1; dz++) {
            uint32_t row = ((uint32_t)(gz + dz) & (CROWD_GRID - 1)) * CROWD_GRID;
            uint32_t x0 = (uint32_t)(gx - 1) & (CROWD_GRID - 1);
            uint32_t x1 = (uint32_t)(gx + 1) & (CROWD_GRID - 1);
            uint32_t runs[2][2] = {{s->cells[row + x0], s->cells[row + x1 + 1]}, {0, 0}};
            if (x0 > x1) {
                runs[0][1] = s->cells[row + CROWD_GRID];
                runs[1][0] = s->cells[row];
                runs[1][1] = s->cells[row + x1 + 1];
            }
            for (int q = 0; q < 2; q++) {
                uint32_t from = runs[q][0], to = runs[q][1];
                for (uint32_t k = from; k < to; k += 8) {
                    uint32_t rem = to - k;
                    f8 valid = f8_lt(zero, f8_load(s->sactive + k));
                    if (rem < 8) {
                        float tail[8] = {0};
                        for (uint32_t l = 0; l < rem; l++) tail[l] = 1.0f;
                        valid = f8_and(valid, f8_lt(zero, f8_load(tail)));
                    }
                    f8 dx = f8_sub(fpx, f8_load(s->sx + k));
                    f8 dzv = f8_sub(fpz, f8_load(s->sz + k));
                    f8 dl = f8_abs(f8_sub(flift, f8_load(s->slift + k)));
                    f8 same_floor = f8_and(valid, f8_lt(dl, height_lim));
                    f8 d2 = f8_mad(dx, dx, f8_mul(dzv, dzv));
                    f8 not_self = f8_lt(eps, d2);
                    f8 ok = f8_and(same_floor, not_self);
                    if (!f8_bits(ok)) continue;

                    f8 min_d = f8_add(fr, f8_load(s->sr + k));
                    f8 min_d2 = f8_mul(min_d, min_d);
                    f8 hit = f8_and(ok, f8_lt(d2, min_d2));
                    f8 soft = do_crowd ? f8_and(ok, f8_and(f8_lt(min_d2, d2), f8_lt(d2, crowd_r2))) : zero;

                    if (f8_bits(hit) || (do_crowd && f8_bits(soft))) {
                        f8 d = f8_sqrt(f8_max(d2, eps));
                        f8 inv_d = f8_div(one, d);
                        if (f8_bits(hit)) {
                            f8 factor;
                            if (mode == 1) {
                                /* Diaz-Cano Inverse-Archimedes spherical-cap overlap pressure:
                                 * h = min_d - d, r_eff = 0.5 * min_d,
                                 * V_share = h^2 * (3*r_eff - h) / (4*r_eff^3). */
                                f8 h = f8_max(f8_sub(min_d, d), zero);
                                f8 re = f8_mul(min_d, f8_set(0.5f));
                                f8 re3 = f8_max(f8_mul(f8_set(4.0f), f8_mul(re, f8_mul(re, re))), eps);
                                f8 v_cap = f8_div(f8_mul(f8_mul(h, h), f8_max(f8_nmad(one, h, f8_mul(f8_set(3.0f), re)), zero)), re3);
                                factor = f8_and(hit, f8_mul(f8_mul(stiff, v_cap), inv_d));
                            } else {
                                f8 share = f8_div(f8_sub(min_d, d), f8_max(min_d, eps));
                                factor = f8_and(hit, f8_mul(f8_mul(share, stiff), inv_d));
                            }
                            acc_sx = f8_mad(dx, factor, acc_sx);
                            acc_sz = f8_mad(dzv, factor, acc_sz);
                        }
                        if (do_crowd && f8_bits(soft)) {
                            f8 w = f8_and(soft, inv_d);
                            acc_cx = f8_mad(dx, w, acc_cx);
                            acc_cz = f8_mad(dzv, w, acc_cz);
                        }
                    }

                    if (do_pack) {
                        f8 in_pack = f8_and(ok, f8_lt(d2, pack_r2));
                        acc_pack = f8_add(acc_pack, f8_and(in_pack, one));
                    }
                }
            }
        }

        float bx[8], bz[8], cxv[8], czv[8], pk[8];
        f8_store(bx, acc_sx); f8_store(bz, acc_sz);
        float sx = 0.0f, sz = 0.0f, cx_sum = 0.0f, cz_sum = 0.0f, p_sum = 0.0f;
        for (int l = 0; l < 8; l++) { sx += bx[l]; sz += bz[l]; }
        if (do_crowd) {
            f8_store(cxv, acc_cx); f8_store(czv, acc_cz);
            for (int l = 0; l < 8; l++) { cx_sum += cxv[l]; cz_sum += czv[l]; }
        }
        if (do_pack) {
            f8_store(pk, acc_pack);
            for (int l = 0; l < 8; l++) p_sum += pk[l];
        }
        c->sep_x[i] = sx;
        c->sep_z[i] = sz;
        c->crowd_x[i] = cx_sum;
        c->crowd_z[i] = cz_sum;
        c->pack_near[i] = (uint32_t)(p_sum + 0.5f);
    }
}

void WK_FN(wk_crowd_sep)(const WkCrowd *c, WkCrowdScratch *s) {
    if (c->count == 0) return;
    WK_FN(wk_crowd_build)(c, s);
    WK_FN(wk_crowd_sep_range)(c, s, 0, c->count);
}

#endif
