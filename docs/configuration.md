# Configuration

Toxi reads configuration from three places and treats them as one: the
process environment, a `.env` file, and `toxi.toml`. Your code asks for a
value by name and does not care which of them answered.

```rust
use toxi_config::Config;
# fn main() -> Result<(), Box<dyn std::error::Error>> {

let config = Config::load()?;

let port: u16 = config.get("server.port").unwrap_or(3000);
let token = config.var("GITHUB_CLIENT_ID");
let level = config.var_or("LOG_LEVEL", "info");
# Ok(()) }
```

## Which source wins

Highest priority first:

1. Real environment variables
2. `.env` entries
3. The flat `[env]` table in `toxi.toml`
4. The known sections: `[app]`, `[server]`, `[database]`, `[cache]`,
   `[queue]`, `[security]`
5. Custom namespaced tables, anything else at the top level

A section becomes an uppercase variable prefix, so `url` under `[database]`
is also reachable as `DATABASE_URL`, and `api_key` under `[my_service]` as
`MY_SERVICE_API_KEY`. That is what makes `toxi.toml` and `.env`
interchangeable: a value can live in either and both spellings find it.

Only two names are read by the framework for itself: `TOXI_ENV` and
`TOXI_SKIP_DOTENV`. No variable name is forced on your application.

## Naming a variable instead of holding one

A value in `toxi.toml` can point at an environment variable rather than
contain it:

```toml
[database]
url = "$DATABASE_URL"

[github]
client_id = "${GITHUB_CLIENT_ID}"
client_secret = "${GITHUB_CLIENT_SECRET}"
callback = "${PUBLIC_URL:-http://localhost:3000}/auth/oauth/github/callback"
```

This is how a deployment on a platform that only offers a settings
dashboard keeps its secrets out of the repository. The file carries the
shape of the configuration, names every value the application needs, and
can be reviewed in a pull request without a single credential in it. The
platform carries the values.

The rules:

- `$NAME` and `${NAME}` are the same thing. Use the braces when the name
  runs into other text, as in `${PUBLIC_URL}/callback`.
- `${NAME:-default}` falls back when nothing sets the name. Use it for
  anything a developer should be able to run without.
- A name with no value and no default **stops the load**, and the error
  names both the variable and the key that wanted it. A half-expanded
  connection string would otherwise fail somewhere that says nothing about
  the cause.
- An exported but empty value counts as unset and falls through to the
  default, because a dashboard that presents a blank box for every setting
  would otherwise defeat them.
- `$$` is a literal dollar, and a dollar that is not followed by a name is
  left alone, so a password may contain one.

Expansion happens when the file is read, after `.env` has loaded, so a
`.env` entry satisfies a `$NAME` just as a real environment variable does.

## Reading values

Two accessors, for two different questions.

`get` takes a dotted path into the configuration structure:

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
# let config = toxi_config::Config::load()?;
let port: u16 = config.get("server.port").unwrap_or(3000);
let timeout: u64 = config.get("my_service.timeout_ms").unwrap_or(5000);
# Ok(()) }
```

`var` takes the name of an environment variable:

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
# let config = toxi_config::Config::load()?;
let id = config.var("GITHUB_CLIENT_ID");               // Option<String>
let level = config.var_or("LOG_LEVEL", "info");        // String
let port: u16 = config.var_as("PORT").unwrap_or(3000); // parsed
let configured = config.is_set("SENTRY_DSN");          // bool
# Ok(()) }
```

They overlap deliberately. A plain name that the configuration structure
does not carry falls through to the environment, so `get("GITHUB_CLIENT_ID")`
finds what the host exported, parsed into whatever type you asked for. Use
`var` when you mean an environment variable, because the call then says so.

An empty value counts as unset in both. A host that exports `FOO=` means
"no value", not "the empty string".

When a missing value should stop the program rather than fall back:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
# let config = toxi_config::Config::load()?;
let secret = config.get_required::<String>("security.jwt_secret")?;
let port = config.get_u16("server.port")?;
let debug = config.get_bool("app.debug")?;
# Ok(()) }
```

## Environments

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
# let config = toxi_config::Config::load()?;
if config.is_production() {
    // ...
}
# Ok(()) }
```

`environment()` returns `Production`, `Development` or `Testing`, taken from
`TOXI_ENV`, then `ENVIRONMENT`, then `[app] environment` in `toxi.toml`. `prod` and
`test` are accepted as short forms; any other name, `staging` included,
reads as `Development`.

**A config that says nothing is production.** Development is something you
ask for, and `toxi dev` sets `TOXI_ENV=development` for you. This matters
beyond a boolean: the debug error page carries the internal error, and a
deployment that forgot to set anything must not serve it.

## A worked example

`toxi.toml`, committed:

```toml
[app]
name = "my-service"

[server]
host = "0.0.0.0"
port = 8080

[database]
url = "$DATABASE_URL"

[github]
client_id = "$GITHUB_CLIENT_ID"
client_secret = "$GITHUB_CLIENT_SECRET"
callback = "${PUBLIC_URL:-http://localhost:3000}/auth/oauth/github/callback"
```

`.env`, not committed, for local work:

```env
DATABASE_URL=postgres://localhost/my_service_dev
GITHUB_CLIENT_ID=Iv1.localdevclient
GITHUB_CLIENT_SECRET=localdevsecret
```

In production the same three names are set on the host or in the platform's
dashboard, `PUBLIC_URL` as well, and nothing else changes. The port can be
overridden by the host without touching the file, because a real environment
variable outranks the section.

```rust,no_run
# use toxi_config::Config;
# fn main() -> Result<(), Box<dyn std::error::Error>> {
let config = Config::load()?;

let client_id = config.var("GITHUB_CLIENT_ID")
    .ok_or("GITHUB_CLIENT_ID is not set")?;
let callback = config.get::<String>("github.callback")
    .ok_or("github.callback is not set")?;
# Ok(()) }
```

## Loading from somewhere else

`Config::load()` reads `toxi.toml` from the working directory.
`Config::load_from(path)` reads a file you name. Both load `.env` first
unless `TOXI_SKIP_DOTENV` is set, and both apply `$VAR` expansion.

Configuration is read once. The crate does not watch files; call
`Config::load` again if you want it re-read.
