//! The Bolt-On attachments package.
//!
//! Every check calls the shipped `main.lua` in a Lua state with a small stub
//! `Larp` API (log, config and storage only). None of them starts LarpCity,
//! and none of them needs the LarpHook runtime: this repository is the mod.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;

use mlua::Lua;
use serde_json::Value;

type Store = Rc<RefCell<HashMap<String, String>>>;

fn package_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// What the loader gates a call on. It refuses with `nil, reason` when the
/// manifest permission is off or the build lacks the capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gate {
    Allowed,
    PermissionDenied,
    Unsupported,
}

impl Gate {
    fn refusal(self, permission: &str) -> Option<String> {
        match self {
            Gate::Allowed => None,
            Gate::PermissionDenied => Some(format!(
                "PERMISSION_DENIED: the {permission} permission is off in mod.toml"
            )),
            Gate::Unsupported => Some(format!(
                "UNSUPPORTED: the {permission} capability is off for this build"
            )),
        }
    }
}

/// A prompt a mod asked to show. The same shape as `larphook_host::PromptSpec`.
#[derive(Debug, Clone, PartialEq)]
struct PromptSpec {
    label: String,
    distance: f32,
}

/// A recording prompt backend. It is the same contract as
/// `larphook_host::NullUi`: it draws nothing, lists the prompts a mod
/// registered and reports an activation when a test asks for one. The mod
/// repository cannot fetch the private loader crate in CI, so the double lives
/// here and is kept to that contract.
#[derive(Debug)]
struct NullUi {
    prompts: RefCell<Vec<(u64, PromptSpec)>>,
    activated: RefCell<Vec<u64>>,
    next: Cell<u64>,
}

impl NullUi {
    fn new() -> Self {
        Self {
            prompts: RefCell::new(Vec::new()),
            activated: RefCell::new(Vec::new()),
            next: Cell::new(1),
        }
    }

    fn add(&self, spec: PromptSpec) -> u64 {
        let handle = self.next.get();
        self.next.set(handle + 1);
        self.prompts.borrow_mut().push((handle, spec));
        handle
    }

    fn remove(&self, handle: u64) -> Result<(), String> {
        let mut prompts = self.prompts.borrow_mut();
        let Some(index) = prompts.iter().position(|(id, _)| *id == handle) else {
            return Err(format!("no prompt is registered with handle {handle}"));
        };
        prompts.remove(index);
        drop(prompts);
        self.activated
            .borrow_mut()
            .retain(|queued| *queued != handle);
        Ok(())
    }

    fn list(&self) -> Vec<(u64, PromptSpec)> {
        self.prompts.borrow().clone()
    }

    fn is_empty(&self) -> bool {
        self.prompts.borrow().is_empty()
    }

    fn activate(&self, handle: u64) -> bool {
        if !self.prompts.borrow().iter().any(|(id, _)| *id == handle) {
            return false;
        }
        self.activated.borrow_mut().push(handle);
        true
    }

    fn take_activated(&self) -> Vec<u64> {
        std::mem::take(&mut self.activated.borrow_mut())
    }
}

/// One audio call. The same shape as `larphook_host::AudioCall`.
#[derive(Debug, Clone, PartialEq)]
enum AudioCall {
    Play {
        name: String,
        volume: f32,
        looping: bool,
    },
    Stop(u64),
    SetMasterVolume(f32),
}

/// A recording audio backend. It is the same contract as
/// `larphook_host::NullAudio`: it plays nothing and records every call.
#[derive(Debug)]
struct NullAudio {
    calls: RefCell<Vec<AudioCall>>,
    playing: RefCell<Vec<(u64, String)>>,
    next: Cell<u64>,
    master: Cell<f32>,
}

impl NullAudio {
    fn new() -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            playing: RefCell::new(Vec::new()),
            next: Cell::new(1),
            master: Cell::new(1.0),
        }
    }

    fn play(&self, name: &str, volume: f32, looping: bool) -> u64 {
        let handle = self.next.get();
        self.next.set(handle + 1);
        self.calls.borrow_mut().push(AudioCall::Play {
            name: name.to_owned(),
            volume,
            looping,
        });
        self.playing.borrow_mut().push((handle, name.to_owned()));
        handle
    }

    /// Reached through `Larp.Audio.stop` in Lua.
    #[allow(dead_code)]
    fn stop(&self, handle: u64) -> Result<(), String> {
        let mut playing = self.playing.borrow_mut();
        let Some(index) = playing.iter().position(|(id, _)| *id == handle) else {
            return Err(format!("no sound is playing with handle {handle}"));
        };
        playing.remove(index);
        drop(playing);
        self.calls.borrow_mut().push(AudioCall::Stop(handle));
        Ok(())
    }

    /// Reached through `Larp.Audio.setMasterVolume` in Lua.
    #[allow(dead_code)]
    fn set_master_volume(&self, volume: f32) {
        self.master.set(volume);
        self.calls
            .borrow_mut()
            .push(AudioCall::SetMasterVolume(volume));
    }

    fn master_volume(&self) -> f32 {
        self.master.get()
    }

    fn calls(&self) -> Vec<AudioCall> {
        self.calls.borrow().clone()
    }
}

struct Harness {
    lua: Lua,
    logs: Rc<RefCell<Vec<String>>>,
    errors: Rc<RefCell<Vec<String>>>,
    index: Rc<RefCell<Option<String>>>,
    ui: Rc<NullUi>,
    audio: Rc<NullAudio>,
    /// Loader prompt token to backend handle, so a test can activate a prompt
    /// the mod registered.
    prompt_tokens: Rc<RefCell<Vec<(u64, u64)>>>,
}

impl Harness {
    fn new(storage: Store) -> Self {
        Self::with_gates(storage, Gate::Allowed, Gate::Allowed)
    }

    /// A harness whose prompt or audio calls are refused, the way the loader
    /// refuses them when the permission or the capability is off.
    fn with_gates(storage: Store, prompts: Gate, sound: Gate) -> Self {
        let lua = Lua::new();
        let logs = Rc::new(RefCell::new(Vec::new()));
        let errors = Rc::new(RefCell::new(Vec::new()));
        let ui = Rc::new(NullUi::new());
        let audio = Rc::new(NullAudio::new());
        let prompt_gate = Rc::new(Cell::new(prompts));
        let audio_gate = Rc::new(Cell::new(sound));
        let prompt_tokens: Rc<RefCell<Vec<(u64, u64)>>> = Rc::new(RefCell::new(Vec::new()));
        let next_token = Rc::new(Cell::new(1u64));
        let callbacks = lua.create_table().unwrap();
        lua.globals().set("__prompt_callbacks", callbacks).unwrap();

        let larp = lua.create_table().unwrap();
        larp.set("API_VERSION", 1).unwrap();
        larp.set("MOD_ID", "larp.bolt-on").unwrap();

        let log = lua.create_table().unwrap();
        for name in ["info", "warn", "error", "debug", "trace"] {
            let logs = Rc::clone(&logs);
            let errors = Rc::clone(&errors);
            let level = name;
            let write = lua
                .create_function(move |_, message: String| -> mlua::Result<()> {
                    if level == "error" {
                        errors.borrow_mut().push(message.clone());
                    }
                    logs.borrow_mut().push(message);
                    Ok(())
                })
                .unwrap();
            log.set(name, write).unwrap();
        }
        larp.set("Log", log).unwrap();

        let on_unload = lua
            .create_function(
                |lua, function: Option<mlua::Function>| -> mlua::Result<()> {
                    lua.globals().set("__unload", function)
                },
            )
            .unwrap();
        larp.set("OnUnload", on_unload).unwrap();

        let store = lua.create_table().unwrap();
        let read = {
            let storage = Rc::clone(&storage);
            lua.create_function(move |_, key: String| Ok(storage.borrow().get(&key).cloned()))
                .unwrap()
        };
        store.set("get", read).unwrap();
        let write = {
            let storage = Rc::clone(&storage);
            lua.create_function(
                move |_, (key, value): (String, String)| -> mlua::Result<bool> {
                    storage.borrow_mut().insert(key, value);
                    Ok(true)
                },
            )
            .unwrap()
        };
        store.set("set", write).unwrap();
        let remove = {
            let storage = Rc::clone(&storage);
            lua.create_function(move |_, key: String| -> mlua::Result<bool> {
                Ok(storage.borrow_mut().remove(&key).is_some())
            })
            .unwrap()
        };
        store.set("remove", remove).unwrap();
        larp.set("Storage", store).unwrap();

        // The loader reads package files for a mod with `assets = true`.
        let index: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let assets = lua.create_table().unwrap();
        let read_root = package_dir();
        let read_index = Rc::clone(&index);
        let read = lua
            .create_function(move |lua, name: String| -> mlua::Result<mlua::MultiValue> {
                let mut out = mlua::MultiValue::new();
                let refused = name.starts_with('/')
                    || name.contains('\\')
                    || name.contains(':')
                    || name.split('/').any(|part| part == "..");
                if refused {
                    out.push_back(mlua::Value::Nil);
                    out.push_back(mlua::Value::String(
                        lua.create_string("INVALID_ARGUMENT: path traversal refused")?,
                    ));
                    return Ok(out);
                }
                if name == "assets/models/index.json" {
                    if let Some(text) = read_index.borrow().as_ref() {
                        out.push_back(mlua::Value::String(lua.create_string(text)?));
                        return Ok(out);
                    }
                }
                match std::fs::read(read_root.join(&name)) {
                    Ok(bytes) => {
                        out.push_back(mlua::Value::String(lua.create_string(&bytes)?));
                    }
                    Err(error) => {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(mlua::Value::String(
                            lua.create_string(format!("NOT_FOUND: {error}"))?,
                        ));
                    }
                }
                Ok(out)
            })
            .unwrap();
        assets.set("read", read).unwrap();
        let size_root = package_dir();
        let size = lua
            .create_function(move |lua, name: String| -> mlua::Result<mlua::MultiValue> {
                let mut out = mlua::MultiValue::new();
                match std::fs::metadata(size_root.join(&name)) {
                    Ok(metadata) => out.push_back(mlua::Value::Integer(metadata.len() as i64)),
                    Err(error) => {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(mlua::Value::String(
                            lua.create_string(format!("NOT_FOUND: {error}"))?,
                        ));
                    }
                }
                Ok(out)
            })
            .unwrap();
        assets.set("size", size).unwrap();
        larp.set("Assets", assets).unwrap();

        // `Larp.UI` in the loader's own shape: a prompt gets a token, the
        // backend records it, and a refusal is `nil, "CODE: reason"` with no
        // Lua error. Nothing is drawn.
        let ui_table = lua.create_table().unwrap();
        {
            let backend = Rc::clone(&ui);
            let tokens = Rc::clone(&prompt_tokens);
            let next = Rc::clone(&next_token);
            let gate = Rc::clone(&prompt_gate);
            let prompt = lua
                .create_function(
                    move |lua, spec: mlua::Table| -> mlua::Result<mlua::MultiValue> {
                        let mut out = mlua::MultiValue::new();
                        if let Some(reason) = gate.get().refusal("ui.prompts") {
                            out.push_back(mlua::Value::Nil);
                            out.push_back(mlua::Value::String(lua.create_string(&reason)?));
                            return Ok(out);
                        }
                        let label: String = spec.get("label")?;
                        let label = label.trim().to_owned();
                        if label.is_empty() || label.len() > 80 {
                            return Err(mlua::Error::RuntimeError(
                                "INVALID_ARGUMENT: prompt label must be 1..=80 characters"
                                    .to_owned(),
                            ));
                        }
                        let distance: f64 = spec.get("distance")?;
                        if !distance.is_finite() || !(0.0..=50.0).contains(&distance) {
                            return Err(mlua::Error::RuntimeError(
                                "INVALID_ARGUMENT: prompt distance must be between 0 and 50"
                                    .to_owned(),
                            ));
                        }
                        let callback: mlua::Function = spec.get("on_activate")?;
                        let handle = backend.add(PromptSpec {
                            label,
                            distance: distance as f32,
                        });
                        let token = next.get();
                        next.set(token + 1);
                        let callbacks: mlua::Table = lua.globals().get("__prompt_callbacks")?;
                        callbacks.set(token, callback)?;
                        tokens.borrow_mut().push((token, handle));
                        out.push_back(mlua::Value::Integer(token as i64));
                        Ok(out)
                    },
                )
                .unwrap();
            ui_table.set("prompt", prompt).unwrap();
        }
        {
            let backend = Rc::clone(&ui);
            let tokens = Rc::clone(&prompt_tokens);
            let gate = Rc::clone(&prompt_gate);
            let remove = lua
                .create_function(move |lua, token: u64| -> mlua::Result<mlua::MultiValue> {
                    let mut out = mlua::MultiValue::new();
                    if let Some(reason) = gate.get().refusal("ui.prompts") {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(mlua::Value::String(lua.create_string(&reason)?));
                        return Ok(out);
                    }
                    let handle = tokens
                        .borrow()
                        .iter()
                        .find(|(id, _)| *id == token)
                        .map(|(_, handle)| *handle);
                    let Some(handle) = handle else {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(mlua::Value::String(lua.create_string(format!(
                            "INVALID_HANDLE: no prompt with handle {token}"
                        ))?));
                        return Ok(out);
                    };
                    tokens.borrow_mut().retain(|(id, _)| *id != token);
                    let callbacks: mlua::Table = lua.globals().get("__prompt_callbacks")?;
                    callbacks.set(token, mlua::Value::Nil)?;
                    match backend.remove(handle) {
                        Ok(()) => out.push_back(mlua::Value::Boolean(true)),
                        Err(error) => {
                            out.push_back(mlua::Value::Nil);
                            out.push_back(mlua::Value::String(
                                lua.create_string(format!("INVALID_HANDLE: {error}"))?,
                            ));
                        }
                    }
                    Ok(out)
                })
                .unwrap();
            ui_table.set("removePrompt", remove).unwrap();
        }
        {
            let backend = Rc::clone(&ui);
            let tokens = Rc::clone(&prompt_tokens);
            let list = lua
                .create_function(move |lua, ()| -> mlua::Result<mlua::Table> {
                    let table = lua.create_table()?;
                    let specs = backend.list();
                    for (index, (token, handle)) in tokens.borrow().iter().enumerate() {
                        let Some((_, spec)) = specs.iter().find(|(id, _)| id == handle) else {
                            continue;
                        };
                        let item = lua.create_table()?;
                        item.set("id", *token)?;
                        item.set("label", spec.label.as_str())?;
                        item.set("distance", spec.distance as f64)?;
                        table.set(index + 1, item)?;
                    }
                    Ok(table)
                })
                .unwrap();
            ui_table.set("prompts", list).unwrap();
        }
        larp.set("UI", ui_table).unwrap();

        // `Larp.Audio` in the loader's own shape: `play` returns a handle or
        // `nil, "CODE: reason"`. Nothing is played.
        let audio_table = lua.create_table().unwrap();
        {
            let backend = Rc::clone(&audio);
            let gate = Rc::clone(&audio_gate);
            let play = lua
                .create_function(move |lua, (name, opts): (String, Option<mlua::Table>)| {
                    let mut out = mlua::MultiValue::new();
                    if let Some(reason) = gate.get().refusal("audio") {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(mlua::Value::String(lua.create_string(&reason)?));
                        return Ok(out);
                    }
                    let mut volume = 1.0f32;
                    let mut looping = false;
                    if let Some(opts) = opts {
                        if let Some(value) = opts.get::<Option<f64>>("volume")? {
                            volume = value as f32;
                        }
                        if let Some(value) = opts.get::<Option<bool>>("looping")? {
                            looping = value;
                        }
                    }
                    let handle = backend.play(&name, volume, looping);
                    out.push_back(mlua::Value::Integer(handle as i64));
                    Ok(out)
                })
                .unwrap();
            audio_table.set("play", play).unwrap();
        }
        {
            let backend = Rc::clone(&audio);
            let gate = Rc::clone(&audio_gate);
            let stop = lua
                .create_function(move |lua, handle: u64| -> mlua::Result<mlua::MultiValue> {
                    let mut out = mlua::MultiValue::new();
                    if let Some(reason) = gate.get().refusal("audio") {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(mlua::Value::String(lua.create_string(&reason)?));
                        return Ok(out);
                    }
                    match backend.stop(handle) {
                        Ok(()) => out.push_back(mlua::Value::Boolean(true)),
                        Err(error) => {
                            out.push_back(mlua::Value::Nil);
                            out.push_back(mlua::Value::String(
                                lua.create_string(format!("INVALID_HANDLE: {error}"))?,
                            ));
                        }
                    }
                    Ok(out)
                })
                .unwrap();
            audio_table.set("stop", stop).unwrap();
        }
        {
            let backend = Rc::clone(&audio);
            let gate = Rc::clone(&audio_gate);
            let set = lua
                .create_function(move |lua, volume: f64| -> mlua::Result<mlua::MultiValue> {
                    let mut out = mlua::MultiValue::new();
                    if let Some(reason) = gate.get().refusal("audio") {
                        out.push_back(mlua::Value::Nil);
                        out.push_back(mlua::Value::String(lua.create_string(&reason)?));
                        return Ok(out);
                    }
                    if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
                        return Err(mlua::Error::RuntimeError(
                            "INVALID_ARGUMENT: master volume must be between 0 and 1".to_owned(),
                        ));
                    }
                    backend.set_master_volume(volume as f32);
                    out.push_back(mlua::Value::Boolean(true));
                    Ok(out)
                })
                .unwrap();
            audio_table.set("setMasterVolume", set).unwrap();
        }
        {
            let backend = Rc::clone(&audio);
            let master = lua
                .create_function(move |_, ()| Ok(backend.master_volume() as f64))
                .unwrap();
            audio_table.set("masterVolume", master).unwrap();
        }
        larp.set("Audio", audio_table).unwrap();

        lua.globals().set("Larp", larp).unwrap();
        Self {
            lua,
            logs,
            errors,
            index,
            ui,
            audio,
            prompt_tokens,
        }
    }

    /// Serve a chosen `index.json` instead of the shipped one.
    fn set_index(&self, text: &str) {
        *self.index.borrow_mut() = Some(text.to_owned());
    }

    fn load(&self) {
        let source = std::fs::read_to_string(package_dir().join("main.lua")).unwrap();
        self.lua
            .load(source.as_str())
            .set_name("bolt-on/main.lua")
            .exec()
            .unwrap();
    }

    fn eval(&self, code: &str) -> String {
        self.lua.load(code).eval::<String>().unwrap()
    }

    fn set_config(&self, source: &str) {
        let code = format!("Larp.Config = {source}");
        self.lua.load(code.as_str()).exec().unwrap();
    }

    fn fire_unload(&self) {
        self.lua
            .load("local callback = __unload; if callback then callback() end")
            .exec()
            .unwrap();
    }

    fn prompt_specs(&self) -> Vec<PromptSpec> {
        self.ui.list().into_iter().map(|(_, spec)| spec).collect()
    }

    fn prompt_handles(&self) -> Vec<u64> {
        self.ui
            .list()
            .into_iter()
            .map(|(handle, _)| handle)
            .collect()
    }

    /// Simulate the game activating a prompt, then run the mod's callback the
    /// way the loader does.
    fn activate_prompt(&self, handle: u64) -> usize {
        assert!(
            self.ui.activate(handle),
            "the backend knows no prompt {handle}"
        );
        self.pump_prompts()
    }

    fn pump_prompts(&self) -> usize {
        let mut ran = 0;
        for handle in self.ui.take_activated() {
            let token = self
                .prompt_tokens
                .borrow()
                .iter()
                .find(|(_, registered)| *registered == handle)
                .map(|(token, _)| *token);
            let Some(token) = token else { continue };
            let callback: mlua::Function = self
                .lua
                .load(format!("return __prompt_callbacks[{token}]"))
                .eval()
                .unwrap();
            callback.call::<()>(()).unwrap();
            ran += 1;
        }
        ran
    }
}

/// The shipped `config.toml`, as the Lua table the loader passes to the mod.
fn shipped_config() -> String {
    let text = std::fs::read_to_string(package_dir().join("config.toml")).unwrap();
    let value: toml::Value = toml::from_str(&text).unwrap();
    let family = value
        .get("family")
        .and_then(|entry| entry.as_str())
        .unwrap();
    let rounds = value
        .get("rounds")
        .and_then(|entry| entry.as_integer())
        .unwrap_or(30);
    let items = value
        .get("items")
        .and_then(|entry| entry.as_table())
        .unwrap();
    let mut entries = String::new();
    for (slot, id) in items {
        entries.push_str(&format!("{slot} = {:?}, ", id.as_str().unwrap()));
    }
    format!("{{ family = {family:?}, rounds = {rounds}, items = {{ {entries} }} }}")
}

/// The doc states the size of this suite and gives every test a table row. When
/// this test fails, fix `docs/ATTACHMENTS_MOD.md`.
#[test]
fn the_doc_lists_every_test_in_this_suite() {
    let read = |path: &str| {
        std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR")))
            .unwrap_or_else(|error| panic!("read {path}: {error}"))
    };
    let source = read("tests/bolt_on.rs");
    let doc = read("docs/ATTACHMENTS_MOD.md");

    // Each `#[test]` line names the test on the line after it.
    let names: Vec<&str> = source
        .lines()
        .zip(source.lines().skip(1))
        .filter(|(line, _)| line.trim() == "#[test]")
        .map(|(_, signature)| {
            signature
                .trim_start()
                .trim_start_matches("fn ")
                .split('(')
                .next()
                .unwrap_or_default()
        })
        .collect();

    let line = doc
        .lines()
        .find(|line| line.contains("Bolt-On suite has"))
        .expect("the doc does not state the suite size");
    assert!(
        line.contains(&format!("has {} tests", names.len())),
        "doc says `{line}`, but this file has {} tests",
        names.len()
    );
    for name in &names {
        assert!(
            doc.lines()
                .any(|row| row.starts_with(&format!("| `{name}`"))),
            "the test table has no row for `{name}`"
        );
    }
}

/// The GUI keeps its own copy of the catalogue. This test fails when that copy
/// drifts from the mod: ids, names, prices, effects, conditional effects, tags,
/// cosmetic and default flags, and the fit rules.
#[test]
fn the_gui_catalogue_matches_the_mod() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tools/bolt-on-gui/catalogue.json"
    ))
    .expect("read tools/bolt-on-gui/catalogue.json");
    let json: serde_json::Value = serde_json::from_str(&text).expect("parse the GUI catalogue");
    let items = json["items"].as_array().expect("items array");
    let count: usize = harness
        .eval("return tostring(BoltOn.count())")
        .parse()
        .expect("item count");
    assert_eq!(
        items.len(),
        count,
        "the GUI lists {} items, the mod has {count}",
        items.len()
    );

    let families = ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"];
    for item in items {
        let id = item["id"].as_str().expect("id");
        let slot = item["slot"].as_str().expect("slot");
        let out = harness.eval(&format!(
            r#"
local item = assert(BoltOn.item("{id}"))
local fits = {{}}
for _, family in ipairs({{"pistol","smg","rifle","sniper","lmg","shotgun"}}) do
    fits[#fits + 1] = tostring(BoltOn.fits("{id}", family))
end
local effects = {{}}
for key, value in pairs(item.effect) do
    effects[#effects + 1] = key .. "=" .. string.format("%.6f", value)
end
table.sort(effects)
local conditional = {{}}
if item.conditional then
    for stance, effects_in_stance in pairs(item.conditional) do
        for key, value in pairs(effects_in_stance) do
            conditional[#conditional + 1] =
                stance .. "." .. key .. "=" .. string.format("%.6f", value)
        end
    end
end
table.sort(conditional)
return table.concat({{
    item.name,
    tostring(item.price),
    table.concat(fits, ","),
    table.concat(effects, ","),
    table.concat(conditional, ","),
    table.concat(item.tags, ","),
    tostring(item.cosmetic),
    tostring(item.default),
}}, "|")
"#
        ));
        let mut parts = out.split('|');
        let name = parts.next().unwrap();
        let price: i64 = parts.next().unwrap().parse().unwrap();
        let fits: Vec<bool> = parts
            .next()
            .unwrap()
            .split(',')
            .map(|value| value == "true")
            .collect();
        let effects = parts.next().unwrap();
        let conditional = parts.next().unwrap();
        let tags = parts.next().unwrap();
        let cosmetic = parts.next().unwrap() == "true";
        let default = parts.next().unwrap() == "true";

        assert_eq!(item["name"].as_str().unwrap(), name, "{id}: name");
        assert_eq!(item["price"].as_i64().unwrap(), price, "{id}: price");
        let json_fits: Vec<bool> = families
            .iter()
            .map(|family| {
                json["families"][slot]
                    .as_array()
                    .is_some_and(|list| list.iter().any(|value| value.as_str() == Some(*family)))
            })
            .collect();
        assert_eq!(json_fits, fits, "{id}: fit rules");
        assert_eq!(effect_text(&item["effect"]), effects, "{id}: effects");
        assert_eq!(
            conditional_text(item.get("conditional")),
            conditional,
            "{id}: conditional effects"
        );
        let json_tags: Vec<&str> = item["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect();
        assert_eq!(json_tags.join(","), tags, "{id}: tags");
        assert_eq!(
            item["cosmetic"].as_bool().unwrap(),
            cosmetic,
            "{id}: cosmetic"
        );
        assert_eq!(item["default"].as_bool().unwrap(), default, "{id}: default");
    }
}

fn effect_text(value: &serde_json::Value) -> String {
    let Some(map) = value.as_object() else {
        return String::new();
    };
    let mut parts: Vec<String> = map
        .iter()
        .map(|(key, value)| format!("{key}={:.6}", value.as_f64().unwrap()))
        .collect();
    parts.sort();
    parts.join(",")
}

fn conditional_text(value: Option<&serde_json::Value>) -> String {
    let Some(map) = value.and_then(|value| value.as_object()) else {
        return String::new();
    };
    let mut parts = Vec::new();
    for (stance, inner) in map {
        for (key, value) in inner.as_object().unwrap() {
            parts.push(format!("{stance}.{key}={:.6}", value.as_f64().unwrap()));
        }
    }
    parts.sort();
    parts.join(",")
}

#[test]
fn the_shipped_models_are_read_at_start() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let logs = harness.logs.borrow();
    let lines: Vec<&String> = logs
        .iter()
        .filter(|line| line.contains("model assets: "))
        .collect();
    assert_eq!(lines.len(), 1, "one summary line only: {lines:?}");
    let line = lines[0];
    assert!(line.contains("59 models"), "{line}");
    assert!(line.contains(", 0 failed"), "{line}");
    let total: u64 = std::fs::read_dir(package_dir().join("assets/models"))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "glb"))
        .map(|entry| entry.metadata().unwrap().len())
        .sum();
    assert!(line.contains(&format!("{total} bytes")), "{line}");
}

#[test]
fn every_catalogue_item_has_a_model_and_the_index_matches() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let ids: Vec<String> = harness
        .lua
        .load(
            "local out = {} for _, item in ipairs(BoltOn.items()) do out[#out + 1] = item.id end return out",
        )
        .eval()
        .unwrap();
    assert_eq!(ids.len(), 59, "catalogue size");

    let index: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(package_dir().join("assets/models/index.json")).unwrap(),
    )
    .unwrap();
    let entries = index["models"].as_array().expect("models array");
    let mut indexed = Vec::new();
    for entry in entries {
        let id = entry["id"].as_str().expect("id").to_owned();
        let file = entry["file"].as_str().expect("file").to_owned();
        assert_eq!(file, format!("{id}.glb"), "file name must match the id");
        let path = package_dir().join("assets/models").join(&file);
        assert!(path.is_file(), "missing model for {id}: {}", path.display());
        indexed.push(id);
    }
    indexed.sort();
    let mut expected = ids;
    expected.sort();
    assert_eq!(
        indexed, expected,
        "the index must list every catalogue item once"
    );
}

#[test]
fn a_broken_index_logs_one_line_and_loads_no_models() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.set_index(r#"{"models": [{"id": "muzzle.suppressor", "file": "#);
    harness.load();
    let logs = harness.logs.borrow();
    let lines: Vec<&String> = logs
        .iter()
        .filter(|line| line.contains("model assets:"))
        .collect();
    assert_eq!(lines.len(), 1, "one line only: {lines:?}");
    assert!(lines[0].contains("malformed"), "{}", lines[0]);
    assert!(lines[0].contains("no models loaded"), "{}", lines[0]);
    assert!(
        logs.iter().any(|line| line.contains("catalogue 59 items")),
        "the mod still starts"
    );
}

#[test]
fn an_empty_index_logs_one_line_and_loads_no_models() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.set_index(r#"{"models": []}"#);
    harness.load();
    let logs = harness.logs.borrow();
    let lines: Vec<&String> = logs
        .iter()
        .filter(|line| line.contains("model assets:"))
        .collect();
    assert_eq!(lines.len(), 1, "one line only: {lines:?}");
    assert!(lines[0].contains("lists no models"), "{}", lines[0]);
    assert!(lines[0].contains("no models loaded"), "{}", lines[0]);
}

#[test]
fn a_missing_or_refused_model_is_counted_and_the_rest_load() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    let index = std::fs::read_to_string(package_dir().join("assets/models/index.json"))
        .unwrap()
        .replace(
            "\"file\": \"muzzle.suppressor.glb\"",
            "\"file\": \"missing.glb\"",
        )
        .replace(
            "\"file\": \"barrel.long.glb\"",
            "\"file\": \"../../escape.glb\"",
        );
    harness.set_index(&index);
    harness.load();
    let logs = harness.logs.borrow();
    let line = logs
        .iter()
        .find(|line| line.contains("model assets:"))
        .expect("no summary line");
    assert!(line.contains("57 models"), "{line}");
    assert!(line.contains(", 2 failed"), "{line}");
    assert!(line.contains("muzzle.suppressor"), "{line}");
    assert!(line.contains("barrel.long"), "{line}");
    assert!(line.contains("NOT_FOUND"), "{line}");
    assert!(
        logs.iter().any(|line| line.contains("catalogue 59 items")),
        "the mod still starts"
    );
}

#[test]
fn catalogue_loads() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    assert_eq!(harness.eval("return tostring(BoltOn.count())"), "59");
    assert_eq!(harness.eval("return tostring(BoltOn.self_check())"), "nil");
    assert!(harness
        .logs
        .borrow()
        .iter()
        .any(|line| line.contains("catalogue 59 items in 9 slots")));
}

#[test]
fn every_item_trades_off() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let bad = harness.eval(
        r#"
local low = { damage = true, rate = true, range = true, capacity = true, move = true }
local high = { recoil = true, spread = true, ads = true, reload = true, noise = true }
local bad = {}
for _, entry in ipairs(BoltOn.items()) do
    if not entry.default and not entry.cosmetic then
        local cost = false
        for field, delta in pairs(entry.effect) do
            if (low[field] and delta < 0) or (high[field] and delta > 0) then
                cost = true
            end
        end
        if not cost then bad[#bad + 1] = entry.id end
    end
end
return table.concat(bad, ",")
"#,
    );
    assert_eq!(bad, "", "items with no cost: {bad}");
}

#[test]
fn fit_rules() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"
local function show(id, family)
    local ok, why = BoltOn.fits(id, family)
    return tostring(ok) .. ":" .. tostring(why)
end
return table.concat({
    show("barrel.long", "pistol"),
    show("barrel.long", "rifle"),
    show("stock.heavy", "pistol"),
    show("optic.scope8x", "rifle"),
    show("ammo.ap", "shotgun"),
}, "|")
"#,
    );
    assert_eq!(
        out,
        "false:barrel.long does not fit a pistol|true:nil|false:stock.heavy does not fit a pistol|true:nil|true:nil"
    );

    let refused = harness.eval(
        r#"
local stats, why = BoltOn.plan("pistol", { barrel = "barrel.long" })
return tostring(stats) .. "|" .. tostring(why)
"#,
    );
    assert_eq!(
        refused,
        "nil|INVALID_ARGUMENT: barrel.long does not fit a pistol"
    );
}

/// A gun from the registry narrows the fit to its class: a launcher takes no
/// muzzle part, a revolver no magazine, and the refusal reads like a conflict
/// does. A family call is untouched (see `fit_rules`), and a rifle build plans
/// the same on an assault rifle as on the rifle family.
#[test]
fn a_gun_refuses_what_its_class_cannot_take() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"
local function show(id, target)
    local ok, why = BoltOn.fits(id, target)
    return tostring(ok) .. ":" .. tostring(why)
end
return table.concat({
    show("muzzle.suppressor", "hillinger-boomer"),
    show("magazine.standard", "scorpio-akulus"),
    show("muzzle.suppressor", "girardi-verro"),
    show("muzzle.suppressor", "shotgun"),
    show("optic.reddot", "hillinger-boomer"),
    show("barrel.long", "duke-556"),
}, "|")
"#,
    );
    assert_eq!(
        out,
        "false:muzzle.suppressor does not fit the Hillinger Boomer (launcher): no muzzle slot\
         |false:magazine.standard does not fit the Scorpio Akulus (revolver): no magazine slot\
         |false:muzzle.suppressor does not fit the Girardi Verro (shotgun): refused on this gun\
         |true:nil|true:nil|true:nil"
    );

    let refused = harness.eval(
        r#"
local stats, why = BoltOn.plan("hauners-h-at", { muzzle = "muzzle.oilcan" })
return tostring(stats) .. "|" .. tostring(why)
"#,
    );
    assert_eq!(
        refused,
        "nil|INVALID_ARGUMENT: muzzle.oilcan does not fit the Hauners H-AT (launcher): no muzzle slot"
    );

    let same = harness.eval(
        r#"
local loadout = {
    muzzle = "muzzle.suppressor", barrel = "barrel.long", optic = "optic.reddot",
    underbarrel = "underbarrel.angled", magazine = "magazine.extended",
    stock = "stock.heavy", ammo = "ammo.subsonic",
}
local family = BoltOn.describe(assert(BoltOn.plan("rifle", loadout, 30)))
local gun = BoltOn.describe(assert(BoltOn.plan("duke-556", loadout, 30)))
return tostring(family == gun) .. "|" .. gun
"#,
    );
    assert!(same.starts_with("true|damage 93"), "{same}");

    let unknown = harness.eval(
        r#"local stats, why = BoltOn.plan("no-such-gun", {})
return tostring(why)"#,
    );
    assert_eq!(unknown, "INVALID_ARGUMENT: unknown family no-such-gun");
}

/// `tools/bolt-on-gui/fit-fixture.json` is written from the editor's
/// `logic.js` by `node test-fit.js --write`, and `test-fit.js` fails if the
/// editor drifts from it. This test runs `main.lua` over the same fixture: every
/// gun and family against every part, and the shot sound of every case. When
/// both pass, the mod and the editor agree.
#[test]
fn the_mod_and_the_editor_agree_on_every_gun() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let text = std::fs::read_to_string(package_dir().join("tools/bolt-on-gui/fit-fixture.json"))
        .expect("read fit-fixture.json; run node tools/bolt-on-gui/test-fit.js --write");
    let fixture: Value = serde_json::from_str(&text).expect("parse fit-fixture.json");
    let items: Vec<&str> = fixture["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap())
        .collect();
    let item_list = items
        .iter()
        .map(|id| format!("{id:?}"))
        .collect::<Vec<_>>()
        .join(", ");

    let fits = fixture["fits"].as_object().unwrap();
    let guns: Vec<String> = harness
        .eval("return table.concat(BoltOn.guns(), ',')")
        .split(',')
        .map(str::to_owned)
        .collect();
    assert_eq!(guns.len(), 63, "the mod lists {} guns", guns.len());
    for gun in &guns {
        assert!(fits.contains_key(gun), "the fixture has no row for {gun}");
    }
    for (target, expected) in fits {
        let got = harness.eval(&format!(
            r#"local out = {{}}
for _, id in ipairs({{ {item_list} }}) do
    out[#out + 1] = BoltOn.fits(id, {target:?}) and "1" or "0"
end
return table.concat(out)"#
        ));
        assert_eq!(
            &got,
            expected.as_str().unwrap(),
            "{target}: the mod and the editor fit different parts"
        );
    }

    let loadouts = fixture["loadouts"].as_array().unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    for (loadout, case) in loadouts.iter().zip(cases) {
        let fields = loadout
            .as_object()
            .unwrap()
            .iter()
            .map(|(slot, id)| format!("{slot} = {:?}", id.as_str().unwrap()))
            .collect::<Vec<_>>()
            .join(", ");
        let got = harness.eval(&format!("return (BoltOn.shot_sound({{ {fields} }}))"));
        assert_eq!(got, case.as_str().unwrap(), "{loadout}: the wrong case");
    }

    let case_loadout = |case: &str| match case {
        "shot.suppressed" => "{ muzzle = \"muzzle.suppressor\" }",
        "shot.compensated" => "{ muzzle = \"muzzle.compensator\" }",
        "shot.long-barrel" => "{ barrel = \"barrel.long\" }",
        _ => "{}",
    };
    let sounds = fixture["sounds"].as_object().unwrap();
    for (target, list) in sounds {
        for expected in list.as_array().unwrap() {
            let case = expected["case"].as_str().unwrap();
            let got = harness.eval(&format!(
                r#"local s = assert(BoltOn.shot_target({target:?}, {}))
local function n(value) return string.format("%.17g", value) end
return table.concat({{ s.case, n(s.bands[1]), n(s.bands[2]), n(s.bands[3]), n(s.bands[4]),
    n(s.centroid_hz), n(s.decay_ms), tostring(s.decay_censored), n(s.level), s.basis }}, "|")"#,
                case_loadout(case)
            ));
            let parts: Vec<&str> = got.split('|').collect();
            assert_eq!(parts[0], case, "{target}: the wrong case");
            let number = |at: usize| parts[at].parse::<f64>().unwrap();
            let want = |value: &Value| value.as_f64().unwrap();
            let same = |left: f64, right: f64| (left - right).abs() <= 1e-9 * right.abs().max(1.0);
            for band in 0..4 {
                assert!(
                    same(number(1 + band), want(&expected["bands"][band])),
                    "{target} {case}: band {band} is {} in the mod, {} in the editor",
                    parts[1 + band],
                    expected["bands"][band]
                );
            }
            assert!(
                same(number(5), want(&expected["centroid_hz"])),
                "{target} {case}: centroid {got}"
            );
            assert!(
                same(number(6), want(&expected["decay_ms"])),
                "{target} {case}: decay {got}"
            );
            assert_eq!(
                parts[7],
                expected["decay_censored"].as_bool().unwrap().to_string(),
                "{target} {case}"
            );
            assert!(
                same(number(8), want(&expected["level"])),
                "{target} {case}: level {got}"
            );
            assert_eq!(
                parts[9],
                expected["basis"].as_str().unwrap(),
                "{target} {case}"
            );
        }
    }
}

/// The registry the mod carries is `assets/guns/guns.json`: the same guns, in
/// the same order, with the same class and the same sound numbers.
#[test]
fn the_gun_registry_matches_the_mod() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let text = std::fs::read_to_string(package_dir().join("assets/guns/guns.json"))
        .expect("read assets/guns/guns.json");
    let registry: Value = serde_json::from_str(&text).expect("parse guns.json");
    let guns = registry["guns"].as_array().unwrap();
    let ids: Vec<&str> = guns.iter().map(|gun| gun["id"].as_str().unwrap()).collect();
    assert_eq!(
        harness.eval("return table.concat(BoltOn.guns(), ',')"),
        ids.join(",")
    );
    for gun in guns {
        let id = gun["id"].as_str().unwrap();
        let got = harness.eval(&format!(
            r#"local g = assert(BoltOn.gun({id:?}))
return table.concat({{ g.name, g.class, tostring(g.family), g.placeholder, table.concat(g.slots, " "),
    g.basis, string.format("%.17g", g.sound.bands[1]), tostring(g.sound.centroid_hz) }}, "|")"#
        ));
        let class = &registry["classes"][gun["class"].as_str().unwrap()];
        let sound = if gun["sound"].is_null() {
            &class["sound_fallback"]
        } else {
            &gun["sound"]
        };
        let basis = if gun["sound"].is_null() {
            class["sound_fallback"]["basis"].as_str().unwrap()
        } else {
            "measured"
        };
        let slots: Vec<&str> = class["slots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|slot| slot.as_str().unwrap())
            .collect();
        let family = class["family"].as_str().unwrap_or("nil");
        let parts: Vec<&str> = got.split('|').collect();
        assert_eq!(parts[0], gun["name"].as_str().unwrap(), "{id}");
        assert_eq!(parts[1], gun["class"].as_str().unwrap(), "{id}");
        assert_eq!(parts[2], family, "{id}");
        assert_eq!(parts[3], class["placeholder"].as_str().unwrap(), "{id}");
        assert_eq!(parts[4], slots.join(" "), "{id}");
        assert_eq!(parts[5], basis, "{id}");
        let band: f64 = parts[6].parse().unwrap();
        assert!(
            (band - sound["bands"][0].as_f64().unwrap()).abs() < 1e-12,
            "{id}: {got}"
        );
        assert_eq!(
            parts[7].parse::<f64>().unwrap(),
            sound["centroid_hz"].as_f64().unwrap(),
            "{id}"
        );
    }
    assert_eq!(
        harness.eval("local g, why = BoltOn.gun('nope') return tostring(g) .. '|' .. why"),
        "nil|NOT_FOUND: no gun nope"
    );
}

/// `gun = "..."` in config.toml plans against that gun; a part the gun does not
/// take is logged as an error, like a conflict.
#[test]
fn a_config_gun_is_planned_against_that_gun() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.set_config(
        "{ family = \"rifle\", gun = \"duke-556\", rounds = 30, items = { muzzle = \"muzzle.suppressor\", optic = \"optic.reddot\" } }",
    );
    harness.load();
    {
        let logs = harness.logs.borrow();
        let line = logs
            .iter()
            .find(|line| line.contains("config loadout duke-556:"))
            .expect("no planned loadout line for the gun");
        assert!(line.contains("damage 92"), "{line}");
    }

    let refused = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    refused.set_config(
        "{ family = \"shotgun\", gun = \"girardi-verro\", items = { muzzle = \"muzzle.suppressor\" } }",
    );
    refused.load();
    let logs = refused.logs.borrow();
    assert!(
        logs.iter().any(|line| line.contains(
            "config loadout: INVALID_ARGUMENT: muzzle.suppressor does not fit the Girardi Verro (shotgun): refused on this gun"
        )),
        "{logs:?}"
    );
}

#[test]
fn conflict_rules() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"
local _, short_bipod = BoltOn.plan("rifle",
    { barrel = "barrel.short", underbarrel = "underbarrel.bipod" })
local _, drum_fold = BoltOn.plan("rifle",
    { magazine = "magazine.drum", stock = "stock.folding" })
local allowed = BoltOn.plan("rifle",
    { barrel = "barrel.long", underbarrel = "underbarrel.bipod" })
return tostring(short_bipod) .. "|" .. tostring(drum_fold) .. "|" .. tostring(allowed ~= nil)
"#,
    );
    assert_eq!(
        out,
        "INVALID_ARGUMENT: barrel.short cannot go with underbarrel.bipod|INVALID_ARGUMENT: magazine.drum cannot go with stock.folding|true"
    );
}

#[test]
fn worked_example() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"
local stats, why = BoltOn.plan("rifle", {
    muzzle = "muzzle.suppressor",
    barrel = "barrel.long",
    optic = "optic.reddot",
    underbarrel = "underbarrel.angled",
    magazine = "magazine.extended",
    stock = "stock.heavy",
    ammo = "ammo.subsonic",
}, 30)
if stats == nil then return "error: " .. tostring(why) end
return string.format("%d %d %d %d %d %d %d %d %d %s %d %d",
    stats.damage, stats.recoil, stats.spread, stats.range, stats.ads,
    stats.noise, stats.move, stats.rounds, stats.pen, tostring(stats.zoom),
    stats.price, stats.capacity)
"#,
    );
    assert_eq!(out, "93 60 92 91 117 28 79 48 1 1.2 3830 160");
}

#[test]
fn plan_rejects_unknown_item() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"
local _, missing = BoltOn.plan("rifle", { muzzle = "muzzle.nope" })
local _, bad_slot = BoltOn.plan("rifle", { scope = "optic.reddot" })
local _, wrong_slot = BoltOn.plan("rifle", { muzzle = "optic.reddot" })
local _, bad_family = BoltOn.plan("tank", {})
return table.concat({ tostring(missing), tostring(bad_slot), tostring(wrong_slot), tostring(bad_family) }, "|")
"#,
    );
    assert_eq!(
        out,
        "NOT_FOUND: no item muzzle.nope|INVALID_ARGUMENT: unknown slot scope|INVALID_ARGUMENT: optic.reddot is not a muzzle|INVALID_ARGUMENT: unknown family tank"
    );
}

#[test]
fn save_and_load() {
    let storage = Rc::new(RefCell::new(HashMap::new()));
    {
        let harness = Harness::new(Rc::clone(&storage));
        harness.load();
        let saved = harness.eval(
            r#"
local ok, why = BoltOn.save("sneaky", "rifle",
    { muzzle = "muzzle.suppressor", optic = "optic.reddot" })
return tostring(ok) .. "|" .. tostring(why)
"#,
        );
        assert_eq!(saved, "true|nil");

        let refused = harness.eval(
            r#"
local ok, why = BoltOn.save("Bad Name", "rifle", {})
return tostring(ok) .. "|" .. tostring(why)
"#,
        );
        assert!(refused.starts_with("nil|INVALID_ARGUMENT:"), "{refused}");
    }

    assert!(storage.borrow().contains_key("loadout.sneaky"));

    // A second state is a restart: the storage map is the only thing kept.
    let harness = Harness::new(Rc::clone(&storage));
    harness.load();
    let out = harness.eval(
        r#"
local family, loadout = BoltOn.load("sneaky")
if family == nil then return "error: " .. tostring(loadout) end
local stats = assert(BoltOn.plan(family, loadout))
return family .. "|" .. tostring(loadout.muzzle) .. "|" .. tostring(loadout.optic)
    .. "|" .. tostring(stats.noise)
"#,
    );
    assert_eq!(out, "rifle|muzzle.suppressor|optic.reddot|45");
}

#[test]
fn sheet_lists_each_change() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    harness.eval(
        r#"
assert(BoltOn.save("quiet", "rifle",
    { muzzle = "muzzle.suppressor", optic = "optic.reddot" }))
return "saved"
"#,
    );

    let sheet = harness.eval(r#"return BoltOn.sheet("quiet") or "error""#);
    let expected = "Bolt-On loadout quiet (rifle)\n\
        damage 92  recoil 88  spread 96  range 88\n\
        aim 98  reload 100  noise 45  move 95\n\
        zoom 1.20  pen 1  capacity 100%\n\
        price 1550\n\
        muzzle.suppressor: damage -8, recoil -12, range -12, aim +6, noise -55, move -3, price 1400\n\
        optic.reddot: spread -4, aim -8, move -2, zoom +0.20, price 150\n\
        net vs stock: damage -8, recoil -12, spread -4, range -12, aim -2, noise -55, move -5, zoom +0.20";
    assert_eq!(sheet, expected);

    let with_rounds = harness.eval(r#"return BoltOn.sheet("quiet", 30)"#);
    assert!(with_rounds.contains("rounds 30"), "{with_rounds}");
}

#[test]
fn revert_restores_the_original() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"
local base = {
    damage = 100, recoil = 100, spread = 100, range = 100, ads = 100,
    reload = 100, noise = 100, move = 100, capacity = 100, zoom = 1.0, pen = 1,
    model = "stock",
}
local function copy(source)
    local out = {}
    for key, value in pairs(source) do out[key] = value end
    return out
end
gun = copy(base)
local target = {
    read = function(_) return copy(gun) end,
    write = function(_, stats)
        gun.damage = stats.damage
        gun.recoil = stats.recoil
        gun.noise = stats.noise
        gun.ads = stats.ads
        return true
    end,
    restore = function(_, original)
        for key, value in pairs(original) do gun[key] = value end
        return true
    end,
}
assert(BoltOn.set_target(target))
assert(BoltOn.save("quiet", "rifle", { muzzle = "muzzle.suppressor" }))
local ok, why = BoltOn.apply("quiet", "gun-1")
if not ok then return "apply failed: " .. tostring(why) end
local after = gun.noise .. "|" .. gun.damage .. "|" .. BoltOn.applied()
assert(BoltOn.revert("gun-1"))
return after .. "|" .. gun.noise .. "|" .. gun.damage .. "|" .. gun.model
    .. "|" .. BoltOn.applied()
"#,
    );
    assert_eq!(out, "45|92|1|100|100|stock|0");

    let missing = harness.eval(r#"local _, why = BoltOn.revert("nope"); return tostring(why)"#);
    assert_eq!(missing, "NOT_FOUND: no attachments on nope");
}

#[test]
fn unload_reverts_every_gun() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let applied = harness.eval(
        r#"
local function copy(source)
    local out = {}
    for key, value in pairs(source) do out[key] = value end
    return out
end
local base = { noise = 100, damage = 100 }
guns = { a = copy(base), b = copy(base) }
local target = {
    read = function(id) return copy(guns[id]) end,
    write = function(id, stats) guns[id].noise = stats.noise return true end,
    restore = function(id, original) guns[id] = copy(original) return true end,
}
assert(BoltOn.set_target(target))
assert(BoltOn.save("quiet", "rifle", { muzzle = "muzzle.suppressor" }))
assert(BoltOn.apply("quiet", "a"))
assert(BoltOn.apply("quiet", "b"))
return guns.a.noise .. "|" .. guns.b.noise .. "|" .. BoltOn.applied()
"#,
    );
    assert_eq!(applied, "45|45|2");

    harness.fire_unload();
    let after =
        harness.eval(r#"return guns.a.noise .. "|" .. guns.b.noise .. "|" .. BoltOn.applied()"#);
    assert_eq!(after, "100|100|0");
}

#[test]
fn apply_writes_no_storage() {
    let storage = Rc::new(RefCell::new(HashMap::new()));
    let harness = Harness::new(Rc::clone(&storage));
    harness.load();
    harness.eval(
        r#"
local gun = { noise = 100, damage = 100 }
local target = {
    read = function(_) return { noise = gun.noise, damage = gun.damage } end,
    write = function(_, stats) gun.noise = stats.noise return true end,
    restore = function(_, original) gun.noise = original.noise return true end,
}
assert(BoltOn.set_target(target))
assert(BoltOn.save("quiet", "rifle", { muzzle = "muzzle.suppressor" }))
assert(BoltOn.apply("quiet", "gun-1"))
return "ok"
"#,
    );
    let keys: Vec<String> = storage.borrow().keys().cloned().collect();
    assert_eq!(
        keys,
        ["loadout.quiet"],
        "apply wrote extra storage: {keys:?}"
    );
}

#[test]
fn config_loadout_is_planned() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.set_config(
        "{ family = \"rifle\", rounds = 30, items = { muzzle = \"muzzle.suppressor\", optic = \"optic.reddot\" } }",
    );
    harness.load();
    let logs = harness.logs.borrow();
    let line = logs
        .iter()
        .find(|line| line.contains("config loadout rifle:"))
        .expect("no planned loadout line");
    assert!(line.contains("damage 92"), "{line}");
    assert!(line.contains("noise 45"), "{line}");
    assert!(line.contains("rounds 30"), "{line}");
}

#[test]
fn config_loadout_shows_each_change() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.set_config(
        "{ family = \"rifle\", items = { muzzle = \"muzzle.suppressor\", optic = \"optic.reddot\" } }",
    );
    harness.load();
    let logs = harness.logs.borrow();
    let changes: Vec<&String> = logs
        .iter()
        .filter(|line| line.contains("change ") || line.contains("net vs stock: "))
        .collect();
    assert_eq!(changes.len(), 3, "{logs:?}");
    assert!(
        changes[0]
            .contains("change muzzle.suppressor: damage -8, recoil -12, range -12, aim +6, noise -55, move -3, price 1400"),
        "{}",
        changes[0]
    );
    assert!(
        changes[1]
            .contains("change optic.reddot: spread -4, aim -8, move -2, zoom +0.20, price 150"),
        "{}",
        changes[1]
    );
    assert!(
        changes[2].contains(
            "net vs stock: damage -8, recoil -12, spread -4, range -12, aim -2, noise -55, move -5, zoom +0.20"
        ),
        "{}",
        changes[2]
    );
}

#[test]
fn config_loadout_reports_a_bad_item() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.set_config("{ family = \"rifle\", items = { muzzle = \"muzzle.nope\" } }");
    harness.load();
    let logs = harness.logs.borrow();
    assert!(
        logs.iter()
            .any(|line| line.contains("config loadout: NOT_FOUND: no item muzzle.nope")),
        "{logs:?}"
    );
}

#[test]
fn the_shipped_config_prints_a_plan() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.set_config(&shipped_config());
    harness.load();
    let logs = harness.logs.borrow();
    let log = logs.join("\n");
    assert!(log.contains("config loadout rifle:"), "{log}");
    for part in [
        "change muzzle.suppressor: damage -8, recoil -12, range -12, aim +6, noise -55, move -3, price 1400",
        "change barrel.long: damage +6, range +18, aim +10, noise +8, move -4, price 900",
        "change optic.reddot: spread -4, aim -8, move -2, zoom +0.20, price 150",
        "change underbarrel.angled: recoil -8, spread -4, aim -5, move -2, price 250",
        "change magazine.extended: reload +12, capacity +60, move -2, price 380",
        "change stock.heavy: recoil -20, aim +14, move -8, price 550",
        "change ammo.subsonic: damage -5, range -15, noise -25, price 200",
        "net vs stock: damage -7, recoil -40, spread -8, range -9, aim +17, reload +12, noise -72, capacity +60, move -21, zoom +0.20",
        "damage 93",
        "recoil 60",
        "spread 92",
        "range 91",
        "aim 117",
        "noise 28",
        "move 79",
        "capacity 160",
        "rounds 48",
        "price 3830",
    ] {
        assert!(log.contains(part), "{part} is missing from the log:\n{log}");
    }
}

#[test]
fn a_failed_restore_stays_for_a_retry() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"
tries = 0
gun = { noise = 100 }
local target = {
    read = function(_) return { noise = gun.noise } end,
    write = function(_, stats) gun.noise = stats.noise return true end,
    restore = function(_, original)
        tries = tries + 1
        if tries == 1 then return nil, "busy" end
        gun.noise = original.noise
        return true
    end,
}
assert(BoltOn.set_target(target))
assert(BoltOn.save("quiet", "rifle", { muzzle = "muzzle.suppressor" }))
assert(BoltOn.apply("quiet", "gun-1"))
local first, first_failed = BoltOn.revert_all()
local left = BoltOn.applied()
local second = BoltOn.revert_all()
return first .. "|" .. first_failed .. "|" .. left .. "|" .. second .. "|" .. gun.noise
"#,
    );
    assert_eq!(out, "0|1|1|1|100");
}

#[test]
fn hot_reload_puts_the_guns_back() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let applied = harness.eval(
        r#"
gun = { noise = 100, damage = 100 }
local target = {
    read = function(_) return { noise = gun.noise, damage = gun.damage } end,
    write = function(_, stats) gun.noise = stats.noise return true end,
    restore = function(_, original) gun.noise = original.noise return true end,
}
assert(BoltOn.set_target(target))
assert(BoltOn.save("quiet", "rifle", { muzzle = "muzzle.suppressor" }))
assert(BoltOn.apply("quiet", "gun-1"))
return gun.noise .. "|" .. BoltOn.applied()
"#,
    );
    assert_eq!(applied, "45|1");

    harness.fire_unload();
    let after = harness.eval(r#"return gun.noise .. "|" .. BoltOn.applied()"#);
    assert_eq!(after, "100|0");
}

#[test]
fn applier_is_unsupported() {
    let storage = Rc::new(RefCell::new(HashMap::new()));
    let harness = Harness::new(Rc::clone(&storage));
    harness.load();
    let before = storage.borrow().clone();
    let out = harness.eval(
        r#"
local ok, why = BoltOn.apply("sneaky")
return tostring(ok) .. "|" .. tostring(why)
"#,
    );
    assert_eq!(out, "nil|UNSUPPORTED: no verified weapon interface");
    assert_eq!(*storage.borrow(), before);
}

// ---- The Customize prompt and the shot sound

#[test]
fn the_customize_prompt_is_its_own_prompt() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    assert_eq!(
        harness.prompt_specs(),
        [PromptSpec {
            label: "Customize".to_owned(),
            distance: 2.5,
        }],
        "one prompt, with its own label and distance"
    );
    let token: i64 = harness
        .lua
        .load("return BoltOn.prompt_id()")
        .eval()
        .unwrap();
    assert!(token > 0, "the loader gave a prompt token: {token}");

    // The game's NPC talk prompt is a second prompt. It still registers, and it
    // stays when the mod takes its own prompt away.
    harness
        .lua
        .load(
            r#"return Larp.UI.prompt({
                label = "Talk",
                distance = 2.0,
                on_activate = function() Larp.Log.info("talked") end,
            })"#,
        )
        .exec()
        .unwrap();
    assert_eq!(
        harness.prompt_specs().len(),
        2,
        "talk and customize live side by side"
    );
    assert_eq!(
        harness.eval(&format!("return tostring(Larp.UI.removePrompt({token}))")),
        "true"
    );
    assert_eq!(
        harness.prompt_specs(),
        [PromptSpec {
            label: "Talk".to_owned(),
            distance: 2.0,
        }]
    );
}

#[test]
fn activating_the_customize_prompt_opens_the_editor() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let handle = harness.prompt_handles()[0];
    assert_eq!(harness.activate_prompt(handle), 1, "one callback runs");
    assert!(
        harness
            .logs
            .borrow()
            .iter()
            .any(|line| line.contains("customize: loadout editor open")),
        "the prompt opened the editing path: {:?}",
        harness.logs.borrow()
    );
    assert_eq!(harness.eval("return tostring(BoltOn.editing())"), "true");
    assert!(
        harness.errors.borrow().is_empty(),
        "{:?}",
        harness.errors.borrow()
    );
}

#[test]
fn unloading_removes_the_customize_prompt() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    assert_eq!(harness.prompt_specs().len(), 1);
    harness.fire_unload();
    assert!(
        harness.ui.is_empty(),
        "the unload leaves no prompt: {:?}",
        harness.prompt_specs()
    );
    assert_eq!(harness.eval("return tostring(BoltOn.prompt_id())"), "nil");
}

#[test]
fn a_fitted_suppressor_picks_the_suppressed_sound() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"
local cases = {
    { muzzle = "muzzle.suppressor" },
    { muzzle = "muzzle.oilcan" },
    { muzzle = "muzzle.compensator" },
    { muzzle = "muzzle.brake" },
    { muzzle = "muzzle.flashhider" },
    { barrel = "barrel.long" },
    {},
    { muzzle = "muzzle.suppressor", barrel = "barrel.long" },
    { muzzle = "muzzle.none", barrel = "barrel.none" },
}
local lines = {}
for _, loadout in ipairs(cases) do
    local id, file = BoltOn.shot_sound(loadout)
    lines[#lines + 1] = id .. "|" .. tostring(file)
end
return table.concat(lines, ",")
"#,
    );
    let expected = [
        "shot.suppressed",
        "shot.suppressed",
        "shot.compensated",
        "shot.compensated",
        "shot.plain",
        "shot.long-barrel",
        "shot.plain",
        "shot.suppressed",
        "shot.plain",
    ];
    let index_files = model_index_files_at("assets/sounds/index.json", "sounds");
    let actual: Vec<(&str, &str)> = out
        .split(',')
        .map(|pair| pair.split_once('|').expect("id|file"))
        .collect();
    assert_eq!(actual.len(), expected.len(), "{out}");
    for (pair, sound) in actual.iter().zip(expected) {
        assert_eq!(pair.0, sound, "the wrong sound for a fitted part");
        // The index lists three files per case, so the mod may use any of them.
        let case_files: Vec<&str> = index_files
            .iter()
            .filter(|(id, _)| id.rsplit_once('.').map(|(case, _)| case) == Some(sound))
            .map(|(_, file)| file.as_str())
            .collect();
        assert!(
            !case_files.is_empty(),
            "{sound}: the index lists no file for this case"
        );
        let name = pair
            .1
            .strip_prefix("assets/sounds/")
            .expect("a package path");
        assert!(
            case_files.contains(&name),
            "{sound}: the mod asked for {name}, which is not one of {case_files:?}"
        );
    }
}

#[test]
fn a_shot_is_requested_through_the_audio_host() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    let out = harness.eval(
        r#"local handle, why = BoltOn.fire({ muzzle = "muzzle.suppressor" })
return tostring(handle ~= nil) .. "|" .. tostring(why)"#,
    );
    assert_eq!(out, "true|nil", "the shot asked the host for its sound");
    assert_eq!(
        harness.audio.calls(),
        [AudioCall::Play {
            name: "assets/sounds/shot.suppressed.1.wav".to_owned(),
            volume: 1.0,
            looping: false,
        }],
        "one play request, at the default volume, not looping"
    );
    assert!(
        (harness.audio.master_volume() - 1.0).abs() < f32::EPSILON,
        "the master volume stays where the player left it"
    );
}

/// Each shot asks for the next variant of its case, and the fourth wraps back
/// to the first, so a burst of fire does not repeat one file.
#[test]
fn repeated_shots_cycle_through_the_variants() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    for shot in 1..=4 {
        let out = harness.eval(
            r#"local handle, why = BoltOn.fire({ muzzle = "muzzle.suppressor" })
return tostring(handle ~= nil) .. "|" .. tostring(why)"#,
        );
        assert_eq!(out, "true|nil", "shot {shot} asked the host for its sound");
    }
    let names: Vec<String> = harness
        .audio
        .calls()
        .iter()
        .map(|call| match call {
            AudioCall::Play { name, .. } => name.clone(),
            other => panic!("a shot must only play a sound, got {other:?}"),
        })
        .collect();
    assert_eq!(
        names,
        [
            "assets/sounds/shot.suppressed.1.wav",
            "assets/sounds/shot.suppressed.2.wav",
            "assets/sounds/shot.suppressed.3.wav",
            "assets/sounds/shot.suppressed.1.wav",
        ],
        "four shots use the three variants, then wrap around"
    );
    assert!(
        (harness.audio.master_volume() - 1.0).abs() < f32::EPSILON,
        "the master volume stays where the player left it"
    );
    assert!(
        harness.errors.borrow().is_empty(),
        "{:?}",
        harness.errors.borrow()
    );
}

#[test]
fn a_missing_prompt_permission_registers_nothing() {
    for gate in [Gate::PermissionDenied, Gate::Unsupported] {
        let harness =
            Harness::with_gates(Rc::new(RefCell::new(HashMap::new())), gate, Gate::Allowed);
        harness.load();
        assert!(harness.ui.is_empty(), "{gate:?}: no prompt is registered");
        assert_eq!(harness.eval("return tostring(BoltOn.prompt_id())"), "nil");
        assert!(
            harness.errors.borrow().is_empty(),
            "{gate:?}: no error reaches the game: {:?}",
            harness.errors.borrow()
        );
        assert!(
            harness
                .logs
                .borrow()
                .iter()
                .any(|line| line.contains("catalogue 59 items")),
            "{gate:?}: the mod still starts"
        );
    }
}

#[test]
fn a_missing_audio_permission_means_no_request_and_no_error() {
    for (gate, prefix) in [
        (Gate::PermissionDenied, "nil|PERMISSION_DENIED:"),
        (Gate::Unsupported, "nil|UNSUPPORTED:"),
    ] {
        let harness =
            Harness::with_gates(Rc::new(RefCell::new(HashMap::new())), Gate::Allowed, gate);
        harness.load();
        let out = harness.eval(
            r#"local handle, why = BoltOn.fire({ muzzle = "muzzle.suppressor" })
return tostring(handle) .. "|" .. tostring(why)"#,
        );
        assert!(out.starts_with(prefix), "{gate:?}: {out}");
        assert!(
            harness.audio.calls().is_empty(),
            "{gate:?}: no request reaches the host"
        );
        assert!(
            harness.errors.borrow().is_empty(),
            "{gate:?}: nothing is thrown or logged as an error"
        );
    }
}

// ---- The all-parts proof

/// The stock gun every plan starts from. `logic.js` holds the same table.
const BASE: [(&str, f64); 12] = [
    ("damage", 100.0),
    ("rate", 100.0),
    ("recoil", 100.0),
    ("spread", 100.0),
    ("range", 100.0),
    ("ads", 100.0),
    ("reload", 100.0),
    ("noise", 100.0),
    ("capacity", 100.0),
    ("move", 100.0),
    ("zoom", 1.0),
    ("pen", 1.0),
];

const STAT_FIELDS: [&str; 12] = [
    "damage", "rate", "recoil", "spread", "range", "ads", "reload", "noise", "capacity", "move",
    "zoom", "pen",
];

/// Lua reads a plan back as `field=value` pairs, so the test compares every
/// number without a second catalogue in Rust.
const READ_STATS: &str = r#"local fields = { "damage", "rate", "recoil", "spread", "range", "ads", "reload", "noise", "capacity", "move", "zoom", "pen", "price", "rounds" }
local out = {}
for _, field in ipairs(fields) do
    if stats[field] ~= nil then
        out[#out + 1] = field .. "=" .. string.format("%.6f", stats[field])
    end
end
return table.concat(out, ",")"#;

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-6
}

fn absolute(field: &str) -> bool {
    field == "zoom" || field == "pen"
}

fn parse_pairs(text: &str) -> BTreeMap<String, f64> {
    text.split(',')
        .filter_map(|part| part.split_once('='))
        .map(|(key, value)| {
            (
                key.to_owned(),
                value
                    .parse::<f64>()
                    .unwrap_or_else(|error| panic!("{key}: {error}")),
            )
        })
        .collect()
}

fn item_effects(value: &Value) -> BTreeMap<String, f64> {
    value
        .as_object()
        .map(|map| {
            map.iter()
                .map(|(key, value)| (key.clone(), value.as_f64().expect("a number")))
                .collect()
        })
        .unwrap_or_default()
}

/// The editor's plan: the stock numbers, then each fitted effect, with zoom and
/// pen absolute. `logic.js` does the same, and `test-logic.js` checks that its
/// compare numbers equal its own plan.
fn editor_plan(effects: &[&BTreeMap<String, f64>], rounds: Option<f64>) -> BTreeMap<String, f64> {
    let mut stats: BTreeMap<String, f64> = BASE
        .iter()
        .map(|(name, value)| ((*name).to_owned(), *value))
        .collect();
    for effect in effects {
        for (field, value) in *effect {
            if absolute(field) {
                stats.insert(field.clone(), *value);
            } else {
                *stats.get_mut(field).expect("a known field") += *value;
            }
        }
    }
    if let Some(rounds) = rounds {
        let capacity = stats["capacity"];
        stats.insert(
            "rounds".to_owned(),
            (rounds * capacity / 100.0).floor().max(1.0),
        );
    }
    stats
}

/// The items of the shipped `config.toml`.
fn shipped_items() -> Vec<(String, String)> {
    let text =
        std::fs::read_to_string(package_dir().join("config.toml")).expect("read config.toml");
    let value: toml::Value = toml::from_str(&text).expect("parse config.toml");
    let items = value
        .get("items")
        .and_then(|entry| entry.as_table())
        .expect("an items table");
    items
        .iter()
        .map(|(slot, id)| (slot.clone(), id.as_str().expect("an item id").to_owned()))
        .collect()
}

/// `id` to `file` from an asset index, which is the only part of it a test
/// needs.
fn model_index_files_at(path: &str, key: &str) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(package_dir().join(path))
        .unwrap_or_else(|error| panic!("read {path}: {error}"));
    let json: Value =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("parse {path}: {error}"));
    json[key]
        .as_array()
        .unwrap_or_else(|| panic!("{path} has no {key} array"))
        .iter()
        .map(|entry| {
            (
                entry["id"].as_str().expect("an id").to_owned(),
                entry["file"].as_str().expect("a file").to_owned(),
            )
        })
        .collect()
}

fn model_index_files() -> BTreeMap<String, String> {
    model_index_files_at("assets/models/index.json", "models")
}

/// Every part, against the editor's catalogue and the model index, then every
/// part on the shipped rifle. A mismatch names the item and the field.
#[test]
fn every_part_agrees_with_the_editor_and_the_models() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();

    let catalogue: Value = serde_json::from_str(
        &std::fs::read_to_string(package_dir().join("tools/bolt-on-gui/catalogue.json"))
            .expect("read the editor catalogue"),
    )
    .expect("parse the editor catalogue");
    let editor_items: BTreeMap<String, Value> = catalogue["items"]
        .as_array()
        .expect("an items array")
        .iter()
        .map(|item| (item["id"].as_str().expect("an id").to_owned(), item.clone()))
        .collect();
    assert_eq!(
        editor_items.len(),
        59,
        "the editor catalogue lists {} items",
        editor_items.len()
    );
    let editor_effects: BTreeMap<String, BTreeMap<String, f64>> = editor_items
        .iter()
        .map(|(id, item)| (id.clone(), item_effects(&item["effect"])))
        .collect();
    let editor_prices: BTreeMap<String, f64> = editor_items
        .iter()
        .map(|(id, item)| (id.clone(), item["price"].as_f64().expect("a price")))
        .collect();
    let index_files = model_index_files();
    let mut comparisons = 0usize;

    // ---- 1. Every item: the mod's effect, the editor's effect and the model.
    let items_text = harness.eval(
        r#"
local lines = {}
for _, entry in ipairs(BoltOn.items()) do
    local effects = {}
    for field, value in pairs(entry.effect) do
        effects[#effects + 1] = field .. "=" .. string.format("%.6f", value)
    end
    table.sort(effects)
    lines[#lines + 1] = entry.id .. "|" .. entry.slot .. "|" .. table.concat(effects, ",")
end
return table.concat(lines, "\n")
"#,
    );
    let mut mod_slots: BTreeMap<String, String> = BTreeMap::new();
    let mut mod_effects: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    for line in items_text.lines() {
        let mut parts = line.split('|');
        let id = parts.next().expect("an id").to_owned();
        let slot = parts.next().expect("a slot").to_owned();
        mod_effects.insert(id.clone(), parse_pairs(parts.next().expect("effects")));
        mod_slots.insert(id, slot);
    }
    assert_eq!(
        mod_slots.len(),
        59,
        "the mod lists {} items",
        mod_slots.len()
    );

    for (id, slot) in &mod_slots {
        let mod_effect = &mod_effects[id];
        let editor_item = editor_items
            .get(id)
            .unwrap_or_else(|| panic!("{id}: the editor catalogue has no such item"));
        let editor_effect = &editor_effects[id];
        comparisons += 1;
        assert_eq!(
            editor_item["slot"].as_str().expect("a slot"),
            slot.as_str(),
            "{id}: slot: the editor says {}, the mod says {slot}",
            editor_item["slot"]
        );

        let fields: BTreeSet<&String> = mod_effect.keys().chain(editor_effect.keys()).collect();
        for field in fields {
            comparisons += 1;
            match (mod_effect.get(field), editor_effect.get(field)) {
                (Some(left), Some(right)) => assert!(
                    close(*left, *right),
                    "{id}: {field}: the mod effect is {left}, the editor effect is {right}"
                ),
                _ => panic!(
                    "{id}: {field}: the mod has {:?}, the editor has {:?}",
                    mod_effect.get(field),
                    editor_effect.get(field)
                ),
            }
        }

        // The mod's own plan for that one part, against the editor's numbers.
        let planned = parse_pairs(&harness.eval(
            &(format!("local stats = assert(BoltOn.plan(\"rifle\", {{ {slot} = \"{id}\" }}))\n")
                + READ_STATS),
        ));
        for (field, base) in BASE {
            let expected = match editor_effect.get(field) {
                Some(value) if absolute(field) => *value,
                Some(value) => base + value,
                None => base,
            };
            comparisons += 1;
            let actual = planned[field];
            assert!(
                close(actual, expected),
                "{id}: {field}: the mod plans {actual}, the editor catalogue says {expected}"
            );
        }
        comparisons += 1;
        assert!(
            close(planned["price"], editor_prices[id]),
            "{id}: price: the mod plans {}, the editor says {}",
            planned["price"],
            editor_prices[id]
        );

        comparisons += 1;
        let file = index_files
            .get(id)
            .unwrap_or_else(|| panic!("{id}: the model index has no entry"));
        assert_eq!(
            file,
            &format!("{id}.glb"),
            "{id}: model index file: the index says {file}"
        );
        comparisons += 1;
        let prefix = id.split('.').next().unwrap_or_default();
        assert_eq!(
            prefix,
            slot.as_str(),
            "{id}: model index id: it names slot {prefix}, the mod says {slot}"
        );
        comparisons += 1;
        let path = package_dir().join("assets/models").join(file);
        assert!(
            path.is_file(),
            "{id}: model index file: {} is missing",
            path.display()
        );
    }
    for id in index_files.keys() {
        comparisons += 1;
        assert!(
            mod_slots.contains_key(id),
            "{id}: the model index lists an item the mod does not have"
        );
    }

    // ---- 2. The fit rules, both ways, for every family and slot.
    let fits_text = harness.eval(
        r#"
local lines = {}
for _, family in ipairs({ "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" }) do
    for _, entry in ipairs(BoltOn.items()) do
        lines[#lines + 1] = family .. "|" .. entry.id .. "|" .. tostring(BoltOn.fits(entry.id, family))
    end
end
return table.concat(lines, "\n")
"#,
    );
    let mut mod_fits: BTreeMap<String, bool> = BTreeMap::new();
    for line in fits_text.lines() {
        let mut parts = line.split('|');
        let family = parts.next().expect("a family");
        let id = parts.next().expect("an id");
        mod_fits.insert(format!("{family}|{id}"), parts.next() == Some("true"));
    }
    let slots: BTreeSet<String> = mod_slots.values().cloned().collect();
    assert_eq!(slots.len(), 9, "nine slots");
    let mut fit_pairs = 0usize;
    for family in ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"] {
        for slot in &slots {
            let accepted: BTreeSet<&String> = mod_slots
                .iter()
                .filter(|(_, item_slot)| *item_slot == slot)
                .filter(|(id, _)| *mod_fits.get(&format!("{family}|{id}")).unwrap_or(&false))
                .map(|(id, _)| id)
                .collect();
            let editor_offers_this_slot = slot.as_str();
            let offers_family = catalogue["families"][editor_offers_this_slot]
                .as_array()
                .is_some_and(|list| list.iter().any(|value| value.as_str() == Some(family)));
            let offered: BTreeSet<&String> = if offers_family {
                mod_slots
                    .iter()
                    .filter(|(_, item_slot)| *item_slot == slot)
                    .map(|(id, _)| id)
                    .collect()
            } else {
                BTreeSet::new()
            };
            fit_pairs += 1;
            assert_eq!(
                accepted, offered,
                "{family}/{slot}: the mod accepts {accepted:?}, the editor offers {offered:?}"
            );
        }
    }

    // ---- 3. Both conflicts: named the same, and refused by the mod.
    let mod_conflicts = harness.eval(
        r#"local lines = {}
for _, pair in ipairs(BoltOn.conflicts()) do
    lines[#lines + 1] = pair.a .. "+" .. pair.b
end
return table.concat(lines, ",")"#,
    );
    let editor_conflicts: Vec<String> = catalogue["conflicts"]
        .as_array()
        .expect("a conflicts array")
        .iter()
        .map(|pair| {
            format!(
                "{}+{}",
                pair["a"].as_str().expect("a"),
                pair["b"].as_str().expect("b")
            )
        })
        .collect();
    comparisons += 1;
    assert_eq!(
        mod_conflicts,
        editor_conflicts.join(","),
        "the mod and the editor must refuse the same pairs"
    );
    for pair in &editor_conflicts {
        let (left, right) = pair.split_once('+').expect("a+b");
        let left_slot = left.split('.').next().expect("a slot");
        let right_slot = right.split('.').next().expect("a slot");
        let out = harness.eval(&format!(
            "local stats, why = BoltOn.plan(\"rifle\", {{ {left_slot} = \"{left}\", {right_slot} = \"{right}\" }})\nreturn tostring(stats) .. \"|\" .. tostring(why)"
        ));
        comparisons += 1;
        assert_eq!(
            out,
            format!("nil|INVALID_ARGUMENT: {left} cannot go with {right}"),
            "the mod must refuse {pair}"
        );
    }

    // ---- 4. Every part, one at a time, on the shipped rifle.
    let shipped: BTreeMap<String, String> = shipped_items().into_iter().collect();
    assert_eq!(shipped.len(), 7, "the shipped rifle fits seven parts");
    let mut rifle_cases = 0usize;
    for (id, slot) in &mod_slots {
        let mut items = shipped.clone();
        items.insert(slot.clone(), id.clone());
        let literal = items
            .iter()
            .map(|(slot, item)| format!("{slot} = \"{item}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let planned = parse_pairs(&harness.eval(
            &(format!("local stats = assert(BoltOn.plan(\"rifle\", {{ {literal} }}, 30))\n")
                + READ_STATS),
        ));
        let effects: Vec<&BTreeMap<String, f64>> = items
            .values()
            .map(|chosen| editor_effects.get(chosen).expect("a known item"))
            .collect();
        let expected = editor_plan(&effects, Some(30.0));
        rifle_cases += 1;
        for field in STAT_FIELDS.iter().chain(["rounds"].iter()) {
            comparisons += 1;
            let actual = planned[*field];
            let wanted = expected[*field];
            assert!(
                close(actual, wanted),
                "{id} on the shipped rifle: {field}: the mod plans {actual}, the editor says {wanted}"
            );
        }
        comparisons += 1;
        let price: f64 = items.values().map(|chosen| editor_prices[chosen]).sum();
        assert!(
            close(planned["price"], price),
            "{id} on the shipped rifle: price: the mod plans {}, the editor says {price}",
            planned["price"]
        );
    }

    println!(
        "all-parts proof: {items} items, {fit_pairs} family/slot pairs, {conflicts} conflicts, \
         {rifle_cases} rifle cases, {comparisons} comparisons",
        items = mod_slots.len(),
        conflicts = editor_conflicts.len()
    );
}
