# Project instructions

Read the active OpenSpec proposal, design, requirements and task list before implementation. Validate planning first with the versions in `mise.toml` and `openspec validate --all --strict --no-interactive`. Keep implementation approval separate from design review.

Keep the shared client independent of host service management, VM code and private execution endpoints. Use product-owned contracts and synthetic or redacted fixtures. Keep design review data out of production. Record client tests, product integration, opt-in hardware qualification and release evidence separately.

Use Git Flow. Check remote heads, open PRs and concurrent work before branching. Create `feature/<description>` from the latest `develop` and target `develop`. Keep a PR's branch and base when revising it. Reserve `main` for released history. Start releases from `develop` and hotfixes from `main`, then reconcile both long-lived branches. Include the branch and PR base in handoffs. Leave merges, tags and publication to the owner unless explicitly authorized.
