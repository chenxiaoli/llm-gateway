# Retiring the v2 (SaaS) Line — Design

## Goal

Remove the v2 line from the repository and restore the git-flow branch layout
the project documents (`main` / `develop` / `feature/*` / `release/*`), with the
self-hosted gateway as the only product line.

v2 was the multi-tenant / SaaS variant: orgs, members, email invitations,
platform-admin impersonation, cross-org isolation, per-org budgets, per-org
default rate limits, and the `model=auto` capability router. The evidence says
that variant is not real:

- **No deployment.** v2 was released exactly once (`v2.0.0`, 2026-07-07).
  `v2.1.0` never produced a release page — its CI run died on the retired
  `macos-14` runner, so the release job was skipped.
- **Dormant.** The last commit on `main` is `4885851` (2026-07-28). Since
  2026-08-01: `main` has 0 commits, `release-1.x` has 61 and eight releases
  (v1.8.7 → v1.9.1).
- **Contradicted by the product's own positioning.** The 1.x site states:
  *"Everything stays in your own docker instances and database. There is no
  SaaS, no hosted backend, and no data ever flows to us."* All three editions
  (Community $0 / Team $699 per year / Enterprise) are self-hosted; the
  pricing is support plans and a commercial licence, not a hosted tier.
- **It is the default branch.** Forks and pull requests currently land on the
  dead line.

The SaaS work itself was substantial — 253 commits on `develop` across eight
phases, each with its own spec and plan. It is deliberate, well-built work
that was never deployed and that the 1.x product line explicitly contradicts.
None of it is ported; all of it stays retrievable from the archive branch.

## Goals

- One product line, released from `main`.
- `main` carries the self-hosted gateway (1.9.1), so forks and pull requests
  land on the code that actually ships.
- `develop` is the integration branch again, and `feature/*` / `release/*`
  branches work the way the project's own documentation describes.
- The v2 code is gone from every branch tip, but every v2 commit — including
  the SaaS specs and plans — stays reachable through `archive/v2-saas`.
- No published tag moves or disappears.

## Non-goals

- Porting anything from v2. `model=auto` capability routing was considered
  and deliberately dropped for now: the 1.x line tells the fallback-chain
  story instead (the landing copy was changed from "capability routing" to
  "real v1.x fallback chains"), and the feature remains recoverable from the
  archive branch. The SaaS machinery — orgs, members, invitations, SMTP,
  impersonation, per-org budgets, the impersonation janitor — is not ported
  either.
- Rewriting git history. No `filter-branch`, no rebasing of published tags.
- Changing the release process itself, the tagging scheme, or the changelog
  format.

## Anti-goals

Any of these makes the change a failure even if the branches end up pointing
where we want them:

- A published tag moves or becomes unreachable. `v1.8.x` and `v1.9.x` tags
  must keep pointing at the same commits.
- The v2 tip (`4885851`) stops being reachable. It carries no tag — it is
  kept alive by `archive/v2-saas` and by nothing else.
- `main` still points at v2 code afterwards.
- A force-push that loses commits. The v2 history must stay reachable through
  `archive/v2-saas`.
- `develop` ends up as a stale, diverged branch — the footgun of a branch that
  was rolled back but never re-synced.

## Constraints

- `main` is the default branch; changing its content is a force-push.
- The repository is public. Unreferenced objects are not reliably available
  after GitHub's grace period; forks and clones keep them, but that is not
  something to rely on.
- The 1.x work lives on `release-1.x`, which descends linearly from
  `d90d28c` — the commit where the two lines diverged. That makes the
  rollback a fast-forward, not a rewrite of unrelated history.
- `release-1.x` is not a git-flow release branch: it is a long-lived
  maintenance line that every v1.x tag is cut from. Under the restored flow
  it has no role left.

## Approaches

### 1. Roll back to the fork point, then merge the 1.x line into it (chosen)

```
git push origin 4885851:refs/heads/archive/v2-saas   # ① archive first
git push origin d90d28c:main --force                 # ② main back to the fork point
git push origin release-1.x:main                     # ③ fast-forward: 1.9.1 merges into main
git push origin release-1.x:develop                  # ④ develop = 1.9.1 (integration point)
git push origin :refs/heads/release-1.x              # ⑤ release-1.x retires
```

Step ② is a force-push, but step ③ is a plain fast-forward: `main`'s history
becomes the real lineage `v1.8.4 → v1.8.5 → … → v1.9.1`, and GitHub shows it
as an ordinary push rather than a rewrite. The archive branch is created
*before* the force-push, because `4885851` is the one commit that no tag
points at.

### 2. Force `main` straight to `release-1.x`

Same end state, but `main`'s history is rewritten wholesale and the "1.9.1
merges into main" step never appears as a push. Rejected: the history reads
like a branch was repointed rather than like the 1.x work was merged.

### 3. Leave `main` alone, rename it to `archive/v2-saas`, promote `release-1.x`

No force-push, `main`'s history is never rewritten. But the default branch
question stays open, the repo keeps a dead line at the top of the branch list,
and the git-flow layout is not restored.

## The decisions

- **Approach 1.**
- `archive/v2-saas` → `4885851` (the v2 tip). It contains `develop`'s 253
  SaaS commits as well as `main`'s v2 line, since `develop`'s tip is an
  ancestor of `4885851`. It is created before the force-push.
- `main` → the content of `release-1.x` (1.9.1), reached by a fast-forward
  after the rollback. The default branch setting does not change.
- `develop` → the same commit as `main` (1.9.1). This is the canonical
  post-release git-flow state: `main` and `develop` are level, feature
  branches start from `develop`, and a release branch is cut from `develop`.
- `release-1.x` is deleted. Its content is in `main`; every tag it carried
  (`v1.8.0` … `v1.9.1`) stays where it is and now hangs off `main`'s history.
- No published tag is moved or deleted. `v2.0.0` and `v2.1.0` keep pointing
  at their commits, which keeps the v2 release history reachable too.
- The stale per-release branches from earlier versions (`release/0.8.0`,
  `release/0.9.5`, `release/0.9.6`, `release/1.7.2`, `release/2.0.0`) are
  removed as well — they are leftovers from releases whose step-5 cleanup was
  skipped, and their commits are reachable from the tags.
- Nothing is ported from v2, including `model=auto`. If it is wanted later it
  comes out of `archive/v2-saas`.
- The CHANGELOG gets one line recording that the v2 line is retired, so
  anyone tracking branches — or still running a v2 image — sees it.

## Consequences for the release flow

Unchanged in shape, but with the branches it was written for:

- feature branch off `develop` → merge into `develop`
- when releasing: cut `release/X.Y.Z` from `develop`, bump the versions,
  write the changelog → merge into `main` (this push runs CI) → merge back
  into `develop` → tag `vX.Y.Z` (this push runs the release build) → delete
  the release branch

One thing this fixes: for the last four months every commit landed on
`release-1.x`, and the workflow only triggers on pushes to `main` and on
`v*` tags — so **none of those 61 commits was covered by CI**. Under the
restored flow, every path that reaches `main` runs CI, and pull requests to
`main` run it as well.

## What the builder does

1. Create the archive branch first:
   `git push origin 4885851:refs/heads/archive/v2-saas`
2. Roll `main` back to the fork point:
   `git push origin d90d28c:main --force`
3. Fast-forward `main` to the 1.x line:
   `git push origin release-1.x:main`
4. Point `develop` at the same commit:
   `git push origin release-1.x:develop`
5. Delete the branches that no longer have a role:
   `git push origin :refs/heads/release-1.x` and the stale `release/*`
   branches
6. Verify:
   - `gh repo view --json defaultBranchRef` → still `main`
   - the tip of `main` equals the tip of `develop` equals `644509b`
   - `git ls-remote` shows `archive/v2-saas` at `4885851`
   - `git ls-remote --tags` shows every existing tag at its old commit
   - `git log --oneline main | head` shows the v1.8.4 → v1.9.1 lineage
7. Add the CHANGELOG entry and commit it on `main` (and `develop`).
