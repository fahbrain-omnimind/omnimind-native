/* SPDX-License-Identifier: CC-BY-NC-ND-4.0 */
/*
 * omnimind_ternary_k.h — Freestanding C header for balanced ternary {-1, 0, +1},
 * Kleene TUF/TRMU logic, 6-trit Tryte packing, and Hamming [7,4,3] syndrome.
 * Bit-for-bit compatible with Rust crate `omnimind-ternary`.
 */
#ifndef OMNIMIND_TERNARY_K_H
#define OMNIMIND_TERNARY_K_H

#ifdef __KERNEL__
#include <linux/types.h>
#else
#include <stdint.h>
#include <stdbool.h>
typedef int8_t  s8;
typedef int16_t s16;
typedef uint8_t u8;
typedef uint16_t u16;
#endif

#define TRIT_NEG   ((s8)-1)
#define TRIT_ZERO  ((s8)0)   /* TRMU / Unknown */
#define TRIT_POS   ((s8)1)
#define TRIT_ERR   ((s8)-128)

static inline u8 om_trit_to_bits(s8 t)
{
    if (t < 0) return 0x00;
    if (t > 0) return 0x02;
    return 0x01;
}

static inline s8 om_trit_from_bits(u8 bits)
{
    switch (bits & 0x03) {
    case 0x00: return TRIT_NEG;
    case 0x01: return TRIT_ZERO;
    case 0x02: return TRIT_POS;
    default:   return TRIT_ERR; /* 0b11 invalid */
    }
}

static inline s8 om_kleene_not(s8 a)
{
    return (s8)(-a);
}

static inline s8 om_kleene_and(s8 a, s8 b)
{
    return (a < b) ? a : b;
}

static inline s8 om_kleene_or(s8 a, s8 b)
{
    return (a > b) ? a : b;
}

static inline u16 om_tryte_pack(const s8 trits[6])
{
    u16 packed = 0;
    int i;
    for (i = 0; i < 6; i++)
        packed |= (u16)(om_trit_to_bits(trits[i])) << (2 * i);
    return packed;
}

static inline s16 om_tryte_to_i16(u16 packed, bool *ok)
{
    s16 acc = 0;
    s16 weight = 1;
    int i;
    if (ok) *ok = true;
    for (i = 0; i < 6; i++) {
        s8 t = om_trit_from_bits((u8)((packed >> (2 * i)) & 0x03));
        if (t == TRIT_ERR) {
            if (ok) *ok = false;
            return 0;
        }
        acc += (s16)t * weight;
        weight *= 3;
    }
    return acc;
}

/* Hamming [7,4,3] syndrome over 7 boolean fault flags (0 = healthy, 1..7 = 1-based channel). */
static inline u8 om_hamming7_syndrome(const bool faults[7])
{
    u8 syn = 0;
    int i;
    for (i = 0; i < 7; i++) {
        if (faults[i])
            syn ^= (u8)(i + 1);
    }
    return syn;
}

#endif /* OMNIMIND_TERNARY_K_H */
