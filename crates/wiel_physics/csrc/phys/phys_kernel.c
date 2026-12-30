/* One step of the physics, built once per instruction set. The order of work is in `wk_step`, at
 * the end of phys_solve.h. */
#if defined(WK_AVX2)
#define WK_FN(name) name##_avx2
#elif defined(WK_SSE2)
#define WK_FN(name) name##_sse2
#else
#define WK_FN(name) name##_scalar
#endif

#include "../simd.h"
#include "phys_state.h"

#include "phys_water.h"
#include "phys_broadphase.h"
#include "phys_static.h"
#include "phys_solve.h"
#include "phys_ragdoll.h"
#include "phys_crowd.h"
#include "phys_zero_g.h"
