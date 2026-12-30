# Security Policy

These are example applications built on [Toxi](https://github.com/toxi-rs/toxi).
They track the latest Toxi 4.x release, and only the `main` branch is
supported.

## Reporting a vulnerability

Please do not open a public issue.

- A problem in one of these apps: open the **Security** tab of this
  repository and choose **Report a vulnerability**.
- A problem in the framework itself: report it the same way on
  [toxi-rs/toxi](https://github.com/toxi-rs/toxi/security), or on the
  repository of the affected crate under [toxi-rs](https://github.com/toxi-rs).

Include what is affected, steps to reproduce it, and the impact you expect.
We reply within a few days, agree on a fix and a disclosure date with you,
and publish a GitHub security advisory when the fix is out. Reporters are
credited unless they ask not to be.

## Running the apps

The apps are examples. Before running one in public, set real secrets in
the environment (never the sample values), keep `TOXI_ENV` unset or set to
`production`, and review its `GUIDE.md` for what it exposes.
