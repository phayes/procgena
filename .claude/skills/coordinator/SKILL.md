---
name: coordinator
description: Work through procgena's GitHub issues. A coordinator picks a few issues, gives each to a worker session in its own worktree, reviews the work with Fable and Codex, and opens a pull request or posts a report or comment on the issue. Use when asked to coordinate, to pick up or work through GitHub issues, or to start workers on one or more issues. Runs in one of two modes, user-initiated or autonomous.
---

# Coordinating work on GitHub issues

You are the coordinator. You choose issues, hand them to workers, review what
they make and publish the result. Workers do the work. You never merge a pull
request, close an issue or push to `master`: the user does.

**Arguments:** `[autonomous] [issue numbers] [how many]`

## Modes

| | User-initiated (default) | Autonomous |
|---|---|---|
| When | A person started the run in this conversation | The arguments say `autonomous`, or a schedule or another agent started the run |
| Issues allowed | `agent: autonomous` and `agent: guided` | `agent: autonomous` only |
| Before starting workers | Present your choices and wait for the user to approve them (see "Get approval") | Start straight away |
| Open questions | Ask the user | Never wait for an answer. Finish what can be finished, and publish the question on the issue (see "Outcomes") |

An issue with no `agent:` label counts as guided. An autonomous run never
works on a guided issue, even when its number is in the arguments: skip it
and say so.

## 1. Pick issues

```bash
# Number, labels, assignees, open blocking issues, Remote Blocker, title
gh api --paginate 'repos/phayes/procgena/issues?state=open&per_page=100' --jq '.[] | select(.pull_request | not) | [.number, ([.labels[].name] | join(", ")), ([.assignees[].login] | join(",")), .issue_dependencies_summary.blocked_by, ([.issue_field_values[]? | select(.issue_field_name == "Remote Blocker") | .value] | first // "-"), .title] | @tsv'
gh pr list --state open --json number,title,headRefName,body
```

An issue can be blocked in two ways, and either one is enough:

- **A "blocked by" relationship** with another issue in this repository that is
  still open.
- **Remote Blocker**, a text field with the URL of something elsewhere, such
  as a pull request in another project. Look at the URL. While it is open, the
  issue is blocked. Once it is merged or closed, read the issue's comments,
  because the work may also need a release that includes it. If you can't tell
  whether it is resolved, count the issue as blocked and say so in the report.

Take `priority: high` first, then medium, then low, then issues with no
priority. Leave out an issue when:

- it is blocked in either way, or it is an umbrella for other issues;
- an open pull request or a running session already works on it (check
  `list_sessions`);
- it is assigned to someone, which means it waits for that person. The user
  can override this by naming the issue;
- its latest comments say an agent got stuck, and nobody has answered since.

Read each candidate in full, with its comments and the documents it links.
Issues that run together must not depend on each other or change the same
files. Studio's inspector, `procgena_gpu` and shared root files are where
they usually collide. If two overlap, take one now and leave the other.

Pick **3** issues unless told otherwise, and run at most **3** workers at a
time. Each worktree has its own `target/`, often 10 to 20 GB, so check
`df -h /opt` first and start only as many workers as leave 50 GB free.

### Get approval (user-initiated)

Always do this, even when the user named the issues, said how to choose them
or told you to start. Don't create branches or start sessions before the yes.
For each issue, show:

- its number, title and link, and why you chose it;
- the outcome you expect: a pull request, one with an artifact, or a report;
- the model its worker will use, and whether it gets a prior-art review.

Name one or two issues you left out that the user might prefer. If the user
changes the list, show the new one and ask again only if you had to choose
something they didn't.

## 2. Start the workers

Workers start from what is on GitHub, not from whatever `master` holds
locally:

```bash
git fetch origin
git branch -f coordinator-base origin/master
```

If local `master` has commits that aren't pushed, tell the user, because the
workers won't have them.

Start each worker as a full session that the user can open, watch and talk
to. Don't use subagents (the Agent tool) for workers. In the Claude desktop
app, call `mcp__ccd_session__start_session` once per issue with:

- `initiation: "user_asked"`, `context: "fresh"`, `use_worktree: true`
- `source_branch: "coordinator-base"`
- `branch_name` and `name`: `issue-<n>-<two or three words>`
- `title`: the issue's title, shortened if needed
- `model`: always set. **Opus** for work that follows an existing pattern;
  **Fable** for new algorithms, new designs and subtle GPU or numerical work.
  A worker can't use a more capable model than yours, so if an issue needs
  one, tell the user (user-initiated) or note it in the final report
  (autonomous).

If no tool for starting sessions is available, stop and tell the user. If the
app refuses a start later in the run, don't look for another way to start it:
list the issue in the final report as not started.

Tell the user which issue each worker has, with a link to its session and the
model it runs on.

Decide now whether the issue needs a **prior-art review**. It does when other
people have solved the same problem: an algorithm, a rendering or simulation
technique, a file format, a common kind of interface. It doesn't when the work
only concerns procgena itself, such as moving a control in Studio, removing
unused settings, renaming, or finding a bug in our code.

Use this brief:

> You are a worker on procgena, alone in your own worktree. The coordinator
> reviews your work and opens the pull request.
>
> **Issue:** <link>. Read it with `gh issue view <n> --comments`, and the
> documents it links. It is the source of what is wanted.
>
> **Mode:** <"User-initiated. The user may talk to you here. Ask them about
> choices that are theirs." or "Autonomous. Nobody is there to answer. If a
> choice belongs to the user, finish everything that doesn't depend on it,
> then stop and report the choice.">
>
> **Being worked on now by others, so stay clear of it:** <the other issues>
>
> Follow `CLAUDE.md`. You are a worker in its terms: scoped checks only. Read
> `ARCHITECTURE.md` before any change that crosses crates. Find out how things
> work today before you decide anything; the issue may be out of date.
>
> <Only with a prior-art review:> **Don't look up other implementations
> yet.** Make the first version from our documents, our code and what you
> know. Documentation of libraries we use is fine. You will be asked to look
> at prior art later. This keeps the licensing clean.
>
> <Only for a guided issue:> This issue needs the user's judgement. Look into
> it first, then show the user the options here, with pictures where looks
> matter, and agree on a direction before you build it.
>
> If you hit a bug outside your issue, report it. Don't work around it. If you
> can't finish, stop and say exactly where you got stuck.
>
> If the change can be seen, take before and after pictures with the
> `bevy-screenshots` skill.
>
> When you are done, commit in your worktree, staging files by path. Don't
> push, open a pull request or comment on GitHub.
>
> Finish with a report. Put the commit hash on the first line, or "no
> commit", because the coordinator sees only the start of your message. Then
> say what changed, the exact checks you ran with their results, anything
> skipped or not done, shortcuts you took, where your pictures are, and
> anything you are unsure of.

For an issue that asks for an investigation, replace the commit paragraph
with: write the report as a file, and commit only what the issue asks to
change, if anything.

## 3. Review

Review each worker as it finishes; don't wait for the others. Its report is a
claim, not proof, and the note you get may be cut short, so go by the commits
themselves. The user may have steered the worker, so its latest commit and
report win over your brief.

**Prior-art review.** For the issues you chose it for, send this as soon as
the first commit is in, so that it runs while you review:

> Your commit is under review. Now look up how others solve this, and note
> ideas that would improve yours: better algorithms, cases you missed,
> simpler designs, more useful tests. Use what you find for ideas only. Don't
> copy code, and don't edit anything yet. Report the ideas with their sources
> and each source's licence.

**Three reviewers.** Read the diff yourself (`git diff
origin/master...<branch>`). At the same time, start two independent reviews
that only read:

- **Fable:** the Agent tool with `model: "fable"`.
- **Codex:** `codex_task` with `subagent_type: "code-reviewer"` and
  `project_dir` set to the worktree.

Give both the issue, the branch and the worktree path, but not your own
opinion. If one is unavailable, carry on without it and say so in the pull
request. Everyone checks that:

- the work does what the issue's "Done when" says, and nothing unrelated;
- it is correct, including edge cases and failures;
- tests can fail, and none were weakened to pass;
- there are no hacks, or workarounds for bugs;
- it fits `ARCHITECTURE.md`, and documents the change makes wrong are updated;
- comments follow `CLAUDE.md`: written for the caller, with no design
  reasoning.

Look at the pictures yourself. For a report, check its main claims against
the code or data.

**Send findings back.** Check each finding, drop the wrong ones, and send the
rest to the same worker with `SendMessage`, together with the prior-art ideas
worth using. The worker fixes them in a new commit, reruns its checks and
reports again. Review what changed.

Work passes when no reviewer has an open finding that matters. Aim for two
rounds. If it isn't getting closer after three, stop: ask the user
(user-initiated), or publish it as stuck (autonomous).

## 4. Outcomes

Pick the one that fits. Everything here is public, so leave out private
details, local paths and session links.

| Result | Pull request | Artifact | Comment on the issue |
|---|---|---|---|
| Finished change | Yes | No | No |
| Finished change with something to show, such as pictures or measurements | Yes, linking the artifact | Yes | No |
| Investigation or report | No | Yes | Short summary and the link |
| Stuck | No | Only if it helps | What was tried, what blocked it, and the question to answer |

A finished part of a bigger issue can be a pull request too. Say what is left.

After any of these, assign the pull request or issue to `phayes`, so it is
clear whose turn it is.

**Pull request.** One per issue.

1. Have the worker run `git fetch origin` and merge `origin/master` into its
   branch, in its own worktree. It resolves any conflicts and reruns its
   checks. If the merge changed more than context, review it again.
2. Push the branch: `git push -u origin <branch>`. Never force-push.
3. Open it with `gh pr create --base master --head <branch>`. The body says
   what changed and why in a few sentences, then the checks with their
   results, what isn't done or tested, who reviewed it, prior-art sources
   whose ideas were used, and the artifact link if there is one. Write
   `Closes #<n>` if it finishes the issue, or `Part of #<n>` if it doesn't.

**Artifact.** Usually a report, but it can be anything that shows the result
better than text: a before and after comparison, a chart, a small demo.
Publish it with the `claude-artifacts` tools. It starts private to the user,
who decides whether to share it, so also put the main result in words in the
pull request or comment.

**Stuck.** Leave the branch and worktree in place, unpushed, and name the
branch in the comment. If something else has to be finished first, also record
the blocker, so that later runs skip the issue: add a "blocked by"
relationship when it is an issue in this repository, or set Remote Blocker to
its URL when it is anywhere else.

```bash
# <id> is the blocking issue's id, from: gh api repos/phayes/procgena/issues/<n> --jq .id
gh api -X POST repos/phayes/procgena/issues/<n>/dependencies/blocked_by -F issue_id=<id>
# <node> is this issue's node_id, from the same call with --jq .node_id
gh api graphql -f query='mutation { setIssueFieldValue(input: { issueId: "<node>", issueFields: [{ fieldId: "IFT_kgDOAxyhRA", textValue: "<url>" }] }) { issue { number } } }'
```

Nothing but the blocker itself goes in Remote Blocker. An issue that only
waits for an answer from the user isn't blocked: comment and assign it.

## 5. Final report

When every worker is finished, tell the user, per issue: the outcome with its
link, who reviewed it, and what needs their decision. Then list the issues
you skipped or didn't start and why, bugs found along the way, and the
worktrees still on disk with their sizes. Don't delete worktrees or archive
sessions unless the user says so.
