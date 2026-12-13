# Security policy

## Supported versions

Only the latest released minor version receives fixes (0.x: the latest 0.y).

## Reporting a vulnerability

Do not open a public issue. Use **private vulnerability reporting**: the *Security* tab of this
repository, then *Report a vulnerability* (GitHub Security Advisories).

Include the crate and version, a minimal reproduction, and the impact you see (memory safety is
not expected in safe Rust, so typical reports are panics on untrusted input, unbounded memory or time,
flaws in the compiler or the executors (`techne-compile`, `techne-rt-*`), a sandbox escape, and wrong results with security impact).

## What to expect

- Acknowledgement within 3 working days.
- First assessment (accepted, needs more information, or declined with reasons) within 10 working days.
- For accepted reports, a fix and a coordinated advisory; we aim to release within 30 days for high
  severity and 90 days otherwise. Reporters are credited unless they prefer not to be.
