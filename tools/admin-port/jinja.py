"""A parser for the MiniJinja dialect the admin views were converted to from Blade.

It reads templates into a tree of nodes, and expressions into a tree of `Expr` tuples, which
`emit.py` turns into Vue templates and TypeScript.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from typing import Any

# ---------------------------------------------------------------------------------------------
# Template tokens


@dataclass
class Tok:
    kind: str  # text, var, block, comment
    value: str
    line: int


TOKEN_RE = re.compile(r"(\{\{-?|\{%-?|\{#)")


def tokenize(source: str) -> list[Tok]:
    tokens: list[Tok] = []
    pos = 0
    line = 1
    while pos < len(source):
        m = TOKEN_RE.search(source, pos)
        if not m:
            tokens.append(Tok("text", source[pos:], line))
            break
        if m.start() > pos:
            tokens.append(Tok("text", source[pos : m.start()], line))
            line += source.count("\n", pos, m.start())
        opener = m.group(1)
        if opener.startswith("{#"):
            end = source.index("#}", m.end())
            tokens.append(Tok("comment", source[m.end() : end], line))
            line += source.count("\n", m.start(), end + 2)
            pos = end + 2
            continue
        closer = "}}" if opener.startswith("{{") else "%}"
        end = find_closer(source, m.end(), closer)
        inner = source[m.end() : end]
        strip_right = inner.endswith("-")
        if strip_right:
            inner = inner[:-1]
        kind = "var" if opener.startswith("{{") else "block"
        tokens.append(Tok(kind, inner.strip(), line))
        line += source.count("\n", m.start(), end + 2)
        pos = end + 2
    return tokens


def find_closer(source: str, start: int, closer: str) -> int:
    """The index of the closer, skipping string literals."""
    i = start
    quote = None
    while i < len(source):
        c = source[i]
        if quote:
            if c == "\\":
                i += 2
                continue
            if c == quote:
                quote = None
        elif c in "\"'":
            quote = c
        elif source.startswith(closer, i):
            return i
        i += 1
    raise ValueError(f"unterminated tag at {start}")


# ---------------------------------------------------------------------------------------------
# Expressions: tuples ("kind", ...)

Expr = tuple


EXPR_TOKEN_RE = re.compile(
    r"""
    (?P<ws>\s+)
  | (?P<num>\d+\.\d+|\d+)
  | (?P<str>"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')
  | (?P<name>[A-Za-z_][A-Za-z0-9_]*)
  | (?P<op>\*\*|//|==|!=|<=|>=|[-+*/%~<>()\[\]{}.,:|=])
    """,
    re.X | re.S,
)


def lex_expr(src: str) -> list[tuple[str, str]]:
    out = []
    pos = 0
    while pos < len(src):
        m = EXPR_TOKEN_RE.match(src, pos)
        if not m:
            raise ValueError(f"bad expression near {src[pos:pos+30]!r} in {src!r}")
        pos = m.end()
        kind = m.lastgroup
        if kind == "ws":
            continue
        out.append((kind, m.group()))
    out.append(("eof", ""))
    return out


def unquote(s: str) -> str:
    body = s[1:-1]
    out = []
    i = 0
    while i < len(body):
        c = body[i]
        if c == "\\" and i + 1 < len(body):
            n = body[i + 1]
            out.append({"n": "\n", "t": "\t", "r": "\r", "\\": "\\", '"': '"', "'": "'", "/": "/"}.get(n, "\\" + n))
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


class ExprParser:
    def __init__(self, src: str):
        self.src = src
        self.toks = lex_expr(src)
        self.i = 0

    def peek(self, k=0):
        return self.toks[self.i + k]

    def next(self):
        t = self.toks[self.i]
        self.i += 1
        return t

    def accept(self, kind, value=None):
        t = self.peek()
        if t[0] == kind and (value is None or t[1] == value):
            self.i += 1
            return t
        return None

    def expect(self, kind, value=None):
        t = self.accept(kind, value)
        if not t:
            raise ValueError(f"expected {value or kind} at {self.peek()} in {self.src!r}")
        return t

    def at_name(self, value):
        t = self.peek()
        return t[0] == "name" and t[1] == value

    def parse(self) -> Expr:
        e = self.ternary()
        return e

    def ternary(self) -> Expr:
        e = self.or_()
        if self.at_name("if"):
            self.next()
            cond = self.or_()
            other: Expr = ("const", None)
            if self.at_name("else"):
                self.next()
                other = self.ternary()
            return ("cond", cond, e, other)
        return e

    def or_(self):
        e = self.and_()
        while self.at_name("or"):
            self.next()
            e = ("or", e, self.and_())
        return e

    def and_(self):
        e = self.not_()
        while self.at_name("and"):
            self.next()
            e = ("and", e, self.not_())
        return e

    def not_(self):
        if self.at_name("not"):
            self.next()
            return ("not", self.not_())
        return self.compare()

    def compare(self):
        e = self.concat()
        while True:
            t = self.peek()
            if t[0] == "op" and t[1] in ("==", "!=", "<", ">", "<=", ">="):
                self.next()
                e = ("cmp", t[1], e, self.concat())
            elif self.at_name("in"):
                self.next()
                e = ("in", e, self.concat())
            elif self.at_name("not") and self.peek(1) == ("name", "in"):
                self.next()
                self.next()
                e = ("not", ("in", e, self.concat()))
            elif self.at_name("is"):
                self.next()
                negated = False
                if self.at_name("not"):
                    self.next()
                    negated = True
                name = self.expect("name")[1]
                args = []
                if self.accept("op", "("):
                    args = self.args()[0]
                elif self.peek()[0] in ("str", "num"):
                    args = [self.primary()]
                test = ("test", name, e, args)
                e = ("not", test) if negated else test
            else:
                return e

    def concat(self):
        e = self.add()
        parts = [e]
        while self.accept("op", "~"):
            parts.append(self.add())
        return ("concat", parts) if len(parts) > 1 else e

    def add(self):
        e = self.mul()
        while True:
            t = self.peek()
            if t[0] == "op" and t[1] in "+-" and len(t[1]) == 1:
                self.next()
                e = ("bin", t[1], e, self.mul())
            else:
                return e

    def mul(self):
        e = self.unary()
        while True:
            t = self.peek()
            if t[0] == "op" and t[1] in ("*", "/", "//", "%"):
                self.next()
                e = ("bin", t[1], e, self.unary())
            else:
                return e

    def unary(self):
        t = self.peek()
        if t[0] == "op" and t[1] in "-+" and len(t[1]) == 1:
            self.next()
            return ("neg" if t[1] == "-" else "pos", self.unary())
        return self.power()

    def power(self):
        e = self.filtered()
        if self.accept("op", "**"):
            e = ("bin", "**", e, self.unary())
        return e

    def filtered(self):
        e = self.postfix()
        while self.accept("op", "|"):
            name = self.expect("name")[1]
            args, kwargs = [], {}
            if self.accept("op", "("):
                args, kwargs = self.args()
            e = ("filter", name, e, args, kwargs)
        return e

    def args(self):
        args, kwargs = [], {}
        if self.accept("op", ")"):
            return args, kwargs
        while True:
            if self.peek()[0] == "name" and self.peek(1) == ("op", "="):
                key = self.next()[1]
                self.next()
                kwargs[key] = self.ternary()
            else:
                args.append(self.ternary())
            if self.accept("op", ")"):
                return args, kwargs
            self.expect("op", ",")
            if self.accept("op", ")"):
                return args, kwargs

    def postfix(self):
        e = self.primary()
        while True:
            if self.accept("op", "."):
                t = self.next()
                if t[0] not in ("name", "num"):
                    raise ValueError(f"bad attribute in {self.src!r}")
                e = ("attr", e, t[1])
            elif self.accept("op", "["):
                start = None if self.peek() == ("op", ":") else self.ternary()
                if self.accept("op", ":"):
                    stop = None if self.peek() == ("op", "]") else self.ternary()
                    self.expect("op", "]")
                    e = ("slice", e, start, stop)
                else:
                    self.expect("op", "]")
                    e = ("item", e, start)
            elif self.accept("op", "("):
                args, kwargs = self.args()
                e = ("call", e, args, kwargs)
            else:
                return e

    def primary(self):
        t = self.next()
        kind, val = t
        if kind == "num":
            return ("const", float(val) if "." in val else int(val))
        if kind == "str":
            s = unquote(val)
            # Adjacent string literals concatenate.
            while self.peek()[0] == "str":
                s += unquote(self.next()[1])
            return ("const", s)
        if kind == "name":
            if val in ("true", "True"):
                return ("const", True)
            if val in ("false", "False"):
                return ("const", False)
            if val in ("none", "None"):
                return ("const", None)
            return ("name", val)
        if kind == "op" and val == "(":
            e = self.ternary()
            if self.accept("op", ","):
                items = [e]
                while not self.accept("op", ")"):
                    items.append(self.ternary())
                    self.accept("op", ",")
                return ("list", items)
            self.expect("op", ")")
            return e
        if kind == "op" and val == "[":
            items = []
            while not self.accept("op", "]"):
                items.append(self.ternary())
                self.accept("op", ",")
            return ("list", items)
        if kind == "op" and val == "{":
            items = []
            while not self.accept("op", "}"):
                k = self.ternary()
                self.expect("op", ":")
                v = self.ternary()
                items.append((k, v))
                self.accept("op", ",")
            return ("dict", items)
        raise ValueError(f"unexpected {t} in {self.src!r}")


def parse_expr(src: str) -> Expr:
    p = ExprParser(src)
    e = p.parse()
    if p.peek()[0] != "eof":
        raise ValueError(f"trailing tokens {p.toks[p.i:]} in {src!r}")
    return e


# ---------------------------------------------------------------------------------------------
# Template nodes


@dataclass
class Node:
    kind: str
    line: int = 0
    # text: value; out: expr; if: branches [(cond|None, body)]; for: target, iter, body, else_;
    # set: target, expr (or body); call: callargs, call expr, body; include: expr; with: assigns, body
    value: Any = None
    expr: Any = None
    branches: list = field(default_factory=list)
    target: Any = None
    body: list = field(default_factory=list)
    else_body: list = field(default_factory=list)
    args: Any = None


BLOCK_RE = re.compile(r"^(\w+)\s*(.*)$", re.S)


class TemplateParser:
    def __init__(self, source: str, name: str = "?"):
        self.toks = tokenize(source)
        self.i = 0
        self.name = name

    def parse(self) -> list[Node]:
        body, end = self.parse_until(set())
        if end is not None:
            raise ValueError(f"{self.name}: unexpected {end.value}")
        return body

    def parse_until(self, ends: set[str]):
        out: list[Node] = []
        while self.i < len(self.toks):
            t = self.toks[self.i]
            self.i += 1
            if t.kind == "text":
                out.append(Node("text", t.line, value=t.value))
            elif t.kind == "comment":
                continue
            elif t.kind == "var":
                out.append(Node("out", t.line, expr=parse_expr(t.value)))
            else:
                m = BLOCK_RE.match(t.value)
                tag, rest = m.group(1), m.group(2).strip()
                if tag in ends:
                    return out, Node(tag, t.line, value=rest)
                out.append(self.block(tag, rest, t))
        return out, None

    def block(self, tag: str, rest: str, t: Tok) -> Node:
        if tag == "if":
            branches = []
            cond = parse_expr(rest)
            while True:
                body, end = self.parse_until({"elif", "else", "endif"})
                if end is None:
                    raise ValueError(f"{self.name}:{t.line} unterminated if")
                branches.append((cond, body))
                if end.kind == "elif":
                    cond = parse_expr(end.value)
                elif end.kind == "else":
                    body, end2 = self.parse_until({"endif"})
                    branches.append((None, body))
                    break
                else:
                    break
            return Node("if", t.line, branches=branches)
        if tag == "for":
            m = re.match(r"^(.*?)\s+in\s+(.*)$", rest, re.S)
            target = [x.strip() for x in m.group(1).split(",")]
            iter_src = m.group(2)
            cond = None
            m2 = re.match(r"^(.*)\s+if\s+(.*)$", iter_src, re.S)
            iter_expr = parse_expr(iter_src)
            body, end = self.parse_until({"else", "endfor"})
            else_body = []
            if end.kind == "else":
                else_body, _ = self.parse_until({"endfor"})
            return Node("for", t.line, target=target, expr=iter_expr, body=body, else_body=else_body)
        if tag == "set":
            if "=" in rest and not rest.strip().endswith("="):
                m = re.match(r"^([\w,\s]+?)\s*=\s*(.*)$", rest, re.S)
                return Node("set", t.line, target=m.group(1).strip(), expr=parse_expr(m.group(2)))
            body, _ = self.parse_until({"endset"})
            return Node("setblock", t.line, target=rest.strip(), body=body)
        if tag == "call":
            m = re.match(r"^(?:\(([^)]*)\))?\s*(.*)$", rest, re.S)
            params = [p.strip() for p in (m.group(1) or "").split(",") if p.strip()]
            call = parse_expr(m.group(2))
            body, _ = self.parse_until({"endcall"})
            return Node("call", t.line, args=params, expr=call, body=body)
        if tag == "include":
            ignore_missing = False
            src = rest
            if src.endswith("ignore missing"):
                src = src[: -len("ignore missing")].strip()
                ignore_missing = True
            return Node("include", t.line, expr=parse_expr(src), value=ignore_missing)
        if tag == "with":
            assigns = []
            for part in split_top(rest, ","):
                k, v = part.split("=", 1)
                assigns.append((k.strip(), parse_expr(v.strip())))
            body, _ = self.parse_until({"endwith"})
            return Node("with", t.line, args=assigns, body=body)
        if tag in ("continue", "break"):
            return Node(tag, t.line)
        if tag == "raw":
            body, _ = self.parse_until({"endraw"})
            return Node("text", t.line, value="".join(n.value for n in body))
        raise ValueError(f"{self.name}:{t.line} unsupported tag {tag}")


def split_top(s: str, sep: str) -> list[str]:
    out, depth, cur, quote = [], 0, [], None
    for c in s:
        if quote:
            cur.append(c)
            if c == quote:
                quote = None
            continue
        if c in "\"'":
            quote = c
        elif c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == sep and depth == 0:
            out.append("".join(cur))
            cur = []
            continue
        cur.append(c)
    if cur:
        out.append("".join(cur))
    return out


def parse_template(source: str, name: str = "?") -> list[Node]:
    return TemplateParser(source, name).parse()
