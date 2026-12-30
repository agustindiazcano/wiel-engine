/* What is still held in a building that has lost some of its parts. Scalar: it runs once per breakage.
 * The same search in Rust is `Struts::hold_rust` in src/game/struts.rs; its test compares them. */
#ifndef WK_STRUCT_GRAPH_H
#define WK_STRUCT_GRAPH_H

/* From the parts on the ground, by the number of parts from which each one hangs: `now` has those at `d`, and
 * grows while it is read, since resting on something costs nothing. `queue` has room for 4 * count. */
uint32_t wk_struct_hold(const WkStruts *s, const uint8_t *feet, uint8_t *depth, uint16_t *queue) {
    const uint32_t n = s->count;
    uint16_t *now = queue, *next = queue + 2 * n;
    uint32_t len = 0, held = 0;
    for (uint32_t i = 0; i < n; i++) {
        depth[i] = WK_NOT_HELD;
        if (feet[i] == 2) {
            depth[i] = 0;
            now[len++] = (uint16_t)i;
        }
    }
    for (uint32_t d = 0; len != 0 && d < WK_NOT_HELD - 1; d++) {
        uint32_t after = 0;
        for (uint32_t k = 0; k < len && k < 2 * n; k++) {
            const uint32_t i = now[k];
            if (depth[i] != d) continue;
            held++;
            for (uint32_t e = s->first[i]; e < s->first[i + 1]; e++) {
                const uint32_t j = s->to[e], far = d + s->cost[e];
                if (feet[j] == 0 || far > s->limit[j] || far >= depth[j]) continue;
                depth[j] = (uint8_t)far;
                if (far == d) now[len++] = (uint16_t)j;
                else next[after++] = (uint16_t)j;
            }
        }
        uint16_t *swap = now;
        now = next;
        next = swap;
        len = after;
    }
    return held;
}

#endif
