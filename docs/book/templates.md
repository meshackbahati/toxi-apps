# Template Engine

Toxi provides a powerful template engine for server-side rendering. The engine supports Jinja2-style syntax with features like variable interpolation, control structures, and template inheritance.

## Basic Template Usage

### Setting Up the Template Engine

First, you need to set up the template engine:

```rust
use toxi::prelude::*;
use toxi_template::{Context, TemplateContext};

async fn setup_template_example(State(templates): State<TemplateContext>) -> AnyResult<Response> {
    let mut context = Context::new();
    context.set("name", "Developer");
    context.set("framework", "Toxi");

    let html = templates.render("hello.html", &context)?;
    Ok(Response::html(html))
}

// TemplateContext loads the folder on the first render, then reuses it
let mut router = Router::new();
router.with_state(TemplateContext::new("templates"));
router.get("/hello", setup_template_example);
```

### Loading Templates from Files

You can load templates from a directory structure:

```rust
# use toxi::prelude::*;
# use toxi_template::{Context, TemplateContext};
// templates/index.html, or templates/pages/about.html as "pages/about.html"
async fn file_templates_example(State(templates): State<TemplateContext>) -> AnyResult<Response> {
    let mut context = Context::new();
    context.set("title", "My Page");
    context.set("content", "Page content here");

    let html = templates.render("index.html", &context)?;
    Ok(Response::html(html))
}
```

## Template Syntax

### Variables

Variables in templates are wrapped in `{{ }}`:

```html
<p>Hello {{ name }}!</p>
<p>Your email is {{ user.email }}.</p> <!-- Dotted notation -->
```

### Control Structures

The template engine supports basic control structures:

```html
<!-- Conditionals -->
{% if user.admin %}
    <p>Welcome, administrator!</p>
{% else %}
    <p>Welcome, {{ user.name }}!</p>
{% endif %}

<!-- Loops -->
<ul>
{% for item in items %}
    <li>{{ item }}</li>
{% endfor %}
</ul>
```

## Template Context

The Context struct is used to pass data to templates:

```rust
use serde_json::json;
use toxi_template::Context;

// Create context in different ways
let mut context = Context::new();

// Set simple values
context.set("name", "Alice");
context.set("age", 30);

// Set complex objects
context.set("user", json!({
    "name": "Bob",
    "email": "bob@example.com",
    "active": true
}));

// Set arrays
context.set("items", vec!["apple", "banana", "cherry"]);
# assert_eq!(context.get("user.email").and_then(|v| v.as_str()), Some("bob@example.com"));

// Create context from JSON
let json_data = json!({
    "title": "My Blog",
    "posts": [
        {"title": "Post 1", "content": "Content 1"},
        {"title": "Post 2", "content": "Content 2"}
    ]
});
let context = Context::from_json(json_data);
# assert!(context.get("posts").is_some());
```

## Rendering Templates

You can render templates in several ways:

### Render to String

```rust
use toxi_template::{TemplateEngine, Context};
# fn main() -> Result<(), toxi_template::TemplateError> {

let mut engine = TemplateEngine::new();
engine.add_template("greeting", "Hello {{ name }}!")?;

let mut context = Context::new();
context.set("name", "World");

let html = engine.render("greeting", &context)?;
assert_eq!(html, "Hello World!");
# Ok(())
# }
```

To load a folder of templates instead of embedding them inline, use `TemplateContext::new("templates")` or `TemplateEngine::load_dir("templates")`. Files ending in `.html` or `.htm` are loaded, named by their path inside the folder.

### Render Directly as Response

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi_template::{Context, TemplateEngine};

async fn render_as_response(State(engine): State<Arc<TemplateEngine>>) -> AnyResult<Response> {
    let mut context = Context::new();
    context.set("title", "My Page");
    context.set("content", "Page content");

    // an HTML response, text/html
    let response = engine.render_response("page", &context)?;
    Ok(response)
}
```

## Template Inheritance

Template inheritance allows you to create base templates that other templates can extend:

Base template (base.html):
```html
<!DOCTYPE html>
<html>
<head>
    <title>{% block title %}Default Title{% endblock %}</title>
</head>
<body>
    <header>
        {% block header %}
        <h1>Default Header</h1>
        {% endblock %}
    </header>
    
    <main>
        {% block content %}{% endblock %}
    </main>
    
    <footer>
        {% block footer %}
        <p>&copy; 2025</p>
        {% endblock %}
    </footer>
</body>
</html>
```

Child template (page.html):
```html
{% extends "base.html" %}

{% block title %}My Page Title{% endblock %}

{% block content %}
    <h2>Page Content</h2>
    <p>This is the main content of the page.</p>
{% endblock %}
```

## Filters

Filters allow you to transform variables:

```html
<!-- Uppercase filter -->
<p>{{ name | upper }}</p>

<!-- Length filter: number of characters -->
<p>Name length: {{ name | length }}</p>

<!-- N/A when the value is blank -->
<p>Name: {{ user.name | default }}</p>
```

Filters work on the value as text and take no arguments, so `{{ x | truncate(20) }}` does not work; register your own filter instead (see [Custom Filters](#custom-filters)). The built-in ones are `upper`/`uppercase`, `lower`/`lowercase`, `capitalize`, `title`, `trim`, `length`, `reverse`, `truncate` (over 100 characters), `slugify`, `default`, and `safe`/`raw`.

A variable that is missing from the context stops the render with `TemplateError::VariableNotFound`, so guard optional values with `{% if %}`.

### The `safe` Filter (Disable HTML Escaping)

By default, the template engine escapes all variable output to prevent XSS attacks. If you need to render raw HTML content (e.g., markdown-to-HTML output, CMS content), use the `safe` or `raw` filter:

```html
<!-- Raw HTML output (use with trusted content only!) -->
{{ html_content | safe }}
{{ markdown_output | raw }}
```

> **Warning**: Only use `safe`/`raw` with trusted content. Never use it with user-provided input, as it disables XSS protection.

## Conditionals and Comparisons

### Basic Conditionals

```html
{% if user %}
    <p>Welcome, {{ user.name }}!</p>
{% else %}
    <p>Please log in.</p>
{% endif %}
```

### Comparison Operators

The template engine supports comparison operators in `{% if %}` conditions:

```html
<!-- Equality -->
{% if status == "active" %}
    <span class="badge active">Active</span>
{% endif %}

<!-- Inequality -->
{% if role != "guest" %}
    <a href="/admin">Admin Panel</a>
{% endif %}

<!-- Numeric comparisons -->
{% if count > 0 %}
    <p>You have {{ count }} items</p>
{% endif %}

{% if score >= 90 %}
    <span class="grade">A</span>
{% endif %}
```

### `elif` (Else If) Chains

Use `{% elif %}` for multi-branch conditions without deep nesting:

```html
{% if status == "draft" %}
    <span class="badge draft">Draft</span>
{% elif status == "published" %}
    <span class="badge published">Published</span>
{% elif status == "archived" %}
    <span class="badge archived">Archived</span>
{% else %}
    <span class="badge unknown">Unknown</span>
{% endif %}
```

### Logical Operators

Combine conditions with `and`, `or`, and `not`:

```html
{% if user.admin and user.active %}
    <a href="/admin">Admin</a>
{% endif %}

{% if is_premium or is_trial %}
    <p>Thank you for using premium features!</p>
{% endif %}

{% if not logged_in %}
    <a href="/login">Log in</a>
{% endif %}
```

## Template Includes

### Static Includes

Include another template using a string literal. Includes need a `TemplateEngine` or `TemplateContext`; a standalone `Template` cannot use them:

```html
{% include "partials/header.html" %}
<main>{% block content %}{% endblock %}</main>
{% include "partials/footer.html" %}
```

### Dynamic Includes

You can also include templates using a variable, enabling dynamic template composition:

```html
{% include current_chapter %}
```

With context:

```rust
# use toxi_template::Context;
let mut context = Context::new();
context.set("current_chapter", "chapters/01.html");
```

This is useful for rendering different partials based on route parameters or application state.

## Static File Serving

The template engine also includes utilities for serving static files:

```rust
use toxi::prelude::*;
use toxi_template::serve_static;

// Serves files from the "public" directory.
// Literal and :param routes still win over the catch-all, whatever the order.
let mut router = Router::new();
router.get("/*path", serve_static);
```

## Complete Example

Here's a complete example showing template usage in a web application:

```rust,no_run
use toxi::prelude::*;
use toxi_template::{Context, TemplateEngine};
use std::sync::Arc;

async fn home_page(State(engine): State<Arc<TemplateEngine>>) -> AnyResult<Response> {
    let mut context = Context::new();
    context.set("title", "Home Page");
    context.set("welcome_message", "Welcome to our application!");
    context.set("features", vec![
        "Easy to use",
        "Type-safe",
        "Full-featured"
    ]);

    let response = engine.render_response("home", &context)?;
    Ok(response)
}

async fn blog_page(State(engine): State<Arc<TemplateEngine>>) -> AnyResult<Response> {
    let posts = vec![
        json!({"title": "First Post", "date": "2025-01-01", "excerpt": "This is the first post"}),
        json!({"title": "Second Post", "date": "2025-01-02", "excerpt": "This is the second post"}),
    ];

    let mut context = Context::new();
    context.set("title", "Blog");
    context.set("posts", posts);

    let response = engine.render_response("blog", &context)?;
    Ok(response)
}

#[tokio::main]
async fn main() -> AnyResult<()> {
    // Set up template engine
    let mut template_engine = TemplateEngine::new();

    // Add some templates
    template_engine.add_template("home", r#"
        <!DOCTYPE html>
        <html>
        <head><title>{{ title }}</title></head>
        <body>
            <h1>{{ welcome_message }}</h1>
            <ul>
            {% for feature in features %}
                <li>{{ feature }}</li>
            {% endfor %}
            </ul>
        </body>
        </html>
    "#)?;

    template_engine.add_template("blog", r#"
        <!DOCTYPE html>
        <html>
        <head><title>{{ title }}</title></head>
        <body>
            <h1>{{ title }}</h1>
            {% for post in posts %}
            <article>
                <h2>{{ post.title }}</h2>
                <small>{{ post.date }}</small>
                <p>{{ post.excerpt }}</p>
            </article>
            {% endfor %}
        </body>
        </html>
    "#)?;
    // a real app would keep these in templates/ and use TemplateContext::new("templates")

    let mut router = Router::new();
    router.with_state(Arc::new(template_engine));
    router.get("/", home_page);
    router.get("/blog", blog_page);

    Server::new(router).listen("0.0.0.0:3000").await?;
    Ok(())
}
```

## Best Practices

1. **Organize Templates**: Keep templates in a dedicated directory (usually `templates/`)
2. **Use Base Templates**: Create base templates with common layout elements
3. **Context Management**: Use structured context data rather than individual variables
4. **Error Handling**: Always handle template rendering errors appropriately
5. **Caching**: `TemplateContext` parses the folder once and reuses it; call `reload()` to pick up edited files
6. **Security**: The template engine automatically escapes HTML to prevent XSS

## Security Considerations

The Toxi template engine includes built-in security features:

- Automatic HTML escaping (`&`, `<`, `>`, `"` and `'`) to prevent XSS
- Each render gets its own `Context`, so data from one request does not leak into another

Remember to always validate and sanitize user input before passing it to templates, especially when dealing with dynamic content.

## Custom Filters

You can register custom filters to extend the template engine with project-specific transformations:

```rust
use toxi_template::{TemplateEngine, Context};
# fn main() -> Result<(), toxi_template::TemplateError> {

let mut engine = TemplateEngine::new();

// Register a custom filter
engine.register_filter("shout", |s: &str| s.to_uppercase() + "!!!");

// Register a date formatting filter
engine.register_filter("short_date", |s: &str| {
    // your date formatting here
    format!("Date: {}", s)
});

engine.add_template("greeting", "{{ name | shout }}")?;

let mut context = Context::new();
context.set("name", "hello");

let html = engine.render("greeting", &context)?;
assert_eq!(html, "HELLO!!!");
# Ok(())
# }
```

Custom filters are applied the same way as built-in filters using the pipe (`|`) syntax in templates.