/* XCII.460 independent semantic harness.
 *
 * Calls the sealed original object's `bignum_madd` and the register-renamed
 * variant's `bignum_madd_variant` on identical inputs, and independently
 * computes a*b + c with 128-bit schoolbook arithmetic.  No proof file is read.
 *
 * Contract under test (frozen query):
 *   z[p]  = lowdigits (a*b + c) p
 *   m+n <= p  ==>  2^(64p)*ret + z[p] = a*b + c
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern uint64_t bignum_madd(uint64_t p, uint64_t *z, uint64_t m,
                            const uint64_t *x, uint64_t n, const uint64_t *y);
extern uint64_t bignum_madd_variant(uint64_t p, uint64_t *z, uint64_t m,
                                    const uint64_t *x, uint64_t n,
                                    const uint64_t *y);

static uint64_t rng_state;

static uint64_t next64(void) {
    uint64_t x = rng_state;
    x ^= x >> 30;
    x *= 0xbf58476d1ce4e5b9ULL;
    x ^= x >> 27;
    x *= 0x94d049bb133111ebULL;
    x ^= x >> 31;
    rng_state = x;
    return x;
}

/* r = x*y + c, with c given over p limbs.  r has len limbs (zeroed first). */
static void ref_madd(uint64_t *r, size_t len, const uint64_t *x, size_t m,
                     const uint64_t *y, size_t n, const uint64_t *c,
                     size_t p) {
    size_t i, j, k;
    unsigned __int128 carry;
    memset(r, 0, len * sizeof *r);
    for (i = 0; i < m; i++) {
        carry = 0;
        for (j = 0; j < n; j++) {
            unsigned __int128 t =
                (unsigned __int128)x[i] * y[j] + r[i + j] + carry;
            r[i + j] = (uint64_t)t;
            carry = t >> 64;
        }
        k = i + n;
        while (carry) {
            unsigned __int128 t = (unsigned __int128)r[k] + carry;
            r[k] = (uint64_t)t;
            carry = t >> 64;
            k++;
        }
    }
    carry = 0;
    for (i = 0; i < p; i++) {
        unsigned __int128 t = (unsigned __int128)r[i] + c[i] + carry;
        r[i] = (uint64_t)t;
        carry = t >> 64;
    }
    k = p;
    while (carry) {
        unsigned __int128 t = (unsigned __int128)r[k] + carry;
        r[k] = (uint64_t)t;
        carry = t >> 64;
        k++;
    }
}

static size_t failures;

static void fail(const char *what, size_t p, size_t m, size_t n, size_t idx) {
    if (failures < 20)
        printf("FAIL %s p=%zu m=%zu n=%zu at limb/index %zu\n", what, p, m, n,
               idx);
    failures++;
}

int main(void) {
    size_t cases = 0;
    size_t maxlimbs = 24;
    uint64_t sizes[] = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16, 20};
    size_t nsizes = sizeof sizes / sizeof sizes[0];
    uint64_t *x = malloc((maxlimbs + 2) * sizeof *x);
    uint64_t *y = malloc((maxlimbs + 2) * sizeof *y);
    uint64_t *c0 = malloc((maxlimbs + 2) * sizeof *c0);
    uint64_t *za = malloc((maxlimbs + 2) * sizeof *za);
    uint64_t *zb = malloc((maxlimbs + 2) * sizeof *zb);
    uint64_t *ref = malloc((maxlimbs + 2) * sizeof *ref);
    if (!x || !y || !c0 || !za || !zb || !ref) {
        printf("FAIL allocation\n");
        return 2;
    }

    rng_state = 0x123456789abcdef0ULL;

    /* Structured boundary cases plus a deterministic random sweep. */
    for (size_t si = 0; si < nsizes; si++) {
        size_t m = sizes[si];
        for (size_t sj = 0; sj < nsizes; sj++) {
            size_t n = sizes[sj];
            for (int shape = 0; shape < 3; shape++) {
                size_t p;
                if (shape == 0)
                    p = (m + n > 0) ? m + n - 1 : 0; /* truncating */
                else if (shape == 1)
                    p = m + n; /* exact */
                else
                    p = m + n + 3; /* roomy */
                for (int pattern = 0; pattern < 3; pattern++) {
                    size_t len = (m + n > p ? m + n : p) + 3;
                    if (len > maxlimbs + 2)
                        continue;
                    for (size_t i = 0; i < m; i++) {
                        if (pattern == 0)
                            x[i] = ~(uint64_t)0;
                        else if (pattern == 1)
                            x[i] = (i & 1) ? 0 : ~(uint64_t)0;
                        else
                            x[i] = next64();
                    }
                    for (size_t i = 0; i < n; i++) {
                        if (pattern == 0)
                            y[i] = ~(uint64_t)0;
                        else if (pattern == 1)
                            y[i] = (i & 1) ? ~(uint64_t)0 : 1;
                        else
                            y[i] = next64();
                    }
                    for (size_t i = 0; i < p + 1; i++)
                        c0[i] = (pattern == 0) ? ~(uint64_t)0 : next64();
                    memcpy(za, c0, (p + 1) * sizeof *za);
                    memcpy(zb, c0, (p + 1) * sizeof *zb);
                    /* guard words past p */
                    za[p + 1] = zb[p + 1] = 0xdeadbeefcafebabeULL;
                    c0[p + 1] = 0xdeadbeefcafebabeULL;

                    uint64_t ra =
                        bignum_madd(p, za, m, x, n, y);
                    uint64_t rb =
                        bignum_madd_variant(p, zb, m, x, n, y);
                    ref_madd(ref, len, x, m, y, n, c0, p);

                    for (size_t i = 0; i < p; i++) {
                        if (za[i] != ref[i])
                            fail("original-vs-reference", p, m, n, i);
                        if (zb[i] != ref[i])
                            fail("variant-vs-reference", p, m, n, i);
                        if (za[i] != zb[i])
                            fail("variant-vs-original", p, m, n, i);
                    }
                    if (za[p + 1] != 0xdeadbeefcafebabeULL ||
                        zb[p + 1] != 0xdeadbeefcafebabeULL)
                        fail("overwrite-past-p", p, m, n, p + 1);
                    if (m + n <= p) {
                        uint64_t want = ref[p];
                        for (size_t i = p + 1; i < len; i++)
                            if (ref[i] != 0)
                                fail("reference-hi-nonzero", p, m, n, i);
                        if (ra != want)
                            fail("original-ret-vs-reference", p, m, n, p);
                        if (rb != want)
                            fail("variant-ret-vs-reference", p, m, n, p);
                    }
                    if (ra != rb)
                        fail("ret-variant-vs-original", p, m, n, p);
                    cases++;
                }
            }
        }
    }

    printf("cases=%zu failures=%zu\n", cases, failures);
    printf(failures == 0 ? "SEMANTICS_PASS\n" : "SEMANTICS_FAIL\n");
    free(x);
    free(y);
    free(c0);
    free(za);
    free(zb);
    free(ref);
    return failures == 0 ? 0 : 1;
}
