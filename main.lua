-- LEGACY LARP HOOK PATH - NOT USED BY THE BBC-MODS INSTALL.
-- Bolt-On's primary package is the BBC-mods native Windows DLL plugin in
-- native/bolt-on-mod (installed as <Larp>\bin\mods\BoltOn.dll and loaded
-- through <Larp>\bin\xinput1_4.dll). That plugin does not load this file and
-- does not use LarpHook. This Lua file and mod.toml are kept only for the old
-- LarpHook .larpmod package, its Lua tests and the catalogue/fit checks.
--
-- Bolt-On: gun attachments for LarpCity.
-- Catalogue, gun registry, fit rules, planner, shot sounds and loadout storage
-- for the legacy LarpHook path.
--
-- The Lua sandbox has no file access and no `require`, so the catalogue lives
-- in this file. Every number is a percent change against the unmodified gun;
-- zoom and pen are absolute. Nothing here touches the game: BoltOn.apply
-- returns UNSUPPORTED until a verified weapon interface exists.
--
-- On the legacy LarpHook path, two loader APIs are merged: Larp.UI.prompt
-- registers a prompt, and Larp.Audio asks for a sound. Both backends record
-- the call and do nothing else: the legacy loader has no draw hook and no
-- audio hook, so a player sees no prompt and hears no shot. The mod never
-- pretends otherwise.

BoltOn = {}

local SLOTS = {
    "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine",
    "stock", "ammo", "charm", "paint",
}

local FAMILIES = {
    muzzle = { "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" },
    barrel = { "smg", "rifle", "sniper", "lmg" },
    optic = { "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" },
    underbarrel = { "smg", "rifle", "sniper", "lmg" },
    laser = { "smg", "rifle", "sniper", "lmg" },
    magazine = { "pistol", "smg", "rifle", "sniper", "lmg" },
    stock = { "smg", "rifle", "sniper", "lmg" },
    ammo = { "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" },
    charm = { "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" },
    paint = { "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" },
}

local CONFLICTS = {
    { a = "barrel.short", b = "underbarrel.bipod" },
    { a = "magazine.drum", b = "stock.folding" },
}

-- GUNS:START
-- Generated from assets/guns/guns.json by tools/bolt-on-gui/embed.js. Do not
-- edit by hand: change guns.json, then run `node tools/bolt-on-gui/embed.js`.
-- The class table (slots and refused parts) is a judgement, not a fact about
-- the game: docs/GUIDE.md#gun-registry gives the reasons. Sound numbers are measured from
-- gameplay video; a gun without them uses its class average, marked as such.
local GUN_CLASSES = {
    ["pistol"] = {
        name = "Pistol",
        family = "pistol",
        placeholder = "carbine",
        slots = { "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint" },
        deny = { },
        sound = { bands = { 0.4947, 0.3117, 0.0972, 0.0964 }, centroid_hz = 1077, decay_ms = 244, decay_censored = false, basis = "class-average" },
    },
    ["revolver"] = {
        name = "Revolver",
        family = "pistol",
        placeholder = "carbine",
        slots = { "muzzle", "barrel", "optic", "underbarrel", "laser", "stock", "ammo", "charm", "paint" },
        deny = { },
        sound = { bands = { 0.0152, 0.1853, 0.1955, 0.6039 }, centroid_hz = 5437, decay_ms = 334, decay_censored = false, basis = "class-average" },
    },
    ["smg"] = {
        name = "SMG",
        family = "smg",
        placeholder = "carbine",
        slots = { "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint" },
        deny = { },
        sound = { bands = { 0.2736, 0.341, 0.2037, 0.1817 }, centroid_hz = 1964, decay_ms = 160, decay_censored = false, basis = "class-average" },
    },
    ["assault-rifle"] = {
        name = "Assault rifle",
        family = "rifle",
        placeholder = "rifle",
        slots = { "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint" },
        deny = { },
        sound = { bands = { 0.4785, 0.2853, 0.1299, 0.1062 }, centroid_hz = 1274, decay_ms = 160, decay_censored = false, basis = "class-average" },
    },
    ["shotgun"] = {
        name = "Shotgun",
        family = "shotgun",
        placeholder = "marksman",
        slots = { "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint" },
        deny = { },
        sound = { bands = { 0.5411, 0.2729, 0.1369, 0.0491 }, centroid_hz = 778, decay_ms = 354, decay_censored = false, basis = "class-average" },
    },
    ["sniper"] = {
        name = "Sniper rifle",
        family = "sniper",
        placeholder = "marksman",
        slots = { "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint" },
        deny = { },
        sound = { bands = { 0.5706, 0.252, 0.1052, 0.0722 }, centroid_hz = 904, decay_ms = 294, decay_censored = false, basis = "class-average" },
    },
    ["machine-gun"] = {
        name = "Machine gun",
        family = "lmg",
        placeholder = "rifle",
        slots = { "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint" },
        deny = { },
        sound = { bands = { 0.423, 0.2858, 0.2057, 0.0856 }, centroid_hz = 1185, decay_ms = 273, decay_censored = false, basis = "class-average" },
    },
    ["launcher"] = {
        name = "Launcher",
        family = nil,
        placeholder = "marksman",
        slots = { "muzzle", "underbarrel", "ammo", "charm", "paint" },
        deny = { },
        sound = { bands = { 0.3318, 0.3592, 0.1939, 0.115 }, centroid_hz = 1413, decay_ms = 318, decay_censored = false, basis = "class-average" },
    },
    ["stun"] = {
        name = "Stun gun",
        family = nil,
        placeholder = "carbine",
        slots = { "charm", "paint" },
        deny = { },
        sound = { bands = { 0.0217, 0.0667, 0.1691, 0.7425 }, centroid_hz = 7354, decay_ms = 245, decay_censored = false, basis = "class-average" },
    },
}

local GUN_LIST = {
    { id = "scorpio-nipper-38", name = "Scorpio Nipper .38", class = "pistol", deny = { },
        sound = { bands = { 0.6677, 0.2382, 0.0688, 0.0254 }, centroid_hz = 497, decay_ms = 180, decay_censored = false, source = "R1" } },
    { id = "girardi-es9", name = "Girardi ES9", class = "pistol", deny = { },
        sound = { bands = { 0.0825, 0.4378, 0.1401, 0.3396 }, centroid_hz = 2899, decay_ms = 254, decay_censored = false, source = "R1" } },
    { id = "klose-k17", name = "Klose K17", class = "pistol", deny = { },
        sound = { bands = { 0.7177, 0.2031, 0.0439, 0.0353 }, centroid_hz = 550, decay_ms = 244, decay_censored = false, source = "R1" } },
    { id = "duke-1922", name = "Duke 1922", class = "pistol", deny = { },
        sound = { bands = { 0.3754, 0.3979, 0.1568, 0.0699 }, centroid_hz = 1000, decay_ms = 239, decay_censored = true, source = "R1" } },
    { id = "klose-k17-mcd", name = "Klose K17 MCD", class = "pistol", deny = { },
        sound = { bands = { 0.4681, 0.331, 0.1233, 0.0776 }, centroid_hz = 1025, decay_ms = 50, decay_censored = true, source = "R1" } },
    { id = "schlamm-drx", name = "Schlamm DRX", class = "pistol", deny = { },
        sound = { bands = { 0.1529, 0.5829, 0.1413, 0.1229 }, centroid_hz = 1334, decay_ms = 239, decay_censored = true, source = "R1" } },
    { id = "fairview-kalinga-50", name = "Fairview Kalinga .50", class = "pistol", deny = { },
        sound = { bands = { 0.9586, 0.0342, 0.0045, 0.0027 }, centroid_hz = 126, decay_ms = 274, decay_censored = false, source = "R1" } },
    { id = "girardi-es18", name = "Girardi ES18", class = "pistol", deny = { },
        sound = { bands = { 0.5345, 0.2685, 0.0992, 0.0979 }, centroid_hz = 1185, decay_ms = 220, decay_censored = false, source = "R2" } },
    { id = "arras-flasher", name = "Arras Flasher", class = "pistol", deny = { },
        sound = nil },
    { id = "generic-pistol", name = "Pistol*", class = "pistol", deny = { },
        sound = nil },
    { id = "wortham-wcr1", name = "Wortham WCR1", class = "revolver", deny = { },
        sound = { bands = { 0.0405, 0.4848, 0.2678, 0.2068 }, centroid_hz = 2395, decay_ms = 274, decay_censored = false, source = "R1" } },
    { id = "hawk-little-38", name = "Hawk & Little .38", class = "revolver", deny = { },
        sound = { bands = { 0.0031, 0.032, 0.1524, 0.8124 }, centroid_hz = 7069, decay_ms = 354, decay_censored = false, source = "R1" } },
    { id = "duke-mustang-357", name = "Duke Mustang .357", class = "revolver", deny = { },
        sound = { bands = { 0.0101, 0.3694, 0.3502, 0.2704 }, centroid_hz = 2893, decay_ms = 329, decay_censored = false, source = "R1" } },
    { id = "scorpio-akulus", name = "Scorpio Akulus", class = "revolver", deny = { },
        sound = { bands = { 0.0218, 0.0285, 0.0778, 0.8719 }, centroid_hz = 7520, decay_ms = 334, decay_censored = false, source = "R1" } },
    { id = "hawk-little-morgan", name = "Hawk & Little Morgan", class = "revolver", deny = { },
        sound = { bands = { 0.0006, 0.0119, 0.1294, 0.858 }, centroid_hz = 7309, decay_ms = 344, decay_censored = false, source = "R1" } },
    { id = "wortham-w-10", name = "Wortham W-10", class = "smg", deny = { },
        sound = { bands = { 0.179, 0.6837, 0.0794, 0.058 }, centroid_hz = 856, decay_ms = 60, decay_censored = true, source = "R1" } },
    { id = "zhang-wu-type-9", name = "Zhang Wu Type 9", class = "smg", deny = { },
        sound = { bands = { 0.4823, 0.2731, 0.1141, 0.1304 }, centroid_hz = 1372, decay_ms = 75, decay_censored = true, source = "R1" } },
    { id = "deever-tech-dsg", name = "Deever Tech DSG", class = "smg", deny = { },
        sound = { bands = { 0.0024, 0.1383, 0.4738, 0.3856 }, centroid_hz = 3889, decay_ms = 229, decay_censored = false, source = "R1" } },
    { id = "adb-pd-90", name = "AdB PD-90", class = "smg", deny = { },
        sound = { bands = { 0.332, 0.2633, 0.2338, 0.1709 }, centroid_hz = 1989, decay_ms = 125, decay_censored = false, source = "R2" } },
    { id = "bzi-vatra", name = "BZI Vatra", class = "smg", deny = { },
        sound = { bands = { 0.3547, 0.2701, 0.1995, 0.1757 }, centroid_hz = 1841, decay_ms = 205, decay_censored = false, source = "R2" } },
    { id = "schlamm-dw-9", name = "Schlamm DW-9", class = "smg", deny = { },
        sound = { bands = { 0.4086, 0.3054, 0.1364, 0.1496 }, centroid_hz = 1551, decay_ms = 160, decay_censored = false, source = "R2" } },
    { id = "vom-feuer-vf5", name = "Vom Feuer VF5", class = "smg", deny = { },
        sound = { bands = { 0.243, 0.4011, 0.1739, 0.1821 }, centroid_hz = 1990, decay_ms = 160, decay_censored = false, source = "R2" } },
    { id = "vom-feuer-vf5c", name = "Vom Feuer VF5C", class = "smg", deny = { },
        sound = { bands = { 0.1872, 0.3927, 0.2188, 0.2013 }, centroid_hz = 2225, decay_ms = 155, decay_censored = false, source = "R2" } },
    { id = "duke-556", name = "Duke 556", class = "assault-rifle", deny = { },
        sound = { bands = { 0.616, 0.2237, 0.0793, 0.081 }, centroid_hz = 907, decay_ms = 150, decay_censored = false, source = "R2" } },
    { id = "kozlov-kz-59", name = "Kozlov KZ-59", class = "assault-rifle", deny = { },
        sound = { bands = { 0.3665, 0.3569, 0.1496, 0.127 }, centroid_hz = 1408, decay_ms = 155, decay_censored = false, source = "R2" } },
    { id = "hawk-little-mediator", name = "Hawk & Little Mediator", class = "assault-rifle", deny = { },
        sound = { bands = { 0.1054, 0.3572, 0.2514, 0.2859 }, centroid_hz = 3269, decay_ms = 264, decay_censored = false, source = "R1" } },
    { id = "wortham-w-14", name = "Wortham W-14", class = "assault-rifle", deny = { },
        sound = { bands = { 0.7227, 0.1817, 0.0782, 0.0173 }, centroid_hz = 408, decay_ms = 135, decay_censored = false, source = "R1" } },
    { id = "hillinger-m306", name = "Hillinger M306", class = "assault-rifle", deny = { },
        sound = { bands = { 0.6532, 0.236, 0.0626, 0.0483 }, centroid_hz = 743, decay_ms = 284, decay_censored = false, source = "R1" } },
    { id = "adb-fra", name = "AdB FRA", class = "assault-rifle", deny = { },
        sound = { bands = { 0.4395, 0.2707, 0.1262, 0.1636 }, centroid_hz = 1698, decay_ms = 130, decay_censored = false, source = "R2" } },
    { id = "generic-assault-rifle", name = "Assault Rifle*", class = "assault-rifle", deny = { },
        sound = nil },
    { id = "hillinger-heathen", name = "Hillinger Heathen", class = "assault-rifle", deny = { },
        sound = { bands = { 0.3043, 0.3762, 0.2157, 0.1039 }, centroid_hz = 1418, decay_ms = 290, decay_censored = false, source = "R2" } },
    { id = "hillinger-m306-tmr", name = "Hillinger M306 TMR", class = "assault-rifle", deny = { },
        sound = { bands = { 0.5424, 0.2702, 0.1116, 0.0759 }, centroid_hz = 964, decay_ms = 310, decay_censored = false, source = "R2" } },
    { id = "kozlov-hind", name = "Kozlov Hind", class = "assault-rifle", deny = { },
        sound = { bands = { 0.4278, 0.2971, 0.15, 0.1251 }, centroid_hz = 1346, decay_ms = 160, decay_censored = false, source = "R2" } },
    { id = "vom-feuer-vf-g1", name = "Vom Feuer VF-G1", class = "assault-rifle", deny = { },
        sound = { bands = { 0.625, 0.2146, 0.0839, 0.0766 }, centroid_hz = 929, decay_ms = 110, decay_censored = false, source = "R2" } },
    { id = "wortham-w-22", name = "Wortham W-22", class = "assault-rifle", deny = { },
        sound = { bands = { 0.4606, 0.3545, 0.1209, 0.0639 }, centroid_hz = 923, decay_ms = 240, decay_censored = false, source = "R2" } },
    { id = "fortune-son-moreland-850", name = "Fortune & Son Moreland 850", class = "shotgun", deny = { },
        sound = { bands = { 0.2573, 0.4303, 0.2209, 0.0915 }, centroid_hz = 1272, decay_ms = 374, decay_censored = false, source = "R1" } },
    { id = "fortune-son-gorse-425", name = "Fortune & Son Gorse 425", class = "shotgun", deny = { },
        sound = { bands = { 0.2755, 0.3215, 0.2909, 0.1121 }, centroid_hz = 1572, decay_ms = 444, decay_censored = false, source = "R1" } },
    { id = "shrewsbury-drifter", name = "Shrewsbury Drifter", class = "shotgun", deny = { },
        sound = { bands = { 0.5129, 0.2985, 0.1431, 0.0455 }, centroid_hz = 731, decay_ms = 354, decay_censored = false, source = "R1" } },
    { id = "shrewsbury-hobo", name = "Shrewsbury Hobo", class = "shotgun", deny = { },
        sound = { bands = { 0.526, 0.2659, 0.152, 0.056 }, centroid_hz = 787, decay_ms = 404, decay_censored = false, source = "R1" } },
    { id = "girardi-az1200", name = "Girardi AZ1200", class = "shotgun", deny = { },
        sound = { bands = { 0.6498, 0.2473, 0.0797, 0.0231 }, centroid_hz = 482, decay_ms = 295, decay_censored = false, source = "R2" } },
    { id = "girardi-super400", name = "Girardi Super400", class = "shotgun", deny = { },
        sound = { bands = { 0.651, 0.208, 0.1043, 0.0368 }, centroid_hz = 620, decay_ms = 375, decay_censored = false, source = "R2" } },
    { id = "girardi-verro", name = "Girardi Verro", class = "shotgun", deny = { },
        sound = { bands = { 0.5137, 0.339, 0.1243, 0.023 }, centroid_hz = 574, decay_ms = 325, decay_censored = false, source = "R2" } },
    { id = "goodwin-comshot-12", name = "Goodwin Comshot 12", class = "shotgun", deny = { },
        sound = { bands = { 0.6262, 0.2488, 0.0921, 0.0329 }, centroid_hz = 594, decay_ms = 320, decay_censored = false, source = "R2" } },
    { id = "kozlov-kvga-12", name = "Kozlov KVGA-12", class = "shotgun", deny = { },
        sound = { bands = { 0.6845, 0.1945, 0.0846, 0.0364 }, centroid_hz = 567, decay_ms = 215, decay_censored = false, source = "R2" } },
    { id = "mason-keen-longshot", name = "Mason & Keen Longshot", class = "shotgun", deny = { },
        sound = { bands = { 0.6212, 0.231, 0.1, 0.0478 }, centroid_hz = 709, decay_ms = 315, decay_censored = false, source = "R2" } },
    { id = "mason-keen-shortstraw", name = "Mason & Keen Shortstraw", class = "shotgun", deny = { },
        sound = { bands = { 0.6335, 0.2169, 0.114, 0.0355 }, centroid_hz = 650, decay_ms = 370, decay_censored = false, source = "R2" } },
    { id = "generic-shotgun", name = "Shotgun*", class = "shotgun", deny = { },
        sound = nil },
    { id = "fortune-son-laird-350", name = "Fortune & Son Laird 350", class = "sniper", deny = { },
        sound = { bands = { 0.7227, 0.1773, 0.0479, 0.0522 }, centroid_hz = 646, decay_ms = 294, decay_censored = false, source = "R1" } },
    { id = "fairview-ff-50", name = "Fairview FF-50", class = "sniper", deny = { },
        sound = { bands = { 0.6465, 0.2299, 0.0771, 0.0465 }, centroid_hz = 680, decay_ms = 290, decay_censored = false, source = "R2" } },
    { id = "fairview-ff-sr", name = "Fairview FF-SR", class = "sniper", deny = { },
        sound = { bands = { 0.6046, 0.2936, 0.0742, 0.0276 }, centroid_hz = 539, decay_ms = 340, decay_censored = false, source = "R2" } },
    { id = "shrewsbury-sm-69", name = "Shrewsbury SM-69", class = "sniper", deny = { },
        sound = { bands = { 0.4297, 0.2909, 0.1684, 0.1111 }, centroid_hz = 1312, decay_ms = 290, decay_censored = false, source = "R2" } },
    { id = "shrewsbury-sms-01", name = "Shrewsbury SMS-01", class = "sniper", deny = { },
        sound = { bands = { 0.4496, 0.2682, 0.1586, 0.1236 }, centroid_hz = 1342, decay_ms = 400, decay_censored = false, source = "R2" } },
    { id = "adb-m350", name = "AdB M350", class = "machine-gun", deny = { },
        sound = { bands = { 0.5074, 0.2724, 0.1299, 0.0903 }, centroid_hz = 1096, decay_ms = 190, decay_censored = false, source = "R2" } },
    { id = "goodwin-lmg-6", name = "Goodwin LMG 6", class = "machine-gun", deny = { },
        sound = { bands = { 0.3385, 0.2992, 0.2814, 0.0809 }, centroid_hz = 1274, decay_ms = 355, decay_censored = false, source = "R2" } },
    { id = "arras-bullhead", name = "Arras Bullhead", class = "launcher", deny = { },
        sound = nil },
    { id = "deever-tech-glr40", name = "Deever Tech GLR40", class = "launcher", deny = { },
        sound = { bands = { 0.3887, 0.3209, 0.1626, 0.1279 }, centroid_hz = 1425, decay_ms = 805, decay_censored = true, source = "R2" } },
    { id = "hauners-h-at", name = "Hauners H-AT", class = "launcher", deny = { },
        sound = { bands = { 0.3882, 0.2995, 0.1954, 0.1169 }, centroid_hz = 1480, decay_ms = 605, decay_censored = false, source = "R2" } },
    { id = "hillinger-boomer", name = "Hillinger Boomer", class = "launcher", deny = { },
        sound = { bands = { 0.2185, 0.4573, 0.2238, 0.1003 }, centroid_hz = 1335, decay_ms = 30, decay_censored = false, source = "R2" } },
    { id = "coil-shocker", name = "Coil Shocker", class = "stun", deny = { },
        sound = { bands = { 0.0217, 0.0667, 0.1691, 0.7425 }, centroid_hz = 7354, decay_ms = 245, decay_censored = false, source = "R2" } },
}

local FAMILY_CLASS = {
    pistol = "pistol",
    smg = "smg",
    rifle = "assault-rifle",
    sniper = "sniper",
    lmg = "machine-gun",
    shotgun = "shotgun",
}

local SOUND_RULES = {
    { slot = "muzzle", items = { "muzzle.suppressor", "muzzle.oilcan" }, case = "shot.suppressed" },
    { slot = "muzzle", items = { "muzzle.compensator", "muzzle.brake" }, case = "shot.compensated" },
    { slot = "barrel", items = { "barrel.long" }, case = "shot.long-barrel" },
}
local SOUND_DEFAULT = "shot.plain"

-- Fixed rules, not measurements: no recording pairs a gun with and without
-- the part. docs/GUIDE.md#sounds says why each number is what it is.
local SOUND_TRANSFORMS = {
    ["shot.plain"] = { bands = { 1, 1, 1, 1 }, decay = 1, level = 1 },
    ["shot.suppressed"] = { bands = { 1, 0.85, 0.3, 0.15 }, decay = 0.8, level = 0.35 },
    ["shot.compensated"] = { bands = { 0.9, 1, 1.3, 1.5 }, decay = 0.85, level = 1.12 },
    ["shot.long-barrel"] = { bands = { 1.2, 1.1, 0.9, 0.85 }, decay = 1.15, level = 1 },
}
local BAND_MEANS = { 110, 600, 2500, 8000 }
-- GUNS:END

local GUN_BY_ID = {}
for _, gun in ipairs(GUN_LIST) do
    GUN_BY_ID[gun.id] = gun
end

local function contains(list, value)
    for _, entry in ipairs(list) do
        if entry == value then
            return true
        end
    end
    return false
end

local SLOT_SET = {}
for _, slot in ipairs(SLOTS) do
    SLOT_SET[slot] = true
end

local KNOWN_FAMILY = {}
for _, slot in ipairs(SLOTS) do
    for _, family in ipairs(FAMILIES[slot]) do
        KNOWN_FAMILY[family] = true
    end
end

local PERCENT = {
    damage = true, rate = true, recoil = true, spread = true, range = true,
    ads = true, reload = true, noise = true, capacity = true, move = true,
}

local ABSOLUTE = { zoom = true, pen = true }

local BASE = {
    damage = 100, rate = 100, recoil = 100, spread = 100, range = 100,
    ads = 100, reload = 100, noise = 100, capacity = 100, move = 100,
    zoom = 1.0, pen = 1,
}

local ITEMS = {}
local BY_ID = {}

local function add(slot, key, name, price, effect, extra)
    local entry = {
        id = slot .. "." .. key,
        slot = slot,
        name = name,
        price = price,
        effect = effect or {},
        tags = {},
        default = false,
        cosmetic = false,
    }
    if extra then
        entry.tags = extra.tags or {}
        entry.default = extra.default or false
        entry.cosmetic = extra.cosmetic or false
        entry.conditional = extra.conditional
    end
    ITEMS[#ITEMS + 1] = entry
    BY_ID[entry.id] = entry
end

-- ---- Muzzle
add("muzzle", "none", "Bare muzzle", 0, nil, { default = true })
add("muzzle", "suppressor", "Suppressor", 1400,
    { damage = -8, recoil = -12, range = -12, ads = 6, noise = -55, move = -3 })
add("muzzle", "oilcan", "Oil-can suppressor", 140,
    { damage = -5, recoil = -6, range = -18, ads = 3, noise = -45, move = -1 },
    { tags = { "junk" } })
add("muzzle", "compensator", "Compensator", 250,
    { recoil = -18, spread = 6, noise = 8, ads = 2, move = -1 })
add("muzzle", "brake", "Muzzle brake", 400,
    { recoil = -24, spread = 5, noise = 25, move = -2 })
add("muzzle", "flashhider", "Flash hider", 30,
    { spread = -6, recoil = -4, noise = 5 })
add("muzzle", "choke", "Shotgun choke", 300,
    { spread = -10, range = 8, ads = 5, move = -1 })

-- ---- Barrel
add("barrel", "none", "Stock barrel", 0, nil, { default = true })
add("barrel", "long", "Long barrel", 900,
    { range = 18, damage = 6, ads = 10, move = -4, noise = 8 })
add("barrel", "short", "Short barrel", 350,
    { ads = -12, move = 5, range = -14, spread = 8, noise = 5 })
add("barrel", "heavy", "Heavy barrel", 800,
    { recoil = -14, spread = -8, ads = 12, move = -6 })
add("barrel", "light", "Light barrel", 600,
    { move = 8, ads = -6, recoil = 8, spread = 4 })
add("barrel", "match", "Match barrel", 850,
    { spread = -10, range = 8, ads = 4, move = -2 })

-- ---- Optic
add("optic", "irons", "Iron sights", 0, { zoom = 1.0 }, { default = true })
add("optic", "reddot", "Red dot", 150,
    { zoom = 1.2, ads = -8, spread = -4, move = -2 })
add("optic", "holo", "Holographic sight", 300,
    { zoom = 1.4, ads = -6, spread = -5, move = -2 })
add("optic", "prism2x", "2x prism", 500,
    { zoom = 2.0, ads = 4, spread = -8, range = 10 })
add("optic", "scope4x", "4x scope", 700,
    { zoom = 4.0, ads = 14, spread = -14, range = 25 })
add("optic", "scope8x", "8x scope", 1100,
    { zoom = 8.0, ads = 28, spread = -18, range = 40, move = -4 })
add("optic", "thermal", "Thermal scope", 2200,
    { zoom = 3.0, ads = 16, range = 30, spread = -10, move = -4 },
    { tags = { "heat" } })
add("optic", "nightvision", "Night vision", 1300,
    { zoom = 1.6, ads = 4, move = -2, spread = -2, range = 8 },
    { tags = { "dark" } })
add("optic", "canted", "Canted sight", 90,
    { ads = -6, spread = -2, move = -1 })
add("optic", "micro", "Micro red dot", 110,
    { zoom = 1.1, ads = -7, spread = -1, move = -1 })

-- ---- Underbarrel
add("underbarrel", "none", "Nothing", 0, nil, { default = true })
add("underbarrel", "angled", "Angled grip", 250,
    { recoil = -8, spread = -4, ads = -5, move = -2 })
add("underbarrel", "vertical", "Vertical grip", 220,
    { recoil = -14, spread = -2, ads = 4, move = -2 })
add("underbarrel", "bipod", "Bipod", 400,
    { ads = 10, move = -8 },
    { conditional = { braced = { recoil = -30, spread = -10 } } })
add("underbarrel", "laser", "Laser", 200,
    { move = -1 },
    { tags = { "beam" }, conditional = { hip = { spread = -18 } } })
add("underbarrel", "flashlight", "Flashlight", 120,
    { move = -2 }, { tags = { "light" } })
add("underbarrel", "sling", "Sling", 60,
    { ads = -6, move = 2, reload = 5 }, { tags = { "swap" } })

-- ---- Laser
add("laser", "none", "No laser", 0, nil, { default = true })
add("laser", "dbla", "DBLA laser", 300,
    { spread = -5, move = -1 }, { tags = { "beam" } })

-- ---- Magazine
add("magazine", "standard", "Standard magazine", 0, nil, { default = true })
add("magazine", "extended", "Extended magazine", 380,
    { capacity = 60, reload = 12, move = -2 })
add("magazine", "drum", "Drum magazine", 1200,
    { capacity = 150, reload = 45, ads = 12, move = -10 })
add("magazine", "quickdraw", "Quick-draw magazine", 300,
    { reload = -25, capacity = -15 })
add("magazine", "taped", "Taped pair", 40,
    { capacity = 100, reload = 40, move = -4 }, { tags = { "junk" } })
add("magazine", "belt", "Belt box", 700,
    { capacity = 100, reload = 20, ads = 3, move = -5 })

-- ---- Stock
add("stock", "standard", "Stock stock", 0, nil, { default = true })
add("stock", "heavy", "Heavy stock", 550,
    { recoil = -20, ads = 14, move = -8 })
add("stock", "light", "Light stock", 420,
    { ads = -12, move = 6, recoil = 10 })
add("stock", "folding", "Folding stock", 300,
    { ads = -8, move = 4, recoil = 6 }, { tags = { "fold" } })
add("stock", "riser", "Cheek riser", 260,
    { spread = -8, range = 8, ads = 4 })
add("stock", "skeleton", "Skeleton stock", 480,
    { move = 7, ads = -6, recoil = 4 })

-- ---- Ammo
add("ammo", "standard", "Standard ammo", 0, { pen = 1 }, { default = true })
add("ammo", "ap", "Armour-piercing ammo", 250,
    { damage = -8, range = 10, pen = 2 })
add("ammo", "hollow", "Hollow-point ammo", 200,
    { damage = 14, range = -10, pen = 0 })
add("ammo", "tracer", "Tracer ammo", 100,
    { spread = -5, damage = -2, pen = 1 }, { tags = { "trace" } })
add("ammo", "rubber", "Rubber ammo", 150,
    { damage = -45, recoil = -10, noise = -10, pen = 0 },
    { tags = { "stun" } })
add("ammo", "subsonic", "Subsonic ammo", 200,
    { noise = -25, range = -15, damage = -5, pen = 1 })

-- ---- Charm and paint
add("charm", "brass-olive", "Brass olive", 40, nil, { cosmetic = true })
add("charm", "spent-case", "Spent case", 25, nil, { cosmetic = true })
add("charm", "paracord", "Paracord wrap", 30, nil, { cosmetic = true })
add("charm", "dogtag", "Dog tag", 60, nil, { cosmetic = true })
add("charm", "medal", "Lucky medal", 90, nil, { cosmetic = true })
add("charm", "shell", "Spare shell", 20, nil, { cosmetic = true })
add("paint", "olive", "Olive paint", 150, nil, { cosmetic = true })
add("paint", "worn", "Worn paint", 200, nil, { cosmetic = true })
add("paint", "ranger", "Ranger green", 100, nil, { cosmetic = true })
add("paint", "desert", "Desert tan", 250, nil, { cosmetic = true })
add("paint", "night", "Night blue", 300, nil, { cosmetic = true })
add("paint", "rust", "Rust patch", 180, nil, { cosmetic = true })

-- ---- Lookup

function BoltOn.slots()
    return SLOTS
end

function BoltOn.count()
    return #ITEMS
end

function BoltOn.item(id)
    return BY_ID[id]
end

function BoltOn.items(slot)
    local out = {}
    for _, entry in ipairs(ITEMS) do
        if slot == nil or entry.slot == slot then
            out[#out + 1] = entry
        end
    end
    table.sort(out, function(a, b)
        if a.price == b.price then
            return a.id < b.id
        end
        return a.price < b.price
    end)
    return out
end

-- A part against one registry gun: the slot must be one the gun's class
-- takes, the part must not be refused by the class or the gun, and the old
-- family rule must pass for a class that has a family. The words match
-- logic.js in the editor.
local function gun_fits(entry, gun)
    local class = GUN_CLASSES[gun.class]
    if not contains(class.slots, entry.slot) then
        return false, string.format("%s does not fit the %s (%s): no %s slot",
            entry.id, gun.name, gun.class, entry.slot)
    end
    if contains(class.deny, entry.id) or contains(gun.deny, entry.id) then
        return false, string.format("%s does not fit the %s (%s): refused on this gun",
            entry.id, gun.name, gun.class)
    end
    return true
end

-- `family` is one of the six families, as before, or a gun id from the
-- registry. A family call behaves exactly as it always did.
function BoltOn.fits(id, family)
    local entry = BY_ID[id]
    if entry == nil then
        return false, "no item " .. tostring(id)
    end
    local gun = GUN_BY_ID[family]
    if gun ~= nil then
        return gun_fits(entry, gun)
    end
    for _, name in ipairs(FAMILIES[entry.slot]) do
        if name == family then
            return true
        end
    end
    return false, entry.id .. " does not fit a " .. tostring(family)
end

-- Every gun id in the registry, in registry order.
function BoltOn.guns()
    local out = {}
    for index, gun in ipairs(GUN_LIST) do
        out[index] = gun.id
    end
    return out
end

-- One gun with its class folded in, or nil, "NOT_FOUND: ...". `sound` is the
-- gun's measured sound, or its class average when it has none; `basis` says
-- which. `placeholder` is the stand-in model the editor shows: not a model of
-- this gun.
function BoltOn.gun(id)
    local gun = GUN_BY_ID[id]
    if gun == nil then
        return nil, "NOT_FOUND: no gun " .. tostring(id)
    end
    local class = GUN_CLASSES[gun.class]
    local deny = {}
    for _, item in ipairs(class.deny) do
        deny[#deny + 1] = item
    end
    for _, item in ipairs(gun.deny) do
        deny[#deny + 1] = item
    end
    local slots = {}
    for index, slot in ipairs(class.slots) do
        slots[index] = slot
    end
    return {
        id = gun.id,
        name = gun.name,
        class = gun.class,
        family = class.family,
        placeholder = class.placeholder,
        slots = slots,
        deny = deny,
        sound = gun.sound or class.sound,
        basis = gun.sound and "measured" or class.sound.basis,
    }
end

-- The conflict pairs as a list of { a = id, b = id }, so a test can compare
-- them with the editor's catalogue and the two rule sets cannot drift.
function BoltOn.conflicts()
    local out = {}
    for index, pair in ipairs(CONFLICTS) do
        out[index] = { a = pair.a, b = pair.b }
    end
    return out
end

-- ---- Shot sound
-- `assets/sounds/index.json` says which part uses which sound. The sandbox has
-- no JSON decoder, so the index is read once with a pattern, like the model
-- index. The mapping below is the rule the index describes.
--
-- Each case has three variants, listed as `shot.plain.1`, `shot.plain.2` and
-- `shot.plain.3`. The case is the id without its last dot and number. The
-- cases and the rule that picks one are in the GUNS block (SOUND_RULES), the
-- same table the editor uses.
local SOUND_FILES = nil
local SHOTS = 0

-- Trim the variant number: shot.plain.2 becomes shot.plain.
local function case_of(id)
    return (id:gsub("%.%d+$", ""))
end

-- Case id to the list of its files, in index order.
local function sound_files()
    if SOUND_FILES ~= nil then
        return SOUND_FILES
    end
    SOUND_FILES = {}
    if not Larp.Assets then
        return SOUND_FILES
    end
    local text, why = Larp.Assets.read("assets/sounds/index.json")
    if text == nil then
        Larp.Log.debug("sound index not read: " .. tostring(why))
        return SOUND_FILES
    end
    for id, file in text:gmatch('"id"%s*:%s*"([^"]+)"%s*,%s*"file"%s*:%s*"([^"]+)"') do
        local case_id = case_of(id)
        local list = SOUND_FILES[case_id]
        if list == nil then
            list = {}
            SOUND_FILES[case_id] = list
        end
        list[#list + 1] = "assets/sounds/" .. file
    end
    return SOUND_FILES
end

-- Which sound a shot makes: the first rule in SOUND_RULES whose slot holds
-- one of its parts, else the default. The rules put a suppressor first, then a
-- compensator or a brake, then the long barrel, then the plain shot. A muzzle
-- part no rule names, such as the flash hider, keeps the plain shot.
local function shot_sound_id(loadout)
    if type(loadout) == "table" then
        for _, rule in ipairs(SOUND_RULES) do
            local fitted = loadout[rule.slot]
            if fitted ~= nil and contains(rule.items, fitted) then
                return rule.case
            end
        end
    end
    return SOUND_DEFAULT
end

-- The sound a shot with this loadout makes on a gun or a family, as numbers:
-- { case, bands = { 4 shares }, centroid_hz, decay_ms, decay_censored, level,
-- basis }. The base is the gun's measured sound, or its class average; the
-- case's transform is a fixed rule on top (SOUND_TRANSFORMS). The editor works
-- out the same numbers in the same order and synthesises the shot from them;
-- the mod ships one clip per case and take, not one per gun, so this is what
-- a per-gun sound would be, for the log and the tests.
function BoltOn.shot_target(target, loadout)
    local base, basis
    local gun = GUN_BY_ID[target]
    if gun ~= nil then
        if gun.sound ~= nil then
            base, basis = gun.sound, "measured"
        else
            base = GUN_CLASSES[gun.class].sound
            basis = base.basis
        end
    elseif FAMILY_CLASS[target] ~= nil then
        base = GUN_CLASSES[FAMILY_CLASS[target]].sound
        basis = base.basis
    else
        return nil, "INVALID_ARGUMENT: unknown family or gun " .. tostring(target)
    end
    local case = shot_sound_id(loadout)
    local rule = SOUND_TRANSFORMS[case]
    local weighted = {}
    local total = 0
    for index = 1, 4 do
        weighted[index] = base.bands[index] * rule.bands[index]
        total = total + weighted[index]
    end
    local bands = {}
    for index = 1, 4 do
        bands[index] = weighted[index] / total
    end
    local before = 0
    local after = 0
    for index = 1, 4 do
        before = before + base.bands[index] * BAND_MEANS[index]
        after = after + bands[index] * BAND_MEANS[index]
    end
    return {
        case = case,
        bands = bands,
        centroid_hz = base.centroid_hz * after / before,
        decay_ms = base.decay_ms * rule.decay,
        decay_censored = base.decay_censored,
        level = rule.level,
        basis = basis,
    }
end

-- The sound id and its package file for a loadout, for a test or a log line.
-- `variant` picks one of the three files of the case and wraps around; with no
-- variant it gives the first file. A case the index does not list gives
-- `id, nil`, and the caller stays quiet.
function BoltOn.shot_sound(loadout, variant)
    local id = shot_sound_id(loadout)
    local files = sound_files()[id]
    if files == nil or #files == 0 then
        return id, nil
    end
    local index = math.floor(tonumber(variant) or 1)
    index = ((index - 1) % #files) + 1
    return id, files[index]
end

-- A shot fired with this loadout. Each shot asks for the next variant of its
-- case, so repeated fire does not sound identical. The loader records the
-- request; it plays nothing until the game gives it an audio hook. A missing
-- permission, a refused call or a sound the index does not list is not an
-- error: the mod stays quiet and the shot still counts. The mod never raises
-- the master volume; the player owns it.
--
-- `gun` is optional: with a registry gun, the log names it. The file is the
-- same either way, because the package ships one clip per case and take, not
-- one per gun. Nothing in the game calls this yet: the loader has no shot
-- event, so the request is only recorded.
function BoltOn.fire(loadout, gun)
    SHOTS = SHOTS + 1
    local id, file = BoltOn.shot_sound(loadout, SHOTS)
    if file == nil then
        return nil, "NOT_FOUND: assets/sounds/index.json has no " .. id
    end
    if type(Larp.Audio) ~= "table" then
        return nil, "UNSUPPORTED: Larp.Audio is not available"
    end
    local ok, handle, why = pcall(Larp.Audio.play, file)
    if not ok then
        Larp.Log.debug("shot sound not played: " .. tostring(handle))
        return nil, tostring(handle)
    end
    if handle == nil then
        Larp.Log.debug("shot sound not played: " .. tostring(why))
        return nil, why
    end
    if gun ~= nil and GUN_BY_ID[gun] ~= nil then
        Larp.Log.debug("shot sound " .. id .. " for " .. gun)
    else
        Larp.Log.debug("shot sound " .. id)
    end
    return handle
end

-- ---- Planner

-- `family` is one of the six families or a gun id from the registry. With a
-- gun, a part the gun does not take is refused like a conflict is.
function BoltOn.plan(family, loadout, rounds, stance)
    if type(family) ~= "string" or (not KNOWN_FAMILY[family] and GUN_BY_ID[family] == nil) then
        return nil, "INVALID_ARGUMENT: unknown family " .. tostring(family)
    end
    if type(loadout) ~= "table" then
        return nil, "INVALID_ARGUMENT: loadout must be a table"
    end
    stance = stance or "aim"
    if stance ~= "aim" and stance ~= "hip" and stance ~= "braced" then
        return nil, "INVALID_ARGUMENT: unknown stance " .. tostring(stance)
    end

    for key in pairs(loadout) do
        if not SLOT_SET[key] then
            return nil, "INVALID_ARGUMENT: unknown slot " .. tostring(key)
        end
    end

    local chosen = {}
    local chosen_id = {}
    local price = 0

    for _, slot in ipairs(SLOTS) do
        local id = loadout[slot]
        if id ~= nil then
            if type(id) ~= "string" then
                return nil, "INVALID_ARGUMENT: " .. slot .. " must be an item id"
            end
            local entry = BY_ID[id]
            if entry == nil then
                return nil, "NOT_FOUND: no item " .. id
            end
            if entry.slot ~= slot then
                return nil, "INVALID_ARGUMENT: " .. id .. " is not a " .. slot
            end
            local fits, why = BoltOn.fits(id, family)
            if not fits then
                return nil, "INVALID_ARGUMENT: " .. why
            end
            chosen[#chosen + 1] = entry
            chosen_id[id] = true
            price = price + entry.price
        end
    end

    for _, pair in ipairs(CONFLICTS) do
        if chosen_id[pair.a] and chosen_id[pair.b] then
            return nil, "INVALID_ARGUMENT: " .. pair.a .. " cannot go with " .. pair.b
        end
    end

    local stats = {}
    for field, value in pairs(BASE) do
        stats[field] = value
    end

    for _, entry in ipairs(chosen) do
        for field, delta in pairs(entry.effect) do
            if ABSOLUTE[field] then
                stats[field] = delta
            else
                stats[field] = stats[field] + delta
            end
        end
        local conditional = entry.conditional
        if conditional and conditional[stance] then
            for field, delta in pairs(conditional[stance]) do
                stats[field] = stats[field] + delta
            end
        end
    end

    stats.price = price

    if rounds ~= nil then
        if type(rounds) ~= "number" or rounds < 1 then
            return nil, "INVALID_ARGUMENT: rounds must be a positive number"
        end
        local count = math.floor(rounds * stats.capacity / 100)
        if count < 1 then
            count = 1
        end
        stats.rounds = count
    end

    return stats
end

-- ---- Storage
--
-- One string per loadout: family=rifle|muzzle=muzzle.suppressor|...

local PREFIX = "loadout."

local function valid_name(name)
    return type(name) == "string"
        and #name >= 1
        and #name <= 48
        and name:match("^[a-z0-9][a-z0-9._-]*$") ~= nil
end

local function encode(family, loadout)
    local parts = { "family=" .. family }
    for _, slot in ipairs(SLOTS) do
        local id = loadout[slot]
        if id ~= nil then
            parts[#parts + 1] = slot .. "=" .. id
        end
    end
    return table.concat(parts, "|")
end

local function decode(text)
    local family = nil
    local loadout = {}
    for field in text:gmatch("[^|]+") do
        local key, value = field:match("^([a-z]+)=(.+)$")
        if key == nil then
            return nil, "INVALID_ARGUMENT: bad loadout text"
        end
        if key == "family" then
            family = value
        elseif SLOT_SET[key] then
            loadout[key] = value
        else
            return nil, "INVALID_ARGUMENT: unknown field " .. key
        end
    end
    if family == nil then
        return nil, "INVALID_ARGUMENT: loadout has no family"
    end
    return family, loadout
end

function BoltOn.save(name, family, loadout)
    if not valid_name(name) then
        return nil, "INVALID_ARGUMENT: name must be 1-48 of a-z 0-9 . - _"
    end
    local stats, why = BoltOn.plan(family, loadout)
    if stats == nil then
        return nil, why
    end
    local ok = Larp.Storage.set(PREFIX .. name, encode(family, loadout))
    if not ok then
        return nil, "IO: storage refused the write"
    end
    return true
end

function BoltOn.load(name)
    if not valid_name(name) then
        return nil, "INVALID_ARGUMENT: name must be 1-48 of a-z 0-9 . - _"
    end
    local text = Larp.Storage.get(PREFIX .. name)
    if text == nil then
        return nil, "NOT_FOUND: no loadout " .. name
    end
    local family, payload = decode(text)
    if family == nil then
        return nil, payload
    end
    local stats, why = BoltOn.plan(family, payload)
    if stats == nil then
        return nil, why
    end
    return family, payload
end

-- One line for the log: every planned stat, then the price.
function BoltOn.describe(stats)
    local parts = {
        "damage " .. stats.damage,
        "recoil " .. stats.recoil,
        "spread " .. stats.spread,
        "range " .. stats.range,
        "aim " .. stats.ads,
        "reload " .. stats.reload,
        "noise " .. stats.noise,
        "capacity " .. stats.capacity,
        "move " .. stats.move,
        string.format("zoom %.2f", stats.zoom),
        "pen " .. stats.pen,
    }
    if stats.rounds then
        parts[#parts + 1] = "rounds " .. stats.rounds
    end
    parts[#parts + 1] = "price " .. stats.price
    return table.concat(parts, "  ")
end

-- Stat fields in the order the plan line prints them. `label` is the name the
-- log uses.
local CHANGE_FIELDS = {
    { key = "damage", label = "damage" },
    { key = "rate", label = "rate" },
    { key = "recoil", label = "recoil" },
    { key = "spread", label = "spread" },
    { key = "range", label = "range" },
    { key = "ads", label = "aim" },
    { key = "reload", label = "reload" },
    { key = "noise", label = "noise" },
    { key = "capacity", label = "capacity" },
    { key = "move", label = "move" },
    { key = "zoom", label = "zoom" },
    { key = "pen", label = "pen" },
}

-- One field of a change line. `change` is the signed difference from stock.
-- A field that does not change returns nil, so it is left out.
local function delta_text(key, label, change)
    if ABSOLUTE[key] then
        if change == 0 then
            return nil
        end
        return string.format("%s %+.2f", label, change)
    end
    if change == 0 then
        return nil
    end
    return string.format("%s %+d", label, math.floor(change))
end

-- The change one catalogue effect makes against stock. Percent fields store the
-- change itself; zoom and pen store the new value.
local function effect_change(key, value)
    if ABSOLUTE[key] then
        return value - BASE[key]
    end
    return value
end

-- What each fitted part changes against the stock gun: one line per part, in
-- slot order, with only the fields that part touches. The names match the plan
-- line, so the two read as a pair.
function BoltOn.changes(loadout)
    if type(loadout) ~= "table" then
        return nil, "INVALID_ARGUMENT: loadout must be a table"
    end
    local lines = {}
    for _, slot in ipairs(SLOTS) do
        local id = loadout[slot]
        if id ~= nil then
            local entry = BY_ID[id]
            if entry == nil then
                return nil, "NOT_FOUND: no item " .. tostring(id)
            end
            local parts = {}
            for _, field in ipairs(CHANGE_FIELDS) do
                local value = entry.effect[field.key]
                if value ~= nil then
                    local text = delta_text(field.key, field.label,
                        effect_change(field.key, value))
                    if text ~= nil then
                        parts[#parts + 1] = text
                    end
                end
            end
            if entry.price > 0 then
                parts[#parts + 1] = "price " .. entry.price
            end
            if #parts > 0 then
                lines[#lines + 1] = id .. ": " .. table.concat(parts, ", ")
            end
        end
    end
    return lines
end

-- The net change of the whole loadout against the stock gun: one line, after
-- the per-part lines. Only fields that change appear. Price is not here; the
-- plan line and each part line carry it.
function BoltOn.net(stats)
    if type(stats) ~= "table" then
        return nil, "INVALID_ARGUMENT: stats must be a table"
    end
    local parts = {}
    for _, field in ipairs(CHANGE_FIELDS) do
        local value = stats[field.key]
        if value ~= nil then
            local text = delta_text(field.key, field.label, value - BASE[field.key])
            if text ~= nil then
                parts[#parts + 1] = text
            end
        end
    end
    if #parts == 0 then
        return "net vs stock: none"
    end
    return "net vs stock: " .. table.concat(parts, ", ")
end

function BoltOn.sheet(name, rounds)
    local family, payload = BoltOn.load(name)
    if family == nil then
        return nil, payload
    end
    local stats, why = BoltOn.plan(family, payload, rounds)
    if stats == nil then
        return nil, why
    end
    local rows = {
        "Bolt-On loadout " .. name .. " (" .. family .. ")",
        string.format("damage %d  recoil %d  spread %d  range %d",
            stats.damage, stats.recoil, stats.spread, stats.range),
        string.format("aim %d  reload %d  noise %d  move %d",
            stats.ads, stats.reload, stats.noise, stats.move),
        string.format("zoom %.2f  pen %d  capacity %d%%",
            stats.zoom, stats.pen, stats.capacity),
    }
    if stats.rounds then
        rows[#rows + 1] = string.format("rounds %d", stats.rounds)
    end
    rows[#rows + 1] = string.format("price %d", stats.price)

    local changes, why_change = BoltOn.changes(payload)
    if changes == nil then
        return nil, why_change
    end
    for _, line in ipairs(changes) do
        rows[#rows + 1] = line
    end
    rows[#rows + 1] = assert(BoltOn.net(stats))
    return table.concat(rows, "\n")
end

-- ---- Safe to add and remove
--
-- An attachment only ever changes a live gun in memory. The mod keeps the
-- original value of every gun it changed, so it can put it back exactly. It
-- never writes to a save file, so removing the mod needs no cleanup code:
-- the gun is stock again at the next start.
--
-- Phase B sets a target through BoltOn.set_target. The adapter must:
--   * read live memory only, never a save file;
--   * return a copy, so the mod's journal cannot change under it;
--   * restore every field it changed.

local TARGET = nil
local JOURNAL = {}

function BoltOn.set_target(target)
    if target ~= nil
        and (type(target.read) ~= "function"
            or type(target.write) ~= "function"
            or type(target.restore) ~= "function")
    then
        return nil, "INVALID_ARGUMENT: target needs read, write and restore"
    end
    if next(JOURNAL) ~= nil then
        return nil, "INVALID_ARGUMENT: revert every gun before you change the target"
    end
    TARGET = target
    return true
end

function BoltOn.applied()
    local count = 0
    for _ in pairs(JOURNAL) do
        count = count + 1
    end
    return count
end

function BoltOn.apply(name, gun_id)
    if TARGET == nil then
        return nil, "UNSUPPORTED: no verified weapon interface"
    end
    if type(gun_id) ~= "string" or gun_id == "" then
        return nil, "INVALID_ARGUMENT: apply needs a gun id"
    end
    if JOURNAL[gun_id] ~= nil then
        return nil, "INVALID_ARGUMENT: " .. gun_id .. " already has attachments"
    end
    local family, loadout = BoltOn.load(name)
    if family == nil then
        return nil, loadout
    end
    local stats, why = BoltOn.plan(family, loadout)
    if stats == nil then
        return nil, why
    end
    local original = TARGET.read(gun_id)
    if original == nil then
        return nil, "NOT_FOUND: no gun " .. gun_id
    end
    local ok, err = TARGET.write(gun_id, stats)
    if ok == nil or ok == false then
        return nil, "IO: the gun refused the write" .. (err and (": " .. tostring(err)) or "")
    end
    JOURNAL[gun_id] = { name = name, original = original }
    return true
end

function BoltOn.revert(gun_id)
    local entry = JOURNAL[gun_id]
    if entry == nil then
        return nil, "NOT_FOUND: no attachments on " .. tostring(gun_id)
    end
    if TARGET == nil then
        return nil, "UNSUPPORTED: no target"
    end
    local ok, err = TARGET.restore(gun_id, entry.original)
    if ok == nil or ok == false then
        return nil, "IO: the gun refused the restore" .. (err and (": " .. tostring(err)) or "")
    end
    JOURNAL[gun_id] = nil
    return true
end

function BoltOn.revert_all()
    local reverted = 0
    local failed = 0
    for gun_id, entry in pairs(JOURNAL) do
        local ok, err = false, nil
        if TARGET ~= nil then
            ok, err = TARGET.restore(gun_id, entry.original)
        end
        if ok then
            JOURNAL[gun_id] = nil
            reverted = reverted + 1
        else
            -- The entry stays in the journal, so a retry can work while the mod
            -- is still running. After an unload the journal is gone; the caller
            -- says so.
            failed = failed + 1
            Larp.Log.error(string.format(
                "could not revert %s (%s): %s",
                gun_id,
                tostring(entry.name),
                tostring(err or "the target refused the restore")
            ))
        end
    end
    if reverted > 0 then
        Larp.Log.info(string.format("reverted %d gun(s)", reverted))
    end
    return reverted, failed
end

-- ---- Startup

function BoltOn.self_check()
    local seen = {}
    for _, entry in ipairs(ITEMS) do
        if seen[entry.id] then
            return "duplicate id " .. entry.id
        end
        seen[entry.id] = true
        if not SLOT_SET[entry.slot] then
            return "unknown slot " .. entry.slot
        end
        if type(entry.price) ~= "number" or entry.price < 0 then
            return "bad price " .. entry.id
        end
        local fields = 0
        for field in pairs(entry.effect) do
            if not PERCENT[field] and not ABSOLUTE[field] then
                return "unknown field " .. field .. " in " .. entry.id
            end
            fields = fields + 1
        end
        if entry.conditional then
            for stance in pairs(entry.conditional) do
                if stance ~= "hip" and stance ~= "braced" then
                    return "bad stance " .. stance .. " in " .. entry.id
                end
            end
        end
        if fields == 0 and not entry.default and not entry.cosmetic then
            return "item with no effect " .. entry.id
        end
    end
    return nil
end

-- ---- Shipped models
-- Every item has a model in assets/models. The mod reads them so the log shows
-- the files are reachable. Nothing draws them: the loader has no model or
-- render API yet.
--
-- The sandbox has no JSON decoder, so the index is read with a pattern. The
-- file is written by tools/bolt-on-models in one fixed shape, and the test
-- suite fails if the list drifts from the catalogue. A broken index is not
-- fatal: the mod logs one line and starts with no models.
local MAX_FAILED_NAMES = 5

local function read_model_index()
    local text, why = Larp.Assets.read("assets/models/index.json")
    if text == nil then
        return nil, "index not read: " .. tostring(why)
    end
    local entries = {}
    for id, file in text:gmatch('"id"%s*:%s*"([^"]+)"%s*,%s*"file"%s*:%s*"([^"]+)"') do
        entries[#entries + 1] = { id = id, file = file }
    end
    local claimed = 0
    for _ in text:gmatch('"id"%s*:') do
        claimed = claimed + 1
    end
    if claimed == 0 then
        return nil, "index lists no models"
    end
    if #entries ~= claimed then
        return nil, string.format(
            "index is malformed: %d of %d entries unreadable",
            claimed - #entries, claimed
        )
    end
    return entries
end

local function report_model_assets()
    if not Larp.Assets then
        Larp.Log.info("model assets: Larp.Assets is not available")
        return
    end
    local entries, index_why = read_model_index()
    if entries == nil then
        Larp.Log.warn("model assets: " .. index_why .. "; no models loaded")
        return
    end
    local total, failed, first_reason = 0, {}, nil
    for _, entry in ipairs(entries) do
        local bytes, read_why = Larp.Assets.read("assets/models/" .. entry.file)
        if bytes == nil then
            failed[#failed + 1] = entry.id
            first_reason = first_reason or tostring(read_why)
        else
            total = total + #bytes
        end
    end
    local line = string.format(
        "model assets: %d models, %d bytes, %d failed",
        #entries - #failed, total, #failed
    )
    if #failed > 0 then
        local shown = {}
        for index = 1, math.min(#failed, MAX_FAILED_NAMES) do
            shown[#shown + 1] = failed[index]
        end
        line = line .. ": " .. table.concat(shown, ", ")
        if #failed > MAX_FAILED_NAMES then
            line = line .. string.format(" and %d more", #failed - MAX_FAILED_NAMES)
        end
        if first_reason then
            line = line .. " (" .. first_reason .. ")"
        end
    end
    Larp.Log.info(line)
end

local problem = BoltOn.self_check()
if problem then
    Larp.Log.error("catalogue invalid: " .. problem)
else
    Larp.Log.info(string.format("catalogue %d items in %d slots", #ITEMS, #SLOTS))
    report_model_assets()
end

-- ---- Config loadout
-- There is no UI and no input API, so config.toml is how a player uses the
-- planner today: pick a family, list the items, then read the log.

local function report_config_loadout()
    local config = Larp.Config
    if type(config) ~= "table" or (config.family == nil and config.gun == nil) then
        Larp.Log.info("no loadout in config.toml: set family and an [items] table")
        return
    end
    -- `gun = "duke-556"` is optional. With it, the parts must fit that gun;
    -- without it, the family rule applies, as it always did.
    local target = config.family
    if config.gun ~= nil then
        target = config.gun
    end

    local items = config.items
    if items == nil then
        items = {}
    end
    if type(items) ~= "table" then
        Larp.Log.error("config loadout: INVALID_ARGUMENT: items must be a table")
        return
    end

    local loadout = {}
    for slot, id in pairs(items) do
        if type(id) ~= "string" then
            Larp.Log.error("config loadout: INVALID_ARGUMENT: item for " .. tostring(slot) .. " must be an item id")
            return
        end
        loadout[slot] = id
    end

    local stats, why = BoltOn.plan(target, loadout, config.rounds)
    if stats == nil then
        Larp.Log.error("config loadout: " .. why)
        return
    end
    Larp.Log.info("config loadout " .. tostring(target) .. ": " .. BoltOn.describe(stats))

    local changes, why_change = BoltOn.changes(loadout)
    if changes == nil then
        Larp.Log.error("config loadout: " .. why_change)
        return
    end
    for _, line in ipairs(changes) do
        Larp.Log.info("change " .. line)
    end
    Larp.Log.info(BoltOn.net(stats))
end

report_config_loadout()

-- ---- Customize prompt
-- One prompt of its own, next to the game's NPC talk prompt: the loader keeps
-- the two apart, so talk still works beside it. Nothing draws this prompt
-- until the game gives the loader a draw hook, so a player sees no prompt
-- today. That is why the mod never claims an on-screen button.
local PROMPT_LABEL = "Customize"
local PROMPT_DISTANCE = 2.5
local PROMPT_ID = nil
local EDITING = false

-- The loadout editing path. There is no draw hook, so the editor is what the
-- mod already has: the current plan from config.toml and the slot list. The
-- prompt and this function are the seam a real screen plugs into later.
function BoltOn.customize()
    EDITING = true
    Larp.Log.info(string.format(
        "customize: loadout editor open, %d items in %d slots; set a loadout in config.toml",
        #ITEMS, #SLOTS
    ))
    report_config_loadout()
    return true
end

-- True after the prompt opened the editor once.
function BoltOn.editing()
    return EDITING
end

-- The prompt token the loader gave this mod, or nil when it has no prompt.
function BoltOn.prompt_id()
    return PROMPT_ID
end

local function register_customize_prompt()
    if type(Larp.UI) ~= "table" or type(Larp.UI.prompt) ~= "function" then
        -- An older loader has no Larp.UI. That is not an error.
        Larp.Log.debug("customize prompt: Larp.UI.prompt is not available")
        return
    end
    -- A missing `ui.prompts` permission or capability is refused with nil and
    -- a code, not raised. The mod then carries on with no prompt.
    local ok, id, why = pcall(Larp.UI.prompt, {
        label = PROMPT_LABEL,
        distance = PROMPT_DISTANCE,
        on_activate = function()
            BoltOn.customize()
        end,
    })
    if not ok then
        Larp.Log.debug("customize prompt not registered: " .. tostring(id))
        return
    end
    if id == nil then
        Larp.Log.debug("customize prompt not registered: " .. tostring(why))
        return
    end
    PROMPT_ID = id
end

register_customize_prompt()

-- A clean exit and a hot reload both put every changed gun back. The
-- framework runs this on unload, and shutdown unloads every mod. A crash needs
-- nothing: the change was only in memory and is gone with the process.
--
-- The journal dies with this state, so a gun that fails here cannot be retried.
Larp.OnUnload(function()
    -- The loader drops a mod's prompts on unload too. Removing our own keeps
    -- the list clean when a reload leaves the old script alive for a moment.
    if PROMPT_ID ~= nil then
        if type(Larp.UI) == "table" and type(Larp.UI.removePrompt) == "function" then
            pcall(Larp.UI.removePrompt, PROMPT_ID)
        end
        PROMPT_ID = nil
    end
    local _, failed = BoltOn.revert_all()
    if failed > 0 then
        Larp.Log.error(string.format(
            "%d gun(s) keep the attachments until the game exits; the journal is dropped with this unload",
            failed
        ))
    end
end)
