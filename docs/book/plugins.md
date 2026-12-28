# Plugin System

`toxi-plugin` lets an application register plugins, compiled in or loaded
from shared libraries at runtime, and tell them when things happen.

## Overview

A plugin is any type that implements the `Plugin` trait. It is not handed
the router, a request or a response: it gets lifecycle calls, and a `hook`
call with a `PluginHook` describing an event, and answers with a
`HookResult`. Hooks fire where your application calls
`PluginManager::execute_hook`; the framework does not call it for you.

## The Plugin Trait

Only `info` has no default:

```rust
use std::sync::Arc;
use toxi_plugin::{HookResult, Plugin, PluginConfig, PluginHook, PluginInfo, PluginManager};

struct Audit;

#[async_trait::async_trait]
impl Plugin for Audit {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("audit", "Audit", "1.0.0", "logs deletes", "you")
    }

    async fn hook(&self, hook: PluginHook) -> HookResult {
        if let PluginHook::OnModelDelete { model, id } = hook {
            println!("deleted {model} {id}");
        }
        HookResult::Continue
    }
}

# #[tokio::main]
# async fn main() -> toxi::Result<()> {
let mut manager = PluginManager::new(PluginConfig {
    enabled_plugins: vec!["audit".into()],
    ..Default::default()
});
manager.register_plugin(Arc::new(Audit))?;
manager.initialize().await?; // on_load, then on_enable for enabled_plugins
manager.startup().await?;

manager
    .execute_hook(PluginHook::OnModelDelete { model: "user".into(), id: "7".into() })
    .await?;

manager.shutdown().await?;
# Ok(()) }
```

The lifecycle methods are `on_load`, `on_enable`, `on_startup`,
`on_shutdown`, `on_disable` and `on_unload`. Only enabled plugins receive
`on_startup` and `hook`. `Stop`, `Response` and `Error` end a hook chain;
`Continue` and `Transform` pass it on.

## Creating a Plugin

Here's an example of a simple `RequestTracker` plugin that logs request statistics.

```rust,ignore
// Not the current trait: a plugin gets no Router and has no on_setup.
use toxi::prelude::*;
use async_trait::async_trait;

pub struct RequestTrackerPlugin;

#[async_trait]
impl Plugin for RequestTrackerPlugin {
    fn name(&self) -> &'static str {
        "RequestTracker"
    }

    async fn on_setup(&self, router: &mut Router) -> Result<()> {
        // Add a global middleware
        router.middleware(|req, next| async move {
            let start = std::time::Instant::now();
            let response = next.run(req).await?;
            println!("Request processed in {:?}", start.elapsed());
            Ok(response)
        });

        // Register a diagnostic route
        router.get("/_sys/health", |_req| async {
            Ok(json_response!({ "status": "healthy" }))
        });

        Ok(())
    }

    async fn on_startup(&self) -> Result<()> {
        println!("RequestTracker plugin started!");
        Ok(())
    }
}
```

## Registering Plugins

Register your plugins using the `router.plugin()` method:

```rust,ignore
// Router has no plugin() method; register with PluginManager as above.
#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(());

    // Register plugins
    app.router_mut().plugin(RequestTrackerPlugin);
    app.router_mut().plugin(DatabasePlugin::new("sqlite::memory:"));

    app.run().await;
    // Alternative: Router::new() → router.plugin(...) → Server::new(router).listen(addr)
}
```

## Advanced Plugin Features

### State Injection

Plugins can inject their own state into the application, making it available to all handlers.

```rust,ignore
// Not the current trait: a plugin gets no Router and has no on_setup.
async fn on_setup(&self, router: &mut Router) -> Result<()> {
    let service = MyCustomService::new();
    router.with_state(service);
    Ok(())
}
```

### Hooking into Events

If your application uses the `toxi-events` system, plugins can register listeners for global events.

```rust,ignore
// There is no toxi-events crate or Router::on; use PluginHook::Custom.
async fn on_setup(&self, router: &mut Router) -> Result<()> {
    router.on("user.signed_up", |event| async move {
        println!("User signed up: {:?}", event.payload);
        Ok(())
    });
    Ok(())
}
```

## Best Practices

1. **Naming**: Use clear, descriptive names for your plugins.
2. **Order**: `execute_hook` visits enabled plugins in no fixed order (they
   live in a `HashMap`), so a chain that depends on who goes first wants one
   plugin, not several.
3. **Error Handling**: an `Err` from `on_load` or `on_enable` stops
   `initialize`, so fail there rather than starting half set up.
4. **Lightweight Startup**: Keep `on_startup` and `on_shutdown` logic lightweight to ensure fast application lifecycles.