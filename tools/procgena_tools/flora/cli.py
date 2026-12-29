"""Command line: `flora-merge status` and `flora-merge record`."""

from __future__ import annotations

import argparse
import dataclasses
import json
import sys

import yaml

from .history import RECORD, WORKING_TREE, History, HistoryError, Status, git

DESCRIPTION = """\
Shows which Flora recipes have changed since they were last merged with
ProcThreeTree, and records each merge in flora/upstream.yml.
"""
HEADER = """\
# Which ProcThreeTree release each Flora recipe was last merged with. Read by
# `uv run --project tools flora-merge status` and written by `flora-merge record`.
"""
VERDICTS = {
    "fast-forward": "unchanged by us: take ProcThreeTree's version",
    "look": "a commit names it, or changed code that checks for it: read that first",
    "merge": "changed by us: merge by hand",
}


def main(argv: list[str] | None = None) -> None:
    """Run the command named on the command line; exits non-zero on failure."""
    parser = argparse.ArgumentParser(prog="flora-merge", description=DESCRIPTION)
    commands = parser.add_subparsers(required=True, metavar="COMMAND")

    p = commands.add_parser("status", help="say which recipes are safe to replace, and list our commits to the others")
    p.add_argument("plants", nargs="*", help="recipe keys or species names (default all)")
    p.add_argument("--verdict", choices=VERDICTS, help="list only these recipes")
    p.add_argument("--shared", action="store_true", help="also list commits to code that any plant may use")
    p.add_argument("--json", action="store_true", help="print every selected recipe as JSON")
    p.set_defaults(run=run_status)

    p = commands.add_parser("record", help="record that recipes, or the whole catalogue, were merged")
    p.add_argument("plants", nargs="*", help="recipe keys or species names (default the whole catalogue)")
    p.add_argument("--version", required=True, help="the ProcThreeTree release merged, such as 2.31.0")
    p.add_argument("--revision", required=True, help="the full ProcThreeTree commit id of that release")
    p.add_argument("--commit", default="HEAD", help="the Procgena commit that holds the merge (default HEAD)")
    how = p.add_mutually_exclusive_group()
    how.add_argument("--took-upstream", action="store_true", help="these plants are now exactly ProcThreeTree's")
    how.add_argument("--kept", metavar="WHAT", help="what these plants keep of ours, such as 'leaves and flowers'")
    p.set_defaults(run=run_record)

    args = parser.parse_args(argv)
    try:
        args.run(args)
    except HistoryError as error:
        sys.exit(f"error: {error}")


def select(statuses: list[Status], plants: list[str]) -> list[Status]:
    """The recipes that `plants` name, by key or species. Fails on a name that matches none."""
    chosen: dict[str, Status] = {}
    for plant in plants:
        found = [s for s in statuses if plant.casefold() in (s.key.casefold(), s.species.casefold())]
        if not found:
            raise HistoryError(f"no Flora recipe or species is called {plant!r}")
        chosen |= {s.key: s for s in found}
    return list(chosen.values()) if plants else statuses


def run_status(args: argparse.Namespace) -> None:
    history = History()
    chosen = select(history.statuses(), args.plants)
    if args.verdict:
        chosen = [s for s in chosen if s.verdict == args.verdict]
    if args.json:
        print(json.dumps([dataclasses.asdict(s) for s in chosen], indent=2, ensure_ascii=False))
        return

    # Listing every untouched recipe would bury the others, unless they were asked for.
    merged = history.record["merged"]
    print(f"Last merged: ProcThreeTree {merged['version']} in {merged['commit'][:8]}")
    if history.record["plants"]:
        print(f"Merged since then, one at a time: {len(history.record['plants'])} recipes")
    everything = bool(args.plants or args.verdict)
    for status in chosen:
        if everything or status.verdict != "fast-forward":
            print_status(status)
    print()
    for verdict, meaning in VERDICTS.items():
        print(f"{sum(s.verdict == verdict for s in chosen):5} {verdict:13} {meaning}")

    shared = history.shared()
    print(f"\n{len(shared)} commits also changed code or shaders that any plant may use.", end="")
    print(" List them with --shared." if not args.shared else "")
    if args.shared:
        for commit in shared:
            print(f"  {commit.short} {commit.date} {commit.subject}")


def print_status(status: Status) -> None:
    print(f"\n{status.key} ({status.species}): {status.verdict}")
    for note in status.notes:
        print(f"  - {note}")
    for change in status.changes:
        where = ", ".join(dict.fromkeys(change.places))
        print(f"  {change.commit.short} {change.commit.date} {change.commit.subject} [{where}]")


def run_record(args: argparse.Namespace) -> None:
    if args.plants and not (args.took_upstream or args.kept):
        raise HistoryError("say what the plants are now, with --took-upstream or --kept")
    if not args.plants and (args.took_upstream or args.kept):
        raise HistoryError("name the plants that --took-upstream or --kept is about")
    if len(args.revision) != 40:
        raise HistoryError("--revision needs the full 40-character commit id")
    history = History()
    if any(c.id == WORKING_TREE for c in history.commits):
        raise HistoryError("commit your Flora changes first, so that the record can point at them")
    statuses = history.statuses()
    record = history.record
    merge = {"version": args.version, "revision": args.revision, "commit": git("rev-parse", args.commit).strip()}

    if args.plants:
        for status in select(statuses, args.plants):
            # A copy, because YAML writes a shared entry as a reference.
            record["plants"][status.key] = dict(merge)
            if args.kept:
                record["ours"][status.key] = args.kept
            else:
                record["ours"].pop(status.key, None)
    else:
        # The next merge starts counting from here, so remember now what is ours.
        for status in statuses:
            if status.verdict != "fast-forward" and status.key not in record["ours"]:
                commits = ", ".join(c.commit.short for c in status.changes)
                record["ours"][status.key] = f"Changed in {commits}"
        record.update(merged=merge, plants={}, rewrites={})
    RECORD.write_text(HEADER + yaml.safe_dump(record, sort_keys=False, allow_unicode=True, width=1000))
    count = len(select(statuses, args.plants))
    print(f"Recorded {count} recipes as merged with ProcThreeTree {args.version}.")
