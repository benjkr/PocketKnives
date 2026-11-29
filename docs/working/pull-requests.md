# Commits, pull requests, merges and releases

Read before committing, branching, opening or updating a PR, merging, tagging, or posting on GitHub.

## Branches and commits

- Every change, docs included, is made on its own named branch (`t3/<topic>`), never on `master`.
  Never push to `master` unless the user asks in that request; an earlier yes doesn't carry over.
- Commit finished work, with a message that says what changed and why, plus the harness's
  attribution trailer.
- The remote is `origin`, benjkr/PocketKnives on GitHub (public). Push only when the user asks.
  The original repos (`quicksnip`, benjkr/quicktooth) are left as they are: never push to them
  from here.

## Pull requests

- "Make PR" means: push the branch, open the PR from `.github/pull_request_template.md`, and link it
  in T3 (`link_pull_request`).
- The description shows the latest state: after a push that changes what the PR does or looks
  like, rewrite it and update its media. Visible changes carry the blade's preview media (a GIF or
  stills, before/after when it replaces something).
- Stacked PRs: base each on the branch below it. After the lower one merges, retarget the next
  (`gh pr edit <n> --base master`), check it's mergeable, then merge.
- A comment posted on GitHub by an agent goes out under the user's account, so it starts by saying
  it's Claude, commenting on their behalf.

## Merging

- Only when the user asks. Use merge commits, one PR at a time, in stack order. Then fast-forward
  the local `master` and free the build folders ([development](development.md#building)).
- After merging, nothing gets installed automatically. The user's PC runs only `master`, from a
  tag once releases are tagged ([live testing](live-testing.md)).

## Releases (when the user wants one)

- The suite is released as one: the PocketKnives installer, tagged `vX.Y.Z` from the suite's
  version (`[workspace.package]` in the root `Cargo.toml`). No per-blade tags; each blade keeps
  its own version (where it lives is in its build spec) and the release notes list them.
- Bump the suite's version, and each blade's version that changed, in a PR; merge it; then
  `installer/release.ps1` builds and `-Publish` uploads ([installer](../specs/installer.md#releases)).
- `-Publish` pushes a tag and a draft release: run it only when the user asks in that request,
  after showing them the notes. Publishing the draft is theirs to do or ask for.
