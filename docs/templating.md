# Templating System

Toxi includes a templating engine for server-side rendering of HTML content.

## Overview

The templating system provides:

- Jinja2-like syntax for familiar template creation
- Template inheritance for reusable layouts
- Context variables for dynamic content
- Built-in filters for content manipulation
- Static file serving capabilities
- Auto-escaping for XSS prevention

## Installation

`templates` is in the default feature set; to name it explicitly:

```toml
[dependencies]
toxi = { version = "4", features = ["templates"] }
```

## Basic Usage

### Creating a Template Engine

```rust
use toxi::template::{TemplateEngine, TemplateError};

fn main() -> Result<(), TemplateError> {
    // Create a new template engine
    let mut engine = TemplateEngine::new();

    // Add a template from a string (the syntax is checked here)
    engine.add_template("hello", "<h1>Hello, {{ name }}!</h1>")?;
    Ok(())
}
```

> **Tip:** For a folder of template files, use `TemplateContext::new("templates")`, which loads the folder on its first render, or `engine.load_dir("templates")`.

### Rendering Templates

```rust
use toxi::template::{Context, TemplateEngine, TemplateError};

fn main() -> Result<(), TemplateError> {
    let mut engine = TemplateEngine::new();
    engine.add_template("greeting", "<h1>Hello, {{ name }}!</h1>")?;

    let mut context = Context::new();
    context.set("name", "World");

    let html = engine.render("greeting", &context)?;
    assert_eq!(html, "<h1>Hello, World!</h1>");
    Ok(())
}
```

## Template Syntax

### Variables

Variables are enclosed in double curly braces, and are HTML escaped unless
you add `| safe`:

```html
<h1>{{ title }}</h1>
<p>Welcome, {{ user.name }}!</p>
```

### Conditionals

```html
{% if user.is_admin %}
    <p>You have administrator privileges.</p>
{% elif user.is_member %}
    <p>You are a member.</p>
{% else %}
    <p>Please log in.</p>
{% endif %}
```

### Loops

```html
<ul>
{% for item in items %}
    <li>{{ item.name }} - {{ item.description }}</li>
{% endfor %}
</ul>
```

### Template Inheritance

Base template (`layout.html`):

```html
<!DOCTYPE html>
<html>
<head>
    <title>{% block title %}Default Title{% endblock %}</title>
</head>
<body>
    <header>
        {% block header %}
            <h1>My Website</h1>
        {% endblock %}
    </header>
    
    <main>
        {% block content %}{% endblock %}
    </main>
    
    <footer>
        {% block footer %}
            <p>&copy; 2024 My Website</p>
        {% endblock %}
    </footer>
</body>
</html>
```

Child template (`page.html`):

```html
{% extends "layout.html" %}

{% block title %}Page Title{% endblock %}

{% block content %}
    <h2>Welcome to the page</h2>
    <p>This is the page content.</p>
{% endblock %}
```

## Context Variables

### Setting Variables

```rust
use toxi::prelude::*;
use toxi::template::Context;

let mut context = Context::new();

// Simple values
context.set("title", "My Page");
context.set("count", 42);

// Objects
context.set("user", json!({
    "name": "John",
    "email": "john@example.com"
}));

// Arrays
context.set("items", vec!["apple", "banana", "cherry"]);
```

### Nested Object Access

```rust
use toxi::prelude::*;
use toxi::template::Context;

let mut context = Context::new();
context.set("user", json!({
    "profile": {
        "name": "John Doe",
        "settings": {
            "theme": "dark"
        }
    }
}));

// Access nested properties: user.profile.name, user.profile.settings.theme
assert_eq!(
    context.get("user.profile.settings.theme").and_then(|v| v.as_str()),
    Some("dark")
);
```

Arrays cannot be indexed (`{{ items.0 }}` does not work); loop over them
instead.

## Template Engine Operations

### Loading Templates from Directory

```rust,no_run
use toxi::template::{TemplateEngine, TemplateError};

fn main() -> Result<(), TemplateError> {
    let mut engine = TemplateEngine::new();

    // Load all templates from a directory (recursively)
    let count = engine.load_dir("templates/")?;

    println!("Loaded {} templates", count);
    Ok(())
}
```

### Adding Multiple Templates

```rust
use toxi::template::{TemplateEngine, TemplateError};

fn main() -> Result<(), TemplateError> {
    let mut engine = TemplateEngine::new();

    // Add multiple templates
    engine.add_template("home", "<h1>Home Page</h1><p>{{ message }}</p>")?;
    engine.add_template("about", "<h1>About Us</h1><p>{{ content }}</p>")?;
    engine.add_template("contact", r#"
<div class="contact-form">
    <h2>Contact {{ company.name }}</h2>
    <p>Email: {{ company.email }}</p>
</div>
"#)?;
    Ok(())
}
```

### Checking for Templates

```rust
use toxi::template::TemplateEngine;

let engine = TemplateEngine::new();
// ... add templates ...

if engine.get_template("home").is_some() {
    println!("Home template exists");
} else {
    println!("Home template not found");
}
```

## Using Templates in Routes

### Basic Template Route

```rust
use toxi::prelude::*;
use toxi::template::{Context, TemplateEngine};

fn template_error(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(format!("Template error: {e}"))
}

async fn home_page(_req: Request) -> Result<Response> {
    // In a real app, you'd get the template engine from application state
    let mut engine = TemplateEngine::new();
    engine.add_template("home", r#"
    <!DOCTYPE html>
    <html>
    <head><title>{{ title }}</title></head>
    <body>
        <h1>{{ heading }}</h1>
        <p>{{ message }}</p>
    </body>
    </html>
    "#).map_err(template_error)?;

    let mut context = Context::new();
    context.set("title", "My Website");
    context.set("heading", "Welcome");
    context.set("message", "This is a template-rendered page");

    let html = engine.render("home", &context).map_err(template_error)?;
    Ok(Response::html(html))
}
```

> **Tip:** For real applications, build the engine once at startup (or use `TemplateContext::new("templates")`) and keep it in application state, as below.

### Template Route with State

```rust
use toxi::prelude::*;
use toxi::template::{TemplateEngine, Context};
use std::sync::Arc;

struct AppState {
    template_engine: TemplateEngine,
}

// route: /users/:id
async fn user_profile(
    State(state): State<Arc<AppState>>,
    Path(user_id): Path<String>,
) -> Result<Response> {
    let mut context = Context::new();
    context.set("user_id", user_id);
    context.set("user_name", "John Doe");
    context.set("email", "john@example.com");
    
    let html = state.template_engine.render("user_profile.html", &context)
        .map_err(|e| Error::InternalServerError(format!("Template error: {}", e)))?;

    Ok(Response::html(html))
}
```

## Static File Serving

### Serving Static Files

```rust
use toxi::prelude::*;
use toxi::template::{serve_static, static_handler};

let mut router = Router::new();

// `serve_static` serves the "public" folder: /css/app.css is public/css/app.css
router.get("/css/*path", serve_static);
router.get("/js/*path", serve_static);

// or any folder, building the handler once so its cache is shared
router.get("/images/*path", static_handler("assets"));
```

Responses carry `ETag`, `Last-Modified` and `Cache-Control`, conditional
requests get a 304, byte ranges work, and small files are kept in memory.

### Static File Configuration

```rust
use toxi::prelude::*;
use toxi::template::static_files::{handler_for, StaticFiles};

// Configure static file serving: folder, and the URL prefix to strip
let static_files = StaticFiles::new("dist/assets", Some("/assets".to_string()))
    .with_cache_control("public, max-age=3600") // Cache for 1 hour
    .with_precompressed();                       // send app.js.br / app.js.gz when present

let mut router = Router::new();
router.get("/assets/*path", handler_for(static_files));
```

The default `Cache-Control` is `public, max-age=0, must-revalidate`.

## Complete Example

Here's a complete example showing how to use the templating system:

```rust,no_run
use toxi::prelude::*;
use toxi::template::{serve_static, Context, TemplateEngine};
use std::sync::Arc;

struct AppState {
    template_engine: TemplateEngine,
}

fn template_error(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(format!("Template error: {e}"))
}

// Template for the home page
const HOME_TEMPLATE: &str = r#"
<!DOCTYPE html>
<html>
<head>
    <title>{{ title }}</title>
    <style>
        body { font-family: Arial, sans-serif; margin: 40px; }
        .nav { margin-bottom: 20px; }
        .nav a { margin-right: 10px; text-decoration: none; color: blue; }
        .content { border: 1px solid #ccc; padding: 20px; }
    </style>
</head>
<body>
    <nav class="nav">
        <a href="/">Home</a>
        <a href="/users">Users</a>
        <a href="/about">About</a>
    </nav>
    
    <div class="content">
        <h1>{{ heading }}</h1>
        <p>{{ message }}</p>
        
        {% if show_users %}
        <h2>Users:</h2>
        <ul>
        {% for user in users %}
            <li>{{ user.name }} ({{ user.role }})</li>
        {% endfor %}
        </ul>
        {% endif %}
    </div>
</body>
</html>
"#;

async fn home_handler(
    State(state): State<Arc<AppState>>
) -> Result<Response> {
    let mut context = Context::new();
    context.set("title", "My Toxi App");
    context.set("heading", "Welcome to Toxi");
    context.set("message", "This page is rendered with the Toxi templating engine");
    context.set("show_users", true);
    context.set("users", vec![
        json!({"name": "Alice", "role": "admin"}),
        json!({"name": "Bob", "role": "user"}),
        json!({"name": "Charlie", "role": "moderator"})
    ]);
    
    let html = state.template_engine.render("home", &context).map_err(template_error)?;

    Ok(Response::html(html))
}

async fn about_handler() -> Result<Response> {
    let about_template = r#"
    <!DOCTYPE html>
    <html>
    <head><title>About</title></head>
    <body>
        <h1>About This Site</h1>
        <p>Built with the Toxi web framework.</p>
        <p>Current time: {{ current_time }}</p>
    </body>
    </html>
    "#;
    
    // In a real app, you'd probably add this template when initializing the engine
    let mut temp_engine = TemplateEngine::new();
    temp_engine.add_template("about", about_template).map_err(template_error)?;

    let mut context = Context::new();
    context.set("current_time", chrono::Utc::now().to_rfc2822());

    let html = temp_engine.render("about", &context).map_err(template_error)?;

    Ok(Response::html(html))
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize template engine
    let mut template_engine = TemplateEngine::new();
    template_engine.add_template("home", HOME_TEMPLATE).map_err(template_error)?;

    let state = Arc::new(AppState { template_engine });

    let mut router = Router::new();
    router.with_state(state);
    router.get("/", home_handler);
    router.get("/about", about_handler);

    // Serve files from ./public under /public/...
    router.get("/public/*path", serve_static);

    Server::new(router).listen("127.0.0.1:3000").await
}
```

> **Tip:** Replace inline `add_template()` calls with `engine.load_dir("templates")` at startup, or keep a `TemplateContext::new("templates")` in state.

## Best Practices

1. **Pre-load templates**: Load all templates at startup rather than on-demand
2. **Use template inheritance**: Create base layouts to avoid repetition
3. **Escape user content**: `{{ }}` escapes HTML by default; use `| safe` only for markup you produced yourself
4. **Organize templates**: Group related templates in subdirectories
5. **Cache compiled templates**: Store template engine in application state
6. **Separate concerns**: Keep logic in handlers, presentation in templates
7. **Use context properly**: Pass only necessary data to templates

## Security Considerations

- **Auto-escaping**: `{{ }}` output is HTML escaped to prevent XSS, unless `| safe` is used
- **Input validation**: Validate and sanitize data before passing to templates
- **No code in templates**: The syntax has conditions, loops, filters, blocks and includes, and nothing that runs Rust code
- **File access restrictions**: Limit template loading to designated directories
- **Context isolation**: Prevent templates from accessing unauthorized data