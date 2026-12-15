/* Larphook native mod ABI, version 1.
 *
 * The launcher calls larphook_mod_entry once, after the title is mapped,
 * with a pointer to LarphookHostApi. The mod checks abi_version and
 * struct_size, registers its worker thread, and returns
 * LARPHOOK_MOD_ABI_VERSION (1) on success or 0 on a bad host table.
 *
 * All callbacks are called from the mod worker thread. The launcher must
 * make them safe for that thread. All strings are UTF-8, NUL-terminated.
 */
#ifndef LARPHOOK_MOD_API_H
#define LARPHOOK_MOD_API_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#if defined(_WIN32)
#define LARPHOOK_CALL __cdecl
#else
#define LARPHOOK_CALL
#endif

#define LARPHOOK_MOD_ABI_VERSION 1u
#define LARPHOOK_HOST_API_SIZE 88u
#define LARPHOOK_WEAPON_STATE_SIZE 352u

#define LARPHOOK_SLOT_COUNT 9u
#define LARPHOOK_SLOT_NAME_MAX 32u
#define LARPHOOK_STAT_COUNT 12u

/* LarphookWeaponState.slots order. */
enum {
    LARPHOOK_SLOT_MUZZLE = 0,
    LARPHOOK_SLOT_BARREL = 1,
    LARPHOOK_SLOT_OPTIC = 2,
    LARPHOOK_SLOT_UNDERBARREL = 3,
    LARPHOOK_SLOT_MAGAZINE = 4,
    LARPHOOK_SLOT_STOCK = 5,
    LARPHOOK_SLOT_AMMO = 6,
    LARPHOOK_SLOT_CHARM = 7,
    LARPHOOK_SLOT_PAINT = 8
};

/* LarphookWeaponState.stats order.
 * 0..9 are percent of stock (stock = 100).
 * 10 (zoom) is a multiplier (stock = 1.0).
 * 11 (pen) is an armour-piercing level (stock = 1.0).
 */
enum {
    LARPHOOK_STAT_DAMAGE = 0,
    LARPHOOK_STAT_RATE = 1,
    LARPHOOK_STAT_RECOIL = 2,
    LARPHOOK_STAT_SPREAD = 3,
    LARPHOOK_STAT_RANGE = 4,
    LARPHOOK_STAT_ADS = 5,
    LARPHOOK_STAT_RELOAD = 6,
    LARPHOOK_STAT_NOISE = 7,
    LARPHOOK_STAT_CAPACITY = 8,
    LARPHOOK_STAT_MOVE = 9,
    LARPHOOK_STAT_ZOOM = 10,
    LARPHOOK_STAT_PEN = 11
};

/* LarphookWeaponState.flags */
enum {
    LARPHOOK_WEAPON_EQUIPPED = 1u,
    LARPHOOK_WEAPON_SLOTS_VALID = 2u,
    LARPHOOK_WEAPON_STATS_VALID = 4u
};

/* poll_events bitmask */
enum {
    LARPHOOK_EVENT_SHOT = 1u,
    LARPHOOK_EVENT_RELOAD = 2u,
    LARPHOOK_EVENT_WEAPON_CHANGED = 4u
};

/* log levels */
enum {
    LARPHOOK_LOG_DEBUG = 0u,
    LARPHOOK_LOG_INFO = 1u,
    LARPHOOK_LOG_WARN = 2u,
    LARPHOOK_LOG_ERROR = 3u
};

/* sound_play channel */
enum {
    LARPHOOK_SOUND_SHOT = 0u,
    LARPHOOK_SOUND_RELOAD = 1u
};

/* weapon_read / weapon_write / weapon_restore return codes */
#define LARPHOOK_OK 0
#define LARPHOOK_NO_WEAPON 1
#define LARPHOOK_UNSUPPORTED 2

/* Exact byte offsets on 64-bit Windows. */
typedef struct LarphookWeaponState {
    uint32_t struct_size;                  /* offset 0 */
    uint32_t weapon_id;                    /* offset 4, 0 = none */
    uint32_t flags;                        /* offset 8 */
    uint32_t rounds;                       /* offset 12, magazine capacity */
    char     slots[LARPHOOK_SLOT_COUNT][LARPHOOK_SLOT_NAME_MAX]; /* offset 16, 288 bytes */
    float    stats[LARPHOOK_STAT_COUNT];   /* offset 304, 48 bytes */
} LarphookWeaponState;                     /* size 352 */

typedef struct LarphookHostApi {
    uint32_t abi_version;                  /* offset 0, must be 1 */
    uint32_t struct_size;                  /* offset 4, must be >= 88 */
    void*    user;                         /* offset 8, passed back unchanged */
    const char* game_version;              /* offset 16, e.g. "1.3.1" */

    /* offset 24: writable host log line */
    void (LARPHOOK_CALL *log)(void* user, uint32_t level, const char* message);
    /* offset 32: read equipped weapon; 0 ok, 1 no weapon, 2 unsupported, <0 error */
    int32_t (LARPHOOK_CALL *weapon_read)(void* user, LarphookWeaponState* out);
    /* offset 40: write equipped weapon (equip, slots, stats, rounds) */
    int32_t (LARPHOOK_CALL *weapon_write)(void* user, const LarphookWeaponState* state);
    /* offset 48: restore the host baseline snapshot for weapon_id; 0 = equipped */
    int32_t (LARPHOOK_CALL *weapon_restore)(void* user, uint32_t weapon_id);
    /* offset 56: play a WAV file; channel is LARPHOOK_SOUND_* */
    int32_t (LARPHOOK_CALL *sound_play)(void* user, const char* wav_path, uint32_t channel, float volume);
    /* offset 64: swap the equipped gun model to the GLB file at glb_path */
    int32_t (LARPHOOK_CALL *model_swap)(void* user, uint32_t weapon_id, const char* glb_path);
    /* offset 72: return a bitmask of LARPHOOK_EVENT_* since the last call */
    uint32_t (LARPHOOK_CALL *poll_events)(void* user);
    /* offset 80: optional key state for a Win32 virtual-key code (1 down, 0 up) */
    int32_t (LARPHOOK_CALL *key_down)(void* user, uint32_t vk);
} LarphookHostApi;                         /* size 88 */

/* Exported by the mod DLL. Returns LARPHOOK_MOD_ABI_VERSION (1) when the
 * host table is accepted, or 0 for a null, too-small or wrong-version table.
 */
uint32_t LARPHOOK_CALL larphook_mod_entry(const LarphookHostApi* host);

#ifdef __cplusplus
}
#endif

#endif /* LARPHOOK_MOD_API_H */
