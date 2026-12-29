"""Finds the parts of Rust source that belong to one plant, by the plant's name in quotes."""

from __future__ import annotations

import re
from dataclasses import dataclass, field

TOKEN = re.compile(
    r"""(?P<skip>\s+|//[^\n]*|/\*.*?\*/)
      | (?P<raw>r(?P<hash>\#*)".*?"(?P=hash))
      | (?P<string>"(?:\\.|[^"\\])*")
      | (?P<char>'(?:\\.|[^'\\])')
      | (?P<word>\w+)
      | (?P<mark>.)""",
    re.VERBOSE | re.DOTALL,
)
CONSTANT = re.compile(r"[A-Z][A-Z0-9_]{2,}$")
CLOSING = {"{": "}", "(": ")", "[": "]"}
# After a block, these continue the same statement.
CONTINUES = {".", "?", "else", ",", ";", ")", "]", "as"}


@dataclass
class Source:
    """What one Rust file says about each plant."""

    # For each plant: the code that names it, and the constants that code uses.
    plants: dict[str, list[tuple[str, frozenset[str]]]] = field(default_factory=dict)
    # For each plant: later statements that use a variable set from its name.
    nearby: dict[str, list[str]] = field(default_factory=dict)
    # For each constant: its definition and the constants it uses.
    constants: dict[str, tuple[str, frozenset[str]]] = field(default_factory=dict)


def read_source(text: str, names: frozenset[str]) -> Source:
    """Collects the code that belongs to each of `names`. Comments, layout and test modules
    are left out, so changing only those is not a change to a plant."""
    tokens = _without_tests([m.group() for m in TOKEN.finditer(text) if m.lastgroup != "skip"])
    code = _Code(tokens)
    source = Source()
    for i, token in enumerate(tokens):
        if token[0] == '"' and token[1:-1] in names:
            chosen, nearby = code.entry(i, names)
            source.plants.setdefault(token[1:-1], []).append(_describe(chosen))
            if nearby:
                source.nearby.setdefault(token[1:-1], []).append(" ".join(nearby))
        elif token in ("const", "static") and i + 1 < len(tokens) and CONSTANT.match(tokens[i + 1]):
            body = tokens[i : code.forward(i, commas=False)]
            # A list of plants is not a value that plants share.
            if not any(t[0] == '"' and t[1:-1] in names for t in body):
                source.constants[tokens[i + 1]] = _describe(body, own=tokens[i + 1])
    return source


def _describe(tokens: list[str], own: str = "") -> tuple[str, frozenset[str]]:
    return " ".join(tokens), frozenset(t for t in tokens if CONSTANT.match(t) and t != own)


def _without_tests(tokens: list[str]) -> list[str]:
    """Drops `#[cfg(test)] mod name { … }`."""
    marker = ["#", "[", "cfg", "(", "test", ")", "]", "mod"]
    kept, i = [], 0
    while i < len(tokens):
        if tokens[i] == "#" and tokens[i : i + 8] == marker and tokens[i + 9 : i + 10] == ["{"]:
            depth, i = 1, i + 10
            while i < len(tokens) and depth:
                depth += {"{": 1, "}": -1}.get(tokens[i], 0)
                i += 1
        else:
            kept.append(tokens[i])
            i += 1
    return kept


class _Code:
    def __init__(self, tokens: list[str]):
        self.tokens = tokens
        # The bracket around each token, and the other end of each bracket.
        self.around: list[int] = []
        self.other: dict[int, int] = {}
        stack: list[int] = []
        for i, token in enumerate(tokens):
            if token in ("}", ")", "]") and stack:
                opening = stack.pop()
                self.other[opening], self.other[i] = i, opening
            self.around.append(stack[-1] if stack else -1)
            if token in CLOSING:
                stack.append(i)

    def entry(self, i: int, names: frozenset[str]) -> tuple[list[str], list[str]]:
        """The match arm or statement around the plant name at `i`, then any statements
        that only use a variable it sets. Other items of a list that the name is in, and
        other plants that share its match arm, are left out."""
        left = right = i
        dropped: set[int] = set()
        while (opening := self.around[left]) >= 0 and self.tokens[opening] != "{":
            closing = self.other.get(opening, len(self.tokens) - 1)
            if self.tokens[opening] == "[":
                dropped.update(range(opening + 1, self.backward(left)))
                dropped.update(range(self.forward(right), closing))
            left, right = opening, closing
        start, end = self.backward(left), self.forward(right)

        # Other plants beside this one, as in `"Dog Rose" | "Japanese Rose" =>`.
        for j in range(start, end):
            if self.tokens[j] == "|":
                dropped.add(j)
                for k in (j - 1, j + 1):
                    if k != i and self.tokens[k][0] == '"' and self.tokens[k][1:-1] in names:
                        dropped.add(k)
        found = [self.tokens[j] for j in range(start, end) if j not in dropped]

        # `let plant = data["Salal"]…;` is followed by statements that change `plant`.
        # `let salal = name == "Salal";` is followed by statements that check `salal`,
        # which may also serve every other plant.
        nearby: list[str] = []
        if self.tokens[start] == "let":
            name = self.tokens[start + 1 + (self.tokens[start + 1] == "mut")]
            stop = self.other.get(self.around[start], len(self.tokens))
            j = end
            while j < stop:
                after = max(self.forward(j, commas=False), j + 1)
                if self.tokens[j] == name:
                    found += self.tokens[j:after]
                elif name in self.tokens[j:after]:
                    nearby += self.tokens[j:after]
                j = after
        return found, nearby

    def backward(self, i: int) -> int:
        """The first token of the item that `i` is in."""
        opening = self.around[i]
        while i - 1 > opening:
            previous = self.tokens[i - 1]
            if previous in (",", ";", "}"):
                break
            i = self.other.get(i - 1, i - 1) if previous in (")", "]") else i - 1
        return i

    def forward(self, i: int, commas: bool = True) -> int:
        """The position after the item that `i` is in."""
        closing = self.other.get(self.around[i], len(self.tokens)) if self.around[i] >= 0 else len(self.tokens)
        while i < closing:
            token = self.tokens[i]
            if token == ";" or (token == "," and commas):
                return i + 1
            if token in CLOSING:
                i = self.other.get(i, closing - 1)
                if token == "{" and i + 1 < closing and self.tokens[i + 1] not in CONTINUES:
                    return i + 1
            i += 1
        return closing
