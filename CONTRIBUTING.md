# Contributing

Open a focused issue describing the offline workflow and acceptance criteria. Use fictional examples. Discuss changes to storage, IPC, permissions, dependencies and model runtimes first. Report security issues privately as described in SECURITY.md.

Fork the repository, branch from main, follow AGENTS.md and include regression tests. Use Conventional Commits such as `fix(storage): preserve timestamps on restore`. Document limitations and any architecture decisions. By submitting code you agree to license it under Apache-2.0. Retain third-party notices and use only assets you can distribute.

Build instructions live in the README. Prefer stable Rust, strict TypeScript and locked dependencies. Run applicable checks locally and include the exact commands, platform and outcome in the PR. Reviews should check resource use, accessible interaction, Arabic and English rendering, permission boundaries and restore safety. Keep generated packages, real user data and secrets outside Git.
