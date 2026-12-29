"""Compares each Flora recipe with what it was when it was last merged with ProcThreeTree."""

from __future__ import annotations

import functools
import json
import re
import subprocess
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

import yaml

from .entries import Source, read_source

ROOT = Path(__file__).resolve().parents[3]
RECORD = ROOT / "flora/upstream.yml"
PROFILES = "flora/crates/procgena_flora/data/profiles.json"
RECIPE = re.compile(r"(?:flora/crates/procgena_flora|assets)/recipes/(?:flora/)?([^/]+)\.flora\.yml$")
CODE = re.compile(r"(?:flora/crates/procgena_flora/src/|specimen/crates/procgena_gpu/src/flora)[^.]*\.rs$")
SHADER = re.compile(r"specimen/crates/procgena_gpu/shaders/flora[^/]*\.wesl$")
# Tests, and the copy of ProcThreeTree that tests compare against, never change a plant.
TESTS = re.compile(r"tests?[/.]|flora_parity|flora_reference")
FOLDERS = (
    "flora/crates/procgena_flora",
    "assets/recipes/flora",
    "specimen/crates/procgena_gpu/src",
    "specimen/crates/procgena_gpu/shaders",
)
WORKING_TREE = "working tree"
# Places that show a commit may have changed a plant, but don't prove it.
NEARBY = "code that checks for it"
NAMED = "named in the message only"


class HistoryError(Exception):
    """A problem to report to the person running the tool."""


def git(*arguments: str) -> str:
    result = subprocess.run(["git", "-C", str(ROOT), *arguments], capture_output=True, text=True)
    if result.returncode:
        raise HistoryError(f"git {arguments[0]}: {result.stderr.strip()}")
    return result.stdout


@dataclass(frozen=True)
class Commit:
    id: str
    parent: str
    date: str
    subject: str
    body: str

    @property
    def short(self) -> str:
        return self.id if self.id == WORKING_TREE else self.id[:8]


@dataclass
class Change:
    """One commit that changed a recipe, and where."""

    commit: Commit
    places: list[str]


@dataclass
class Status:
    key: str
    species: str
    # "fast-forward", "look" or "merge".
    verdict: str
    changes: list[Change] = field(default_factory=list)
    # Why the verdict is not explained by `changes` alone.
    notes: list[str] = field(default_factory=list)


@dataclass
class State:
    """Everything that belongs to single plants, at one commit."""

    recipes: dict[str, str]
    profiles: dict[str, str]
    code: dict[str, Counter]
    # The constants that the code of each plant uses.
    constants: dict[str, Counter]
    # Statements that use a variable set from the plant's name.
    nearby: dict[str, Counter]


def wanted(path: str) -> bool:
    return path == PROFILES or bool(RECIPE.search(path)) or bool(CODE.match(path) and not TESTS.search(path))


@functools.cache
def files_at(commit: str) -> dict[str, str]:
    """Each file that can hold plants, with an id for its contents."""
    if commit == WORKING_TREE:
        listed = git("ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *FOLDERS)
        return {p: p for p in set(listed.split("\0")) if wanted(p) and (ROOT / p).exists()}
    files = {}
    for line in git("ls-tree", "-r", "-z", commit, "--", *FOLDERS).split("\0"):
        if line:
            details, path = line.split("\t", 1)
            if wanted(path):
                files[path] = details.split()[2]
    return files


_CONTENTS: dict[str, str] = {}


def read_all(commits: set[str]) -> None:
    """Reads every file of these commits in one call, since one call per file is slow."""
    blobs = sorted({b for c in commits if c != WORKING_TREE for b in files_at(c).values()} - _CONTENTS.keys())
    data = subprocess.run(
        ["git", "-C", str(ROOT), "cat-file", "--batch"], input="\n".join(blobs).encode(), capture_output=True, check=True
    ).stdout
    at = 0
    for blob in blobs:
        start = data.index(b"\n", at) + 1
        end = start + int(data[at:start].split()[2])
        _CONTENTS[blob] = data[start:end].decode()
        at = end + 1


def contents(blob: str) -> str:
    # In the working tree, a file's id is its path.
    return (ROOT / blob).read_text() if "/" in blob else _CONTENTS[blob]


@functools.cache
def profiles_in(blob: str) -> dict[str, str]:
    # Form numbers follow the alphabet, so they shift whenever a form is added.
    found = json.loads(contents(blob))["profiles"]
    return {
        name: json.dumps({k: v for k, v in profile.items() if k not in ("form", "head")}, sort_keys=True)
        for name, profile in found.items()
    }


class History:
    def __init__(self) -> None:
        self.record = yaml.safe_load(RECORD.read_text())
        merged = [self.record["merged"], *self.record["plants"].values()]
        self.bases = {m["commit"] for m in merged}
        self.commits = self._commits()
        read_all({*self.bases, *(c.id for c in self.commits), *(c.parent for c in self.commits)})
        self.states: dict[str, State] = {}
        # Every plant that has existed, so that removed ones are recognised too.
        names: set[str] = set()
        for commit in [*self.bases, WORKING_TREE]:
            names |= profiles_in(files_at(commit)[PROFILES]).keys()
        self.names = frozenset(names)
        self._sources: dict[str, Source] = {}

    def _commits(self) -> list[Commit]:
        """The commits since the oldest merge, oldest first, then any uncommitted work.
        Merges of branches are left out: their commits are listed on their own."""
        ends = [f"^{b}" for b in git("merge-base", "--octopus", *sorted(self.bases)).split()]
        text = git(
            "log", "--topo-order", "--reverse", "--no-merges", "--date=short",
            "--format=%H%x1f%P%x1f%ad%x1f%s%x1f%b%x1e", "HEAD", *ends, "--", *FOLDERS,
        )
        commits = [Commit(*entry.strip("\n").split("\x1f")) for entry in text.split("\x1e") if entry.strip()]
        if git("status", "--porcelain", "--", *FOLDERS).strip():
            commits.append(Commit(WORKING_TREE, "HEAD", "", "Uncommitted changes", ""))
        return commits

    def state(self, commit: str) -> State:
        if commit not in self.states:
            files = files_at(commit)
            recipes = {m[1]: contents(b) for p, b in files.items() if (m := RECIPE.search(p))}
            code = self._code([b for p, b in files.items() if p.endswith(".rs")])
            self.states[commit] = State(recipes, profiles_in(files[PROFILES]), *code)
        return self.states[commit]

    def _code(self, blobs: list[str]) -> tuple[dict[str, Counter], ...]:
        """The code of each plant, the constants it uses, and the statements near it, as
        `State` keeps them."""
        for blob in blobs:
            if blob not in self._sources:
                self._sources[blob] = read_source(contents(blob), self.names)
        sources = [self._sources[b] for b in blobs]
        everywhere = {name: value for s in sources for name, value in s.constants.items()}
        code: dict[str, Counter] = {}
        shared: dict[str, Counter] = {}
        nearby: dict[str, Counter] = {}
        for source in sources:
            known = everywhere | source.constants
            for plant, statements in source.nearby.items():
                nearby.setdefault(plant, Counter()).update(statements)
            for plant, entries in source.plants.items():
                for text, constants in entries:
                    used: set[str] = set()
                    queue = list(constants)
                    while queue:
                        if (name := queue.pop()) in known and name not in used:
                            used.add(name)
                            queue += known[name][1]
                    code.setdefault(plant, Counter())[text] += 1
                    shared.setdefault(plant, Counter()).update(known[name][0] for name in used)
        return code, shared, nearby

    def recipes(self) -> dict[str, tuple[str, list[str]]]:
        """Each recipe's species, and the recipe files it is made from."""
        texts = {key: yaml.safe_load(text) for key, text in self.state(WORKING_TREE).recipes.items()}
        found = {}
        for key in sorted(texts):
            chain, species, current = [], None, key
            while current in texts and current not in chain:
                chain.append(current)
                species = species or ((texts[current].get("flora") or {}).get("recipe") or {}).get("species")
                current = str(texts[current].get("base") or "").removeprefix("builtin:")
            if species is None:
                raise HistoryError(f"{key} names no species")
            found[key] = (species, chain)
        return found

    def base(self, key: str) -> str:
        """The commit that last merged a recipe with ProcThreeTree."""
        return self.record["plants"].get(key, self.record["merged"])["commit"]

    @functools.cached_property
    def _after(self) -> dict[str, set[str]]:
        return {b: {*git("rev-list", f"{b}..HEAD").split(), WORKING_TREE} for b in self.bases}

    def status(self, key: str, species: str, chain: list[str]) -> Status:
        base = self.base(key)
        parts = [("recipe file", "recipes", k) for k in chain]
        parts += [("species data", "profiles", species), ("code", "code", species)]
        parts += [("shared constants", "constants", species), (NEARBY, "nearby", species)]
        touched: dict[str, Change] = {}
        differs = False
        notes = []
        for place, table, name in parts:
            look = lambda commit: getattr(self.state(commit), table).get(name)
            before, edited = look(base), False
            for commit in self.commits:
                if commit.id not in self._after[base]:
                    continue
                old, new = look(commit.parent), look(commit.id)
                if old == new:
                    continue
                if commit.id in self.record["rewrites"]:
                    before = before if edited else new
                    continue
                edited = True
                label = place if name in (key, species) else f"recipe file of its base {name}"
                touched.setdefault(commit.id, Change(commit, [])).places.append(label)
            if look(WORKING_TREE) != before:
                differs |= place != NEARBY
                if not edited:
                    notes.append(f"its {place} changed in a merge of two branches")
            elif edited:
                notes.append(f"its {place} was changed, and is now as it was")

        # Shaders name no plants, so a commit message can be the only sign of a change.
        pattern = re.compile(rf"\b{re.escape(species)}(?:s|es)?\b", re.IGNORECASE)
        for commit in self.commits:
            if commit.id in self._after[base] and commit.id not in self.record["rewrites"] and commit.id not in touched:
                if pattern.search(" ".join(f"{commit.subject} {commit.body}".split())):
                    touched[commit.id] = Change(commit, [NAMED])
        order = {c.id: i for i, c in enumerate(self.commits)}
        changes = sorted(touched.values(), key=lambda c: order[c.commit.id])

        # Work of ours that an earlier merge kept is still ours.
        if ours := self.record["ours"].get(key):
            notes.insert(0, f"ours: {ours}")
        if differs or ours:
            verdict = "merge"
        elif any({NAMED, NEARBY} & {*c.places} for c in changes):
            verdict = "look"
        else:
            verdict = "fast-forward"
        return Status(key, species, verdict, changes, notes)

    def shared(self) -> list[Commit]:
        """Commits since the oldest merge that changed code or shaders any plant may use."""
        found = []
        for commit in self.commits:
            if commit.id == WORKING_TREE:
                paths = git("diff", "--name-only", "HEAD").splitlines()
            else:
                paths = git("diff-tree", "-r", "--name-only", commit.parent.split()[0], commit.id).splitlines()
            if any((CODE.match(p) or SHADER.match(p)) and not TESTS.search(p) for p in paths):
                found.append(commit)
        return found

    def statuses(self) -> list[Status]:
        return [self.status(key, *rest) for key, rest in self.recipes().items()]
