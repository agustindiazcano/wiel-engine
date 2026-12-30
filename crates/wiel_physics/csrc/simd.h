/* Eight floats at a time. The same code is built once per instruction set (WK_AVX2, WK_SSE2 or
 * neither, which is plain C), always with eight lanes, so every build solves in the same order. */
#ifndef WIEL_SIMD_H
#define WIEL_SIMD_H

#include <math.h>
#include <stdint.h>
#include <string.h>

#if defined(WK_AVX2)
#include <immintrin.h>
#elif defined(WK_SSE2)
#include <emmintrin.h>
#endif

#if defined(_MSC_VER)
#include <intrin.h>
#if defined(WK_AVX2) || defined(WK_SSE2)
#define WK_INLINE static __forceinline
#else
/* MSVC takes minutes and gigabytes to inline all the plain loops into one function. */
#define WK_INLINE static __inline
#endif
static __forceinline uint32_t wk_ctz32(uint32_t v) { unsigned long i; _BitScanForward(&i, v); return i; }
static __forceinline uint32_t wk_ctz64(uint64_t v) { unsigned long i; _BitScanForward64(&i, v); return i; }
#else
#define WK_INLINE static inline __attribute__((always_inline, unused))
WK_INLINE uint32_t wk_ctz32(uint32_t v) { return (uint32_t)__builtin_ctz(v); }
WK_INLINE uint32_t wk_ctz64(uint64_t v) { return (uint32_t)__builtin_ctzll(v); }
#endif

/* Long functions that are called from many places: expanding them everywhere only slows the build. */
#if defined(_MSC_VER)
#define WK_CALL static __declspec(noinline)
#else
#define WK_CALL static __attribute__((noinline, unused))
#endif

/* MSVC calls a library for fminf, fmaxf and floorf, which costs more than the rest of the loop. */
WK_INLINE float wk_min(float a, float b) { return a < b ? a : b; }
WK_INLINE float wk_max(float a, float b) { return a > b ? a : b; }
WK_INLINE int32_t wk_floor(float a) { int32_t t = (int32_t)a; return t - (a < (float)t); }

/* A comparison gives lanes of all ones or all zeros, to be used with f8_and and f8_pick. */
#if defined(WK_AVX2)

typedef __m256 f8;
WK_INLINE f8 f8_set(float a) { return _mm256_set1_ps(a); }
WK_INLINE f8 f8_load(const float *p) { return _mm256_loadu_ps(p); }
WK_INLINE void f8_store(float *p, f8 a) { _mm256_storeu_ps(p, a); }
WK_INLINE f8 f8_add(f8 a, f8 b) { return _mm256_add_ps(a, b); }
WK_INLINE f8 f8_sub(f8 a, f8 b) { return _mm256_sub_ps(a, b); }
WK_INLINE f8 f8_mul(f8 a, f8 b) { return _mm256_mul_ps(a, b); }
WK_INLINE f8 f8_div(f8 a, f8 b) { return _mm256_div_ps(a, b); }
WK_INLINE f8 f8_min(f8 a, f8 b) { return _mm256_min_ps(a, b); }
WK_INLINE f8 f8_max(f8 a, f8 b) { return _mm256_max_ps(a, b); }
WK_INLINE f8 f8_and(f8 a, f8 b) { return _mm256_and_ps(a, b); }
WK_INLINE f8 f8_lt(f8 a, f8 b) { return _mm256_cmp_ps(a, b, _CMP_LT_OQ); }
WK_INLINE f8 f8_sqrt(f8 a) { return _mm256_sqrt_ps(a); }
WK_INLINE f8 f8_floor(f8 a) { return _mm256_floor_ps(a); }
/* a * b + c and c - a * b */
WK_INLINE f8 f8_mad(f8 a, f8 b, f8 c) { return _mm256_fmadd_ps(a, b, c); }
WK_INLINE f8 f8_nmad(f8 a, f8 b, f8 c) { return _mm256_fnmadd_ps(a, b, c); }
/* mask ? a : b */
WK_INLINE f8 f8_pick(f8 mask, f8 a, f8 b) { return _mm256_blendv_ps(b, a, mask); }
WK_INLINE uint32_t f8_bits(f8 mask) { return (uint32_t)_mm256_movemask_ps(mask); }
/* 2^n for a whole n */
WK_INLINE f8 f8_exp2i(f8 n) { return _mm256_castsi256_ps(_mm256_slli_epi32(_mm256_add_epi32(_mm256_cvtps_epi32(n), _mm256_set1_epi32(127)), 23)); }
/* Mantissa from 1 to 2 and exponent of a positive number */
WK_INLINE f8 f8_split(f8 a, f8 *exponent) {
    __m256i i = _mm256_castps_si256(a);
    *exponent = _mm256_cvtepi32_ps(_mm256_sub_epi32(_mm256_srli_epi32(i, 23), _mm256_set1_epi32(127)));
    return _mm256_castsi256_ps(_mm256_or_si256(_mm256_and_si256(i, _mm256_set1_epi32(0x7fffff)), _mm256_set1_epi32(0x3f800000)));
}

#elif defined(WK_SSE2)

typedef struct { __m128 lo, hi; } f8;
WK_INLINE f8 f8_two(__m128 lo, __m128 hi) { f8 r; r.lo = lo; r.hi = hi; return r; }
WK_INLINE f8 f8_set(float a) { return f8_two(_mm_set1_ps(a), _mm_set1_ps(a)); }
WK_INLINE f8 f8_load(const float *p) { return f8_two(_mm_loadu_ps(p), _mm_loadu_ps(p + 4)); }
WK_INLINE void f8_store(float *p, f8 a) { _mm_storeu_ps(p, a.lo); _mm_storeu_ps(p + 4, a.hi); }
WK_INLINE f8 f8_add(f8 a, f8 b) { return f8_two(_mm_add_ps(a.lo, b.lo), _mm_add_ps(a.hi, b.hi)); }
WK_INLINE f8 f8_sub(f8 a, f8 b) { return f8_two(_mm_sub_ps(a.lo, b.lo), _mm_sub_ps(a.hi, b.hi)); }
WK_INLINE f8 f8_mul(f8 a, f8 b) { return f8_two(_mm_mul_ps(a.lo, b.lo), _mm_mul_ps(a.hi, b.hi)); }
WK_INLINE f8 f8_div(f8 a, f8 b) { return f8_two(_mm_div_ps(a.lo, b.lo), _mm_div_ps(a.hi, b.hi)); }
WK_INLINE f8 f8_min(f8 a, f8 b) { return f8_two(_mm_min_ps(a.lo, b.lo), _mm_min_ps(a.hi, b.hi)); }
WK_INLINE f8 f8_max(f8 a, f8 b) { return f8_two(_mm_max_ps(a.lo, b.lo), _mm_max_ps(a.hi, b.hi)); }
WK_INLINE f8 f8_and(f8 a, f8 b) { return f8_two(_mm_and_ps(a.lo, b.lo), _mm_and_ps(a.hi, b.hi)); }
WK_INLINE f8 f8_lt(f8 a, f8 b) { return f8_two(_mm_cmplt_ps(a.lo, b.lo), _mm_cmplt_ps(a.hi, b.hi)); }
WK_INLINE f8 f8_sqrt(f8 a) { return f8_two(_mm_sqrt_ps(a.lo), _mm_sqrt_ps(a.hi)); }
WK_INLINE __m128 wk_floor4(__m128 a) {
    __m128 t = _mm_cvtepi32_ps(_mm_cvttps_epi32(a));
    return _mm_sub_ps(t, _mm_and_ps(_mm_cmplt_ps(a, t), _mm_set1_ps(1.0f)));
}
WK_INLINE f8 f8_floor(f8 a) { return f8_two(wk_floor4(a.lo), wk_floor4(a.hi)); }
WK_INLINE f8 f8_mad(f8 a, f8 b, f8 c) { return f8_add(f8_mul(a, b), c); }
WK_INLINE f8 f8_nmad(f8 a, f8 b, f8 c) { return f8_sub(c, f8_mul(a, b)); }
WK_INLINE __m128 wk_pick4(__m128 m, __m128 a, __m128 b) { return _mm_or_ps(_mm_and_ps(m, a), _mm_andnot_ps(m, b)); }
WK_INLINE f8 f8_pick(f8 m, f8 a, f8 b) { return f8_two(wk_pick4(m.lo, a.lo, b.lo), wk_pick4(m.hi, a.hi, b.hi)); }
WK_INLINE uint32_t f8_bits(f8 m) { return (uint32_t)(_mm_movemask_ps(m.lo) | _mm_movemask_ps(m.hi) << 4); }
WK_INLINE __m128 wk_exp2i4(__m128 n) { return _mm_castsi128_ps(_mm_slli_epi32(_mm_add_epi32(_mm_cvtps_epi32(n), _mm_set1_epi32(127)), 23)); }
WK_INLINE f8 f8_exp2i(f8 n) { return f8_two(wk_exp2i4(n.lo), wk_exp2i4(n.hi)); }
WK_INLINE __m128 wk_split4(__m128 a, __m128 *e) {
    __m128i i = _mm_castps_si128(a);
    *e = _mm_cvtepi32_ps(_mm_sub_epi32(_mm_srli_epi32(i, 23), _mm_set1_epi32(127)));
    return _mm_castsi128_ps(_mm_or_si128(_mm_and_si128(i, _mm_set1_epi32(0x7fffff)), _mm_set1_epi32(0x3f800000)));
}
WK_INLINE f8 f8_split(f8 a, f8 *e) { f8 r; r.lo = wk_split4(a.lo, &e->lo); r.hi = wk_split4(a.hi, &e->hi); return r; }

#else

typedef struct { float v[8]; } f8;
#define WK_EACH for (int k = 0; k < 8; k++)
WK_INLINE uint32_t wk_word(float a) { uint32_t u; memcpy(&u, &a, 4); return u; }
WK_INLINE float wk_float(uint32_t u) { float a; memcpy(&a, &u, 4); return a; }
WK_INLINE f8 f8_set(float a) { f8 r; WK_EACH r.v[k] = a; return r; }
WK_INLINE f8 f8_load(const float *p) { f8 r; memcpy(r.v, p, 32); return r; }
WK_INLINE void f8_store(float *p, f8 a) { memcpy(p, a.v, 32); }
WK_INLINE f8 f8_add(f8 a, f8 b) { WK_EACH a.v[k] += b.v[k]; return a; }
WK_INLINE f8 f8_sub(f8 a, f8 b) { WK_EACH a.v[k] -= b.v[k]; return a; }
WK_INLINE f8 f8_mul(f8 a, f8 b) { WK_EACH a.v[k] *= b.v[k]; return a; }
WK_INLINE f8 f8_div(f8 a, f8 b) { WK_EACH a.v[k] /= b.v[k]; return a; }
WK_INLINE f8 f8_min(f8 a, f8 b) { WK_EACH a.v[k] = a.v[k] < b.v[k] ? a.v[k] : b.v[k]; return a; }
WK_INLINE f8 f8_max(f8 a, f8 b) { WK_EACH a.v[k] = a.v[k] > b.v[k] ? a.v[k] : b.v[k]; return a; }
WK_INLINE f8 f8_and(f8 a, f8 b) { WK_EACH a.v[k] = wk_float(wk_word(a.v[k]) & wk_word(b.v[k])); return a; }
WK_INLINE f8 f8_lt(f8 a, f8 b) { WK_EACH a.v[k] = wk_float(a.v[k] < b.v[k] ? 0xffffffffu : 0u); return a; }
WK_INLINE f8 f8_sqrt(f8 a) { WK_EACH a.v[k] = sqrtf(a.v[k]); return a; }
WK_INLINE f8 f8_floor(f8 a) { WK_EACH a.v[k] = floorf(a.v[k]); return a; }
WK_INLINE f8 f8_mad(f8 a, f8 b, f8 c) { return f8_add(f8_mul(a, b), c); }
WK_INLINE f8 f8_nmad(f8 a, f8 b, f8 c) { return f8_sub(c, f8_mul(a, b)); }
WK_INLINE f8 f8_pick(f8 m, f8 a, f8 b) { WK_EACH a.v[k] = wk_word(m.v[k]) ? a.v[k] : b.v[k]; return a; }
WK_INLINE uint32_t f8_bits(f8 m) { uint32_t r = 0; WK_EACH r |= (wk_word(m.v[k]) >> 31) << k; return r; }
WK_INLINE f8 f8_exp2i(f8 n) { WK_EACH n.v[k] = wk_float((uint32_t)((int32_t)n.v[k] + 127) << 23); return n; }
WK_INLINE f8 f8_split(f8 a, f8 *e) {
    WK_EACH {
        uint32_t u = wk_word(a.v[k]);
        e->v[k] = (float)((int32_t)(u >> 23) - 127);
        a.v[k] = wk_float((u & 0x7fffffu) | 0x3f800000u);
    }
    return a;
}

#endif

/* base[index] for eight whole numbers */
WK_INLINE f8 f8_look(const float *base, f8 index) {
#if defined(WK_AVX2)
    return _mm256_i32gather_ps(base, _mm256_cvttps_epi32(index), 4);
#else
    float i[8], out[8];
    f8_store(i, index);
    for (int k = 0; k < 8; k++) out[k] = base[(int32_t)i[k]];
    return f8_load(out);
#endif
}
WK_INLINE f8 f8_neg(f8 a) { return f8_sub(f8_set(0.0f), a); }
WK_INLINE f8 f8_abs(f8 a) { return f8_max(a, f8_neg(a)); }
WK_INLINE f8 f8_clamp(f8 a, f8 lo, f8 hi) { return f8_min(f8_max(a, lo), hi); }

typedef struct { f8 x, y, z; } v8;
WK_INLINE v8 v8_of(f8 x, f8 y, f8 z) { v8 r; r.x = x; r.y = y; r.z = z; return r; }
WK_INLINE v8 v8_add(v8 a, v8 b) { return v8_of(f8_add(a.x, b.x), f8_add(a.y, b.y), f8_add(a.z, b.z)); }
WK_INLINE v8 v8_sub(v8 a, v8 b) { return v8_of(f8_sub(a.x, b.x), f8_sub(a.y, b.y), f8_sub(a.z, b.z)); }
WK_INLINE v8 v8_mul(v8 a, f8 s) { return v8_of(f8_mul(a.x, s), f8_mul(a.y, s), f8_mul(a.z, s)); }
/* c + a * s and c - a * s */
WK_INLINE v8 v8_mad(v8 a, f8 s, v8 c) { return v8_of(f8_mad(a.x, s, c.x), f8_mad(a.y, s, c.y), f8_mad(a.z, s, c.z)); }
WK_INLINE v8 v8_nmad(v8 a, f8 s, v8 c) { return v8_of(f8_nmad(a.x, s, c.x), f8_nmad(a.y, s, c.y), f8_nmad(a.z, s, c.z)); }
WK_INLINE f8 v8_dot(v8 a, v8 b) { return f8_mad(a.x, b.x, f8_mad(a.y, b.y, f8_mul(a.z, b.z))); }
WK_INLINE v8 v8_cross(v8 a, v8 b) {
    return v8_of(f8_nmad(a.z, b.y, f8_mul(a.y, b.z)), f8_nmad(a.x, b.z, f8_mul(a.z, b.x)), f8_nmad(a.y, b.x, f8_mul(a.x, b.y)));
}
WK_INLINE v8 v8_load(float p[3][8]) { return v8_of(f8_load(p[0]), f8_load(p[1]), f8_load(p[2])); }
WK_INLINE void v8_store(float p[3][8], v8 a) { f8_store(p[0], a.x); f8_store(p[1], a.y); f8_store(p[2], a.z); }

/* Rows of eight floats at base[index], as columns, and back. */
#if defined(WK_AVX2)
WK_INLINE void wk_transpose8(__m256 r[8]) {
    __m256 a = _mm256_unpacklo_ps(r[0], r[1]), b = _mm256_unpackhi_ps(r[0], r[1]);
    __m256 c = _mm256_unpacklo_ps(r[2], r[3]), d = _mm256_unpackhi_ps(r[2], r[3]);
    __m256 e = _mm256_unpacklo_ps(r[4], r[5]), f = _mm256_unpackhi_ps(r[4], r[5]);
    __m256 g = _mm256_unpacklo_ps(r[6], r[7]), h = _mm256_unpackhi_ps(r[6], r[7]);
    __m256 i = _mm256_shuffle_ps(a, c, 0x44), j = _mm256_shuffle_ps(a, c, 0xee);
    __m256 k = _mm256_shuffle_ps(b, d, 0x44), l = _mm256_shuffle_ps(b, d, 0xee);
    __m256 m = _mm256_shuffle_ps(e, g, 0x44), n = _mm256_shuffle_ps(e, g, 0xee);
    __m256 o = _mm256_shuffle_ps(f, h, 0x44), p = _mm256_shuffle_ps(f, h, 0xee);
    r[0] = _mm256_permute2f128_ps(i, m, 0x20); r[1] = _mm256_permute2f128_ps(j, n, 0x20);
    r[2] = _mm256_permute2f128_ps(k, o, 0x20); r[3] = _mm256_permute2f128_ps(l, p, 0x20);
    r[4] = _mm256_permute2f128_ps(i, m, 0x31); r[5] = _mm256_permute2f128_ps(j, n, 0x31);
    r[6] = _mm256_permute2f128_ps(k, o, 0x31); r[7] = _mm256_permute2f128_ps(l, p, 0x31);
}
WK_INLINE void f8_gather_rows(const float *base, const int32_t index[8], f8 out[8]) {
    for (int k = 0; k < 8; k++) out[k] = _mm256_loadu_ps(base + 8 * index[k]);
    wk_transpose8(out);
}
WK_INLINE void f8_scatter_rows(float *base, const int32_t index[8], f8 in[8]) {
    wk_transpose8(in);
    for (int k = 0; k < 8; k++) _mm256_storeu_ps(base + 8 * index[k], in[k]);
}
#elif defined(WK_SSE2)
WK_INLINE void f8_gather_rows(const float *base, const int32_t index[8], f8 out[8]) {
    for (int half = 0; half < 2; half++) {
        for (int side = 0; side < 2; side++) {
            __m128 a = _mm_loadu_ps(base + 8 * index[4 * side] + 4 * half), b = _mm_loadu_ps(base + 8 * index[4 * side + 1] + 4 * half);
            __m128 c = _mm_loadu_ps(base + 8 * index[4 * side + 2] + 4 * half), d = _mm_loadu_ps(base + 8 * index[4 * side + 3] + 4 * half);
            _MM_TRANSPOSE4_PS(a, b, c, d);
            f8 *o = out + 4 * half;
            if (side == 0) { o[0].lo = a; o[1].lo = b; o[2].lo = c; o[3].lo = d; }
            else { o[0].hi = a; o[1].hi = b; o[2].hi = c; o[3].hi = d; }
        }
    }
}
WK_INLINE void f8_scatter_rows(float *base, const int32_t index[8], f8 in[8]) {
    for (int half = 0; half < 2; half++) {
        for (int side = 0; side < 2; side++) {
            const f8 *o = in + 4 * half;
            __m128 a = side ? o[0].hi : o[0].lo, b = side ? o[1].hi : o[1].lo, c = side ? o[2].hi : o[2].lo, d = side ? o[3].hi : o[3].lo;
            _MM_TRANSPOSE4_PS(a, b, c, d);
            _mm_storeu_ps(base + 8 * index[4 * side] + 4 * half, a); _mm_storeu_ps(base + 8 * index[4 * side + 1] + 4 * half, b);
            _mm_storeu_ps(base + 8 * index[4 * side + 2] + 4 * half, c); _mm_storeu_ps(base + 8 * index[4 * side + 3] + 4 * half, d);
        }
    }
}
#else
WK_INLINE void f8_gather_rows(const float *base, const int32_t index[8], f8 out[8]) {
    for (int c = 0; c < 8; c++) WK_EACH out[c].v[k] = base[8 * index[k] + c];
}
WK_INLINE void f8_scatter_rows(float *base, const int32_t index[8], f8 in[8]) {
    WK_EACH for (int c = 0; c < 8; c++) base[8 * index[k] + c] = in[c].v[k];
}
#endif

/* Sine and cosine, within 1e-5 for the angles of the water. */
WK_INLINE f8 wk_sin_near(f8 x) {
    /* x from -pi to pi, folded to a quarter of a turn */
    const f8 pi = f8_set(3.14159265f), half = f8_set(1.57079633f);
    x = f8_pick(f8_lt(half, x), f8_sub(pi, x), x);
    x = f8_pick(f8_lt(x, f8_neg(half)), f8_sub(f8_neg(pi), x), x);
    f8 s = f8_mul(x, x);
    f8 p = f8_mad(s, f8_set(2.6083159e-6f), f8_set(-1.9810690e-4f));
    p = f8_mad(s, p, f8_set(8.3330255e-3f));
    p = f8_mad(s, p, f8_set(-1.6666658e-1f));
    return f8_mad(f8_mul(s, p), x, x);
}
WK_INLINE f8 wk_turn_near(f8 x) {
    f8 n = f8_floor(f8_mad(x, f8_set(0.159154943f), f8_set(0.5f)));
    return f8_nmad(n, f8_set(-1.7484555e-7f), f8_nmad(n, f8_set(6.28318548f), x));
}
WK_CALL void f8_sincos(f8 x, f8 *s, f8 *c) {
    x = wk_turn_near(x);
    *s = wk_sin_near(x);
    f8 q = f8_add(x, f8_set(1.57079633f));
    *c = wk_sin_near(f8_pick(f8_lt(f8_set(3.14159265f), q), f8_sub(q, f8_set(6.28318531f)), q));
}
WK_INLINE f8 f8_exp(f8 x) {
    x = f8_clamp(x, f8_set(-87.0f), f8_set(87.0f));
    f8 n = f8_floor(f8_mad(x, f8_set(1.44269504f), f8_set(0.5f)));
    x = f8_nmad(n, f8_set(-2.12194440e-4f), f8_nmad(n, f8_set(0.693359375f), x));
    f8 p = f8_mad(x, f8_set(1.3981999e-3f), f8_set(8.3345734e-3f));
    p = f8_mad(x, p, f8_set(4.1665795e-2f));
    p = f8_mad(x, p, f8_set(1.6666657e-1f));
    p = f8_mad(x, p, f8_set(0.5f));
    return f8_mul(f8_mad(f8_mul(x, x), p, f8_add(x, f8_set(1.0f))), f8_exp2i(n));
}
/* Natural logarithm of a positive number. */
WK_INLINE f8 f8_log(f8 x) {
    f8 e, m = f8_split(x, &e);
    f8 big = f8_lt(f8_set(1.41421356f), m);
    m = f8_pick(big, f8_mul(m, f8_set(0.5f)), m);
    e = f8_add(e, f8_and(big, f8_set(1.0f)));
    /* 2 atanh((m - 1) / (m + 1)) */
    f8 t = f8_div(f8_sub(m, f8_set(1.0f)), f8_add(m, f8_set(1.0f))), s = f8_mul(t, t);
    f8 p = f8_mad(s, f8_set(0.2222222f), f8_set(0.2857143f));
    p = f8_mad(s, p, f8_set(0.4f));
    p = f8_mad(s, p, f8_set(0.66666667f));
    return f8_mad(e, f8_set(0.693147181f), f8_mad(f8_mul(s, p), t, f8_add(t, t)));
}
WK_CALL f8 f8_pow(f8 x, f8 y) { return f8_exp(f8_mul(y, f8_log(x))); }
WK_INLINE f8 f8_smoothstep(f8 a, f8 b, f8 x) {
    f8 t = f8_clamp(f8_div(f8_sub(x, a), f8_sub(b, a)), f8_set(0.0f), f8_set(1.0f));
    return f8_mul(f8_mul(t, t), f8_nmad(f8_set(2.0f), t, f8_set(3.0f)));
}

#endif
