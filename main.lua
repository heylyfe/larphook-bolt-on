-- Bolt-On: gun attachments for LarpCity.
-- Phase A1: catalogue, fit rules, planner and loadout storage.
--
-- The Lua sandbox has no file access and no `require`, so the catalogue lives
-- in this file. Every number is a percent change against the unmodified gun;
-- zoom and pen are absolute. Nothing here touches the game: BoltOn.apply
-- returns UNSUPPORTED until a verified weapon interface exists.
--
-- Two loader APIs merged for this version: Larp.UI.prompt registers a prompt,
-- and Larp.Audio asks for a sound. Both backends record the call and do
-- nothing else: the game has no draw hook and no audio hook yet, so a player
-- sees no prompt and hears no shot. The mod never pretends otherwise.

BoltOn = {}

local SLOTS = {
    "muzzle", "barrel", "optic", "underbarrel", "magazine",
    "stock", "ammo", "charm", "paint",
}

local FAMILIES = {
    muzzle = { "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" },
    barrel = { "smg", "rifle", "sniper", "lmg" },
    optic = { "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" },
    underbarrel = { "smg", "rifle", "sniper", "lmg" },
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

function BoltOn.fits(id, family)
    local entry = BY_ID[id]
    if entry == nil then
        return false, "no item " .. tostring(id)
    end
    for _, name in ipairs(FAMILIES[entry.slot]) do
        if name == family then
            return true
        end
    end
    return false, entry.id .. " does not fit a " .. tostring(family)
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
-- `shot.plain.3`. The case is the id without its last dot and number, so the
-- four ids below are the four cases.
local SOUND_SUPPRESSED = "shot.suppressed"
local SOUND_COMPENSATED = "shot.compensated"
local SOUND_LONG_BARREL = "shot.long-barrel"
local SOUND_PLAIN = "shot.plain"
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

-- Which sound a shot makes: a suppressor first, then a compensator or a brake,
-- then the long barrel, then the plain shot. A muzzle part the index does not
-- name, such as the flash hider, keeps the plain shot.
local function shot_sound_id(loadout)
    local muzzle = nil
    local barrel = nil
    if type(loadout) == "table" then
        muzzle = loadout.muzzle
        barrel = loadout.barrel
    end
    if muzzle == "muzzle.suppressor" or muzzle == "muzzle.oilcan" then
        return SOUND_SUPPRESSED
    end
    if muzzle == "muzzle.compensator" or muzzle == "muzzle.brake" then
        return SOUND_COMPENSATED
    end
    if barrel == "barrel.long" then
        return SOUND_LONG_BARREL
    end
    return SOUND_PLAIN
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
function BoltOn.fire(loadout)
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
    Larp.Log.debug("shot sound " .. id)
    return handle
end

-- ---- Planner

function BoltOn.plan(family, loadout, rounds, stance)
    if type(family) ~= "string" or not KNOWN_FAMILY[family] then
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
    if type(config) ~= "table" or config.family == nil then
        Larp.Log.info("no loadout in config.toml: set family and an [items] table")
        return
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

    local stats, why = BoltOn.plan(config.family, loadout, config.rounds)
    if stats == nil then
        Larp.Log.error("config loadout: " .. why)
        return
    end
    Larp.Log.info("config loadout " .. tostring(config.family) .. ": " .. BoltOn.describe(stats))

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
