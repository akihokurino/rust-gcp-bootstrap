# CLAUDE.md

Follow [AGENTS.md](AGENTS.md).

- `api` contains Actix Web and async-graphql. Keep regular and admin operations in their respective schemas.
- `app` contains the domain, adapter traits, Firestore repositories, and infrastructure clients.
- Cloud Run workers have their own crates and use `app` for shared domain types and initialization.
- Use Application Default Credentials for local and cloud access. Configure credentials and deployment environment outside source control.
- Use `mise exec -- make check` to run the workspace checks.
