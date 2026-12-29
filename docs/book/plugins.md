# Plugins & Extensions

`toxi-plugin` lets an application tell pluggable pieces of code when things
happen. A plugin is any type that implements the `Plugin` trait. It gets
lifecycle calls (load, enable, startup, shutdown and so on) and a `hook`
call whenever your app fires a `PluginHook`, and it answers each hook with
a `HookResult`. Plugins can be compiled into the app or loaded at runtime
from shared libraries.

A plugin is not handed the router, a request or a response. It cannot add
routes or middleware. Your code fires hooks where events happen and decides
what to do with the answers.

## Enabling it

Through the facade:

```toml
[dependencies]
toxi = { version = "4", features = ["plugin"] }
toxi-plugin = "4"
async-trait = "0.1"
tokio = { version = "1", features = ["full"] }
```

`features = ["full"]` includes `plugin` too. The facade's prelude brings in
`Plugin`, `PluginManager` and `PluginInfo`, but not the hook types or the
loader, so add `toxi-plugin` itself and import from `toxi_plugin`. The crate
has no feature flags; shared library loading is always built. You need
`async-trait` to implement the trait.

## A whole program

Write a plugin, register it, switch it on, fire a hook, shut down:

```rust
use std::sync::Arc;
use toxi_plugin::{HookResult, Plugin, PluginConfig, PluginHook, PluginInfo, PluginManager};

struct Audit;

#[async_trait::async_trait]
impl Plugin for Audit {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("audit", "Audit", "1.0.0", "logs deletes", "you")
    }

    async fn on_startup(&self) -> toxi::Result<()> {
        println!("audit is up");
        Ok(())
    }

    async fn hook(&self, hook: PluginHook) -> HookResult {
        if let PluginHook::OnModelDelete { model, id } = hook {
            println!("deleted {model} {id}");
        }
        HookResult::Continue
    }
}

#[tokio::main]
async fn main() -> toxi::Result<()> {
    let mut manager = PluginManager::new(PluginConfig {
        enabled_plugins: vec!["audit".into()],
        ..Default::default()
    });
    manager.register_plugin(Arc::new(Audit))?;

    manager.initialize().await?; // on_load, then enables "audit"
    manager.startup().await?;

    let result = manager
        .execute_hook(PluginHook::OnModelDelete { model: "user".into(), id: "7".into() })
        .await?;
    assert!(matches!(result, HookResult::Continue));

    manager.shutdown().await?;
    Ok(())
}
```

The pieces:

| Type | What it is |
|---|---|
| `Plugin` | The trait. Only `info` is required. |
| `PluginInfo` | Id, name, version and other metadata a plugin reports. |
| `PluginManager` | Holds the plugins, which of them are on, and fires hooks at them. |
| `PluginConfig` | Which ids `initialize` switches on, plus a directory path for you. |
| `PluginHook` | The event being fired. |
| `HookResult` | A plugin's answer to a hook. |
| `PluginLoader` | Opens shared libraries and collects the plugins they declare. |

## Writing a plugin

Every method except `info` has a default that does nothing (lifecycle
methods return `Ok(())`, `hook` returns `Continue`), so implement only what
you need:

```rust
use toxi_plugin::{HookResult, Plugin, PluginHook, PluginInfo};

struct Welcome;

#[async_trait::async_trait]
impl Plugin for Welcome {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("welcome", "Welcome", "0.2.0", "greets new users", "you")
    }

    async fn on_load(&self) -> toxi::Result<()> { Ok(()) }
    async fn on_enable(&self) -> toxi::Result<()> { Ok(()) }
    async fn on_startup(&self) -> toxi::Result<()> { Ok(()) }
    async fn on_shutdown(&self) -> toxi::Result<()> { Ok(()) }
    async fn on_disable(&self) -> toxi::Result<()> { Ok(()) }
    async fn on_unload(&self) -> toxi::Result<()> { Ok(()) }

    async fn hook(&self, hook: PluginHook) -> HookResult {
        match hook {
            PluginHook::OnAuth { user_id } => {
                HookResult::Transform(serde_json::json!({ "greet": user_id }))
            }
            _ => HookResult::Continue,
        }
    }
}

assert_eq!(Welcome.info().id, "welcome");
```

The trait requires `Send + Sync`, because the manager is shared across
tasks. Keep mutable state behind atomics or a lock, and hand the plugin
whatever shared handles it needs when you construct it:

```rust
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use toxi_plugin::{HookResult, Plugin, PluginHook, PluginInfo};

struct Counter {
    seen: Arc<AtomicU64>,
}

#[async_trait::async_trait]
impl Plugin for Counter {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("counter", "Counter", "1.0.0", "counts responses", "you")
    }

    async fn hook(&self, hook: PluginHook) -> HookResult {
        if matches!(hook, PluginHook::PostResponse { .. }) {
            self.seen.fetch_add(1, Ordering::Relaxed);
        }
        HookResult::Continue
    }
}
# let seen = Arc::new(AtomicU64::new(0));
# let _ = Counter { seen: seen.clone() };
```

### Plugin info

`PluginInfo::new(id, name, version, description, author)` sets those five
and leaves the rest at license `"MIT"`, no homepage, no repository and
`enabled: false`. The fields are public:

```rust
use toxi_plugin::PluginInfo;

let mut info = PluginInfo::new("audit", "Audit", "1.0.0", "", "you");
info.license = "Apache-2.0".to_string();
info.repository = Some("https://example.invalid/audit".to_string());
assert!(!info.enabled);
```

The `id` is how the manager refers to the plugin, and it must be unique.
`info()` is called again each time the manager needs it, so return the same
id every time.

## Registering and enabling

A registered plugin starts switched off, and a switched off plugin gets no
hooks and no `on_startup`. Turn it on with `enable_plugin`, or list its id
in `PluginConfig::enabled_plugins` and call `initialize`:

```rust
use std::sync::Arc;
use toxi_plugin::{HookResult, Plugin, PluginConfig, PluginHook, PluginInfo, PluginManager};

struct Seen;

#[async_trait::async_trait]
impl Plugin for Seen {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("seen", "Seen", "1.0.0", "", "you")
    }
    async fn hook(&self, _hook: PluginHook) -> HookResult {
        HookResult::Transform(serde_json::json!("seen"))
    }
}

# #[tokio::main]
# async fn main() -> toxi::Result<()> {
let mut manager = PluginManager::new(PluginConfig::default());
manager.register_plugin(Arc::new(Seen))?;

let hook = PluginHook::OnAuth { user_id: "u1".into() };

// registered but off: nobody answers
let idle = manager.execute_hook(hook.clone()).await?;
assert!(matches!(idle, HookResult::Continue));
assert!(!manager.is_enabled("seen"));

manager.enable_plugin("seen").await?;
let active = manager.execute_hook(hook).await?;
assert!(matches!(active, HookResult::Transform(_)));

// a second plugin with the same id is refused
assert!(manager.register_plugin(Arc::new(Seen)).is_err());
// so is enabling an id nobody registered
assert!(manager.enable_plugin("missing").await.is_err());
# Ok(()) }
```

| Method | What it does |
|---|---|
| `PluginManager::new(config)` / `create_manager(config)` | An empty manager. |
| `register_plugin(Arc<dyn Plugin>)` | Adds a plugin, switched off. Errors on a duplicate id. |
| `enable_plugin(id).await` | Runs `on_load` if it has not run, then `on_enable`, then switches it on. Does nothing if it is already on. Errors if `id` is unknown or a hook fails. |
| `disable_plugin(id).await` | Runs `on_disable`, then switches it off. Does nothing if it is already off. |
| `is_enabled(id)` | Whether it is registered and on. |
| `get_plugin(id)` | `Option<&Arc<dyn Plugin>>`. |
| `list_plugins()` | `Vec<PluginInfo>` for every plugin, with `enabled` set from the manager. |
| `execute_hook(hook).await` | Calls `hook` on every enabled plugin. |

`list_plugins` overwrites `enabled` with the manager's own flag, so what a
plugin puts in `info().enabled` never decides whether it is on.
`PluginInfo` is `Serialize`, so the list can go straight into a JSON
response.

## Lifecycle

```text
register_plugin / load_plugins_from_directory   add plugins (off)
initialize   on_load for every plugin that has not had it, then
             enable_plugin (on_enable) for each id in enabled_plugins
startup      on_startup for every enabled plugin
  ... execute_hook while the app runs ...
shutdown     on_shutdown then on_disable for every enabled plugin,
             switch everything off, then on_unload for every loaded plugin
```

Each of `initialize`, `startup` and `shutdown` stops at the first `Err` and
returns it. Fail in `on_load` or `on_enable` rather than starting half set
up.

`on_load` runs once per plugin, before anything else reaches it: in
`initialize`, or in `enable_plugin` for a plugin `initialize` has not seen.
Calling `initialize` again after registering more plugins loads only the new
ones. `enable_plugin` on a plugin that is already on, and `disable_plugin` on
one that is already off, do nothing, so `on_enable` and `on_disable` run once
per change. `shutdown` runs `on_unload` only for plugins that were loaded.

`PluginConfig` is `Deserialize`, so it can come from your own config file:

```rust
use toxi_plugin::PluginConfig;

let config = PluginConfig::default();
assert!(config.enabled_plugins.is_empty());
assert_eq!(config.plugin_directory, "./plugins");

let config: PluginConfig = serde_json::from_str(
    r#"{ "enabled_plugins": ["audit"], "plugin_directory": "/opt/app/plugins" }"#,
)
.unwrap();
assert_eq!(config.enabled_plugins, ["audit"]);
```

An id in `enabled_plugins` that is not registered makes `initialize` fail.
The manager never reads `plugin_directory`; it is there for you to pass to
`load_plugins_from_directory`.

## Hooks

Toxi fires no hooks by itself. Call `execute_hook` from a handler, a
middleware or wherever the event happens.

| Hook | Fields |
|---|---|
| `PreRequest` | `path: String`, `method: String` |
| `PostResponse` | `path: String`, `method: String`, `status: u16` |
| `OnAuth` | `user_id: String` |
| `OnLogout` | `user_id: String` |
| `OnModelCreate` | `model: String`, `id: String` |
| `OnModelUpdate` | `model: String`, `id: String` |
| `OnModelDelete` | `model: String`, `id: String` |
| `Custom` | `name: String`, `data: serde_json::Value` |

`Custom` covers anything the fixed variants do not:

```rust
use toxi_plugin::PluginHook;

let hook = PluginHook::Custom {
    name: "invoice.paid".into(),
    data: serde_json::json!({ "invoice": 42, "amount": 1999 }),
};
# let _ = hook;
```

`PluginHook` is `Clone`, `Serialize` and `Deserialize`.

### Results

Each enabled plugin answers with a `HookResult`, and `execute_hook` walks
the enabled plugins like this:

| Result | What the manager does |
|---|---|
| `Continue` | calls the next plugin, keeping any earlier `Transform` as the result |
| `Transform(serde_json::Value)` | records it as the result and calls the next plugin; on a `Custom` hook the next plugin receives the value as `data` |
| `Stop` | calls no more plugins and returns `Stop` |
| `Response(String)` | returns it right away |
| `Error(toxi::Error)` | returns it right away |

When every plugin has been called, `execute_hook` returns the last
`Transform`, or `Continue` if there was none or no plugin is enabled. It returns `Ok` even when that is
`HookResult::Error`: the error is a value, so your code decides what to do
with it.

```rust
use std::sync::Arc;
use toxi::Error;
use toxi_plugin::{HookResult, Plugin, PluginConfig, PluginHook, PluginInfo, PluginManager};

struct Guard;

#[async_trait::async_trait]
impl Plugin for Guard {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("guard", "Guard", "1.0.0", "", "you")
    }
    async fn hook(&self, hook: PluginHook) -> HookResult {
        match hook {
            PluginHook::PreRequest { path, .. } if path.starts_with("/admin") => {
                HookResult::Error(Error::Forbidden("admins only".into()))
            }
            _ => HookResult::Continue,
        }
    }
}

async fn before_request(manager: &PluginManager, path: &str) -> toxi::Result<Option<String>> {
    let hook = PluginHook::PreRequest { path: path.into(), method: "GET".into() };
    match manager.execute_hook(hook).await? {
        HookResult::Error(e) => Err(e),
        HookResult::Response(body) => Ok(Some(body)),
        _ => Ok(None),
    }
}

# #[tokio::main]
# async fn main() -> toxi::Result<()> {
let mut manager = PluginManager::new(PluginConfig::default());
manager.register_plugin(Arc::new(Guard))?;
manager.enable_plugin("guard").await?;

assert!(before_request(&manager, "/admin/users").await.is_err());
assert!(before_request(&manager, "/users").await?.is_none());
# Ok(()) }
```

Plugins are called in registration order, and `list_plugins` reports them
in the same order. A plugin that should see a request before the others, or
have the last word on it, is registered first or last accordingly.

A `Transform` travels down the chain. On a `Custom` hook each plugin after
it receives the transformed value as `data`:

```rust
use std::sync::Arc;
use toxi_plugin::{HookResult, Plugin, PluginConfig, PluginHook, PluginInfo, PluginManager};

struct Double;
struct AddOne;

#[async_trait::async_trait]
impl Plugin for Double {
    fn info(&self) -> PluginInfo { PluginInfo::new("double", "Double", "1.0.0", "", "you") }
    async fn hook(&self, hook: PluginHook) -> HookResult {
        match hook {
            PluginHook::Custom { data, .. } => HookResult::Transform((data.as_i64().unwrap() * 2).into()),
            _ => HookResult::Continue,
        }
    }
}

#[async_trait::async_trait]
impl Plugin for AddOne {
    fn info(&self) -> PluginInfo { PluginInfo::new("add_one", "AddOne", "1.0.0", "", "you") }
    async fn hook(&self, hook: PluginHook) -> HookResult {
        match hook {
            PluginHook::Custom { data, .. } => HookResult::Transform((data.as_i64().unwrap() + 1).into()),
            _ => HookResult::Continue,
        }
    }
}

# #[tokio::main]
# async fn main() -> toxi::Result<()> {
let mut manager = PluginManager::new(PluginConfig::default());
manager.register_plugin(Arc::new(Double))?;
manager.register_plugin(Arc::new(AddOne))?;
manager.enable_plugin("double").await?;
manager.enable_plugin("add_one").await?;

let hook = PluginHook::Custom { name: "n".into(), data: 5.into() };
match manager.execute_hook(hook).await? {
    // doubled first, then one added: registration order
    HookResult::Transform(v) => assert_eq!(v, 11),
    other => panic!("unexpected {other:?}"),
}
# Ok(()) }
```

## From an HTTP handler

Set the manager up before the server starts, then put it in router state.
Handlers only need `&PluginManager` to fire hooks. `HookResult::Response`
is just text, so the handler builds the HTTP response around it. This is
the shape of `apps/api/hooks` in this repository:

```rust,no_run
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use toxi::prelude::*;
use toxi_plugin::{HookResult, PluginConfig, PluginHook};

// counts every response, served or not
struct Audit {
    count: Arc<AtomicU64>,
}

#[async_trait::async_trait]
impl Plugin for Audit {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("audit", "Audit", "0.1.0", "counts responses", "you")
    }
    async fn hook(&self, hook: PluginHook) -> HookResult {
        if matches!(hook, PluginHook::PostResponse { .. }) {
            self.count.fetch_add(1, Ordering::Relaxed);
        }
        HookResult::Continue
    }
}

struct Maintenance {
    active: Arc<AtomicBool>,
}

#[async_trait::async_trait]
impl Plugin for Maintenance {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("maintenance", "Maintenance", "0.1.0", "", "you")
    }
    async fn hook(&self, hook: PluginHook) -> HookResult {
        if matches!(hook, PluginHook::PreRequest { .. }) && self.active.load(Ordering::Relaxed) {
            return HookResult::Stop;
        }
        HookResult::Continue
    }
}

#[derive(Clone)]
struct AppState {
    plugins: Arc<PluginManager>,
    audited: Arc<AtomicU64>,
    maintenance: Arc<AtomicBool>,
}

async fn demo(State(state): State<AppState>) -> Result<Response> {
    let path = "/demo".to_string();
    let outcome = state
        .plugins
        .execute_hook(PluginHook::PreRequest { path: path.clone(), method: "GET".into() })
        .await?;
    let served = !matches!(outcome, HookResult::Stop);
    let status = if served { 200 } else { 503 };

    state
        .plugins
        .execute_hook(PluginHook::PostResponse { path, method: "GET".into(), status })
        .await?;

    if served {
        Ok(Response::json_val(json!({ "audited": state.audited.load(Ordering::Relaxed) })))
    } else {
        Ok(Response::json_val(json!({ "reason": "maintenance" }))
            .with_status(StatusCode::SERVICE_UNAVAILABLE))
    }
}

async fn toggle(State(state): State<AppState>) -> Result<Response> {
    let on = !state.maintenance.fetch_xor(true, Ordering::Relaxed);
    Ok(Response::json_val(json!({ "maintenance": on })))
}

async fn list(State(state): State<AppState>) -> Result<Response> {
    Ok(Response::json(state.plugins.list_plugins()))
}

#[tokio::main]
async fn main() -> Result<()> {
    let audited = Arc::new(AtomicU64::new(0));
    let maintenance = Arc::new(AtomicBool::new(false));

    let mut manager = PluginManager::new(PluginConfig {
        enabled_plugins: vec!["audit".into(), "maintenance".into()],
        ..Default::default()
    });
    manager.register_plugin(Arc::new(Audit { count: audited.clone() }))?;
    manager.register_plugin(Arc::new(Maintenance { active: maintenance.clone() }))?;
    manager.initialize().await?;
    manager.startup().await?;

    let state = AppState { plugins: Arc::new(manager), audited, maintenance };

    let mut router = Router::new();
    router.get("/demo", demo);
    router.post("/maintenance", toggle);
    router.get("/plugins", list);
    router.with_state(state);

    Server::new(router).listen("127.0.0.1:3000").await
}
```

`enable_plugin`, `disable_plugin`, `initialize` and `shutdown` take
`&mut self`, so once the manager sits in an `Arc` they are out of reach.
The maintenance plugin above stays enabled and checks a shared flag
instead. If you do need to switch plugins on and off at runtime, keep the
manager in `Arc<tokio::sync::RwLock<PluginManager>>` and take the write
lock for those calls.

## Loading plugins from shared libraries

A plugin can live in its own crate, built as a `.so`, `.dylib` or `.dll`,
and be loaded when the app starts.

### The plugin crate

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
toxi-plugin = "4"
async-trait = "0.1"
```

Implement the trait as usual and export the plugins with
`declare_plugins!`, one expression per plugin:

```rust
use toxi_plugin::{Plugin, PluginInfo};

pub struct Audit;

#[async_trait::async_trait]
impl Plugin for Audit {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("audit", "Audit", "1.0.0", "logs every request", "you")
    }
}

pub struct Metrics {
    prefix: String,
}

impl Metrics {
    pub fn new() -> Self {
        Self { prefix: "app".into() }
    }
}

#[async_trait::async_trait]
impl Plugin for Metrics {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("metrics", "Metrics", "1.0.0", &self.prefix, "you")
    }
}

toxi_plugin::declare_plugins!(Audit, Metrics::new());
# fn main() {}
```

### Loading them

`load_plugins_from_directory` opens every library in the directory,
registers what each one declares, and returns a `LoadReport`: the ids it
registered (which can be more than the number of files) and a `LoadFailure`,
path and error, for each library that did not load or declared an id already
taken. A bad library does not stop the rest of the directory. It only loads:
call `initialize` afterwards to run `on_load` and switch on the configured
ids.

```rust,no_run
use toxi_plugin::{PluginConfig, PluginManager};

#[tokio::main]
async fn main() -> toxi::Result<()> {
    let config = PluginConfig {
        enabled_plugins: vec!["audit".into()],
        plugin_directory: "./plugins".into(),
    };
    let dir = config.plugin_directory.clone();
    let mut manager = PluginManager::new(config);

    // SAFETY: ./plugins holds libraries we built, with this toolchain
    let report = unsafe { manager.load_plugins_from_directory(&dir) }?;
    println!("registered {:?}", report.registered);
    for failure in &report.failures {
        eprintln!("skipped {}: {}", failure.path.display(), failure.error);
    }

    manager.initialize().await?;
    manager.startup().await?;
    Ok(())
}
```

The loading calls are `unsafe` because they run native code from the
library, and they are plain functions, not `async`.

To load without a manager, use `PluginLoader`. `scan_directory` is safe:
it lists the `.so`, `.dylib` and `.dll` files directly in a directory,
sorted by path, and gives an empty list for a directory that does not
exist.

```rust,no_run
use toxi_plugin::{PluginConfig, PluginLoader, PluginManager};

# fn main() -> toxi::Result<()> {
let loader = PluginLoader::new();
for path in loader.scan_directory("./plugins")? {
    println!("found {}", path.display());
}

// SAFETY: trusted file
let loaded = unsafe { loader.load_from_file("./plugins/libaudit.so") }?;
for plugin in &loaded {
    println!("declares {}", plugin.plugin().info().id);
}

// a manager keeps each library alive itself; by hand, you hold on to it
let mut manager = PluginManager::new(PluginConfig::default());
let mut libraries = Vec::new();
for entry in loaded {
    let (plugin, library) = entry.into_parts();
    manager.register_plugin(plugin)?;
    libraries.push(library);
}
# Ok(()) }
```

`load_from_file` returns `Vec<LoadedPlugin>`, and a library that cannot be
opened, has no declaration, fails a version check or declares no plugins is
an error. `load_from_directory` returns a `DirectoryLoad`: `plugins` from
every library that loaded, in file name order, and `failures` for the rest,
so one bad file does not hide the good ones. `LoadedPlugin::path` gives the
file a plugin came from. `LoadedPlugin::plugin()` borrows the plugin;
`into_parts()` splits it into `(Arc<dyn Plugin>, Arc<Library>)`. The
plugin's code lives in that library, so drop the library while the plugin
is still in use and the process faults.

### The ABI

Each library exports one symbol, `toxi_plugin_declaration`
(`PLUGIN_DECLARATION_SYMBOL`), holding a `PluginDeclaration`. Before
calling into it the loader compares three values with the app's own, and
refuses the library if any differ:

| Field | Compared with |
|---|---|
| `abi_version` | `PLUGIN_ABI_VERSION`, bumped when `PluginDeclaration` changes shape |
| `plugin_api_version` | `PLUGIN_API_VERSION`, the `toxi-plugin` version |
| `rustc_version` | `RUSTC_VERSION`, the exact `rustc --version` string that built `toxi-plugin` |

```rust
use toxi_plugin::{PLUGIN_ABI_VERSION, PLUGIN_API_VERSION, PLUGIN_DECLARATION_SYMBOL, RUSTC_VERSION};

assert_eq!(PLUGIN_DECLARATION_SYMBOL, b"toxi_plugin_declaration\0");
assert_eq!(PLUGIN_ABI_VERSION, 1);
assert!(PLUGIN_API_VERSION.starts_with("4."));
assert!(RUSTC_VERSION.starts_with("rustc "));
```

The error names the file and both values:

```text
./plugins/libaudit.so: built against rustc rustc 1.99.0 (...), host has rustc 1.100.1 (...)
```

The rustc check exists because a plugin hands over `Box<dyn Plugin>` trait
objects, and both sides have to agree on their layout. Build the app and
every plugin with one toolchain, ideally in one workspace.

`declare_plugins!` writes the declaration for you. Write it by hand when the
library should decide at load time what to register. The declaration's
`register` function gets a `&mut dyn PluginRegistrar` and must register at
least one plugin:

```rust
use toxi_plugin::{
    Plugin, PluginDeclaration, PluginInfo, PluginRegistrar, PLUGIN_ABI_VERSION,
    PLUGIN_API_VERSION, RUSTC_VERSION,
};

pub struct Audit;

#[async_trait::async_trait]
impl Plugin for Audit {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("audit", "Audit", "1.0.0", "", "you")
    }
}

#[allow(improper_ctypes_definitions)]
unsafe extern "C" fn register(registrar: &mut dyn PluginRegistrar) {
    if std::env::var("AUDIT_OFF").is_err() {
        registrar.register(Box::new(Audit));
    }
}

#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
pub static toxi_plugin_declaration: PluginDeclaration = PluginDeclaration {
    abi_version: PLUGIN_ABI_VERSION,
    rustc_version: RUSTC_VERSION,
    plugin_api_version: PLUGIN_API_VERSION,
    register,
};
# fn main() {}
```

Name the static exactly `toxi_plugin_declaration`, mark it
`#[unsafe(no_mangle)]`, and use the constants for the three version fields,
never literals. If `register` registers nothing, the loader reports that
the library declared no plugins.

## Gotchas

- A registered plugin does nothing until it is enabled, through
  `enable_plugin` or `enabled_plugins` plus `initialize`.
- Plugins see a hook in registration order. Register in the order the chain
  needs.
- `execute_hook` returns `Ok(HookResult::Error(..))`, not `Err`, when a
  plugin answers with an error. Match on it.
- Plugins cannot add routes or middleware. Route to a handler that fires a
  hook and acts on the result.
- Loading a library runs its code with full access to the process. The
  version checks catch the wrong build of a plugin you trust; they do not
  make an untrusted library safe. Load only from a directory only you can
  write to.
- The app and every dynamic plugin must share one global allocator. Do not
  set a custom `#[global_allocator]` in an app that loads plugins.
- A loaded library stays loaded until the process exits. To update a
  plugin, restart.
