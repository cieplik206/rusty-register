"""Turns a parsed admin view into Vue single-file components.

A view's markup becomes a Vue template. MiniJinja's server-side expressions become Vue
expressions over the page's props (`$page.props`) and the panel's runtime helpers (`$t`,
`$route`, `$can`, ...), its `if` and `for` blocks become `v-if` and `v-for`, and its Blade
components become the panel's Vue components. The `x-template` components a view defines in its
scripts become components of their own.
"""

from __future__ import annotations

import json
import re
from dataclasses import dataclass, field

from jinja import Node

PH_OPEN, PH_CLOSE = "\ue000", "\ue001"
PH_RE = re.compile(PH_OPEN + r"(\d+)" + PH_CLOSE)

# Blade components and the panel's Vue components that replace them.
COMPONENTS = {
    "admin::form": "AdminForm",
    "admin::form.control-group": "FormField",
    "admin::form.control-group.label": "FormLabel",
    "admin::form.control-group.control": "FormControl",
    "admin::form.control-group.error": "FormError",
    "admin::form.control-group.advance.select": "AdvanceSelect",
    "admin::form.control-group.advance.multiselect": "AdvanceMultiselect",
    "admin::button": "Button",
    "admin::modal": "Dialog",
    "admin::modal.confirm": "ConfirmDialog",
    "admin::drawer": "Drawer",
    "admin::dropdown": "Dropdown",
    "admin::dropdown.menu.item": "DropdownItem",
    "admin::accordion": "Accordion",
    "admin::datagrid": "DataTable",
    "admin::datagrid.export": "DataTableExport",
    "admin::table": "SimpleTable",
    "admin::table.thead": "SimpleTableHead",
    "admin::table.thead.tr": "SimpleTableHeadRow",
    "admin::table.th": "SimpleTableTh",
    "admin::table.td": "SimpleTableTd",
    "admin::media.images": "MediaImages",
    "admin::media.videos": "MediaVideos",
    "admin::media.upload": "MediaUpload",
    "admin::flat-picker.date": "DatePicker",
    "admin::flat-picker.datetime": "DateTimePicker",
    "admin::flat-picker.time": "TimePicker",
    "admin::tree.view": "TreeView",
    "admin::tree.checkbox": "TreeCheckbox",
    "admin::tree.radio": "TreeRadio",
    "admin::charts.line": "LineChart",
    "admin::charts.bar": "BarChart",
    "admin::seo": "SeoPreview",
    "admin::tinymce": "RichTextEditor",
    "admin::date-range-picker": "DateRangePicker",
    "admin::star-rating": "StarRating",
    "admin::quantity-changer": "QuantityChanger",
    "v-star-rating": "StarRating",
    "v-quantity-changer": "QuantityChanger",
    "admin::products.search": "ProductSearch",
    "admin::catalog.attributes.flag-info": "AttributeFlagInfo",
    "admin::flash-group": "FlashGroup",
    "admin::appearance.sections.editor": "SectionEditor",
    "admin::appearance.sections.fields": "SectionFields",
    "admin::appearance.sections.code-editor": "CodeEditor",
}

# The layouts a page renders in.
LAYOUTS = {"admin::layouts": "AdminLayout", "admin::layouts.anonymous": "GuestLayout"}

# Blade components that are fragments of their caller's Vue template (they read the caller's
# scope, `isLoading`, `available`...): their markup is expanded in place, `{{ slot }}` included.
INLINE_COMPONENTS = {
    "admin::datagrid.toolbar": "admin.components.datagrid.toolbar",
    "admin::datagrid.table": "admin.components.datagrid.table",
    "admin::datagrid.toolbar.mass-action": "admin.components.datagrid.toolbar.mass-action",
    "admin::datagrid.toolbar.search": "admin.components.datagrid.toolbar.search",
    "admin::datagrid.toolbar.filter": "admin.components.datagrid.toolbar.filter",
    "admin::datagrid.toolbar.pagination": "admin.components.datagrid.toolbar.pagination",
    "admin::flash-group.item": "admin.components.flash-group.item",
}

# Global helpers: the function MiniJinja called and the runtime helper that replaces it.
FUNCTIONS = {
    "trans": "$t",
    "__": "$t",
    "trans_choice": "$tc",
    "route": "$route",
    "old": "$old",
    "bagisto_asset": "$asset",
    "storage_url": "$storageUrl",
    "url": "$url",
    "asset_url": "$url",
    "config": "$config",
    "app_locale": "$locale",
    "route_is": "$routeIs",
    "current_route_name": "$currentRoute",
    "url_current": "$urlCurrent",
    "url_full": "$urlFull",
    "url_previous": "$urlPrevious",
    "request_input": "$requestInput",
    "request_query": "$requestQuery",
    "request_has": "$requestHas",
    "now": "$now",
    "date": "$date",
    "data_get": "$get",
    "array_merge": "$merge",
    "range": "$range",
    "max": "$max",
    "min": "$min",
    "csrf_token": "$csrf",
    "auth_user": "$authUser",
    "auth_check": "$authCheck",
    "image_url": "$imageUrl",
    "product_image": "$productImage",
    "translatable": "$translatable",
    "http_build_query": "$httpBuildQuery",
    "carbon_parse": "$date",
    "lang_get": "$langGet",
    "rand": "$rand",
    "view_exists": "$viewExists",
}

# The objects some helpers return.
OBJECTS = {"core": "$core", "bouncer": "$bouncer", "request": "$request", "menu": "$menu"}

FILTER_SIMPLE = {
    "length": "$len",
    "count": "$len",
    "php_values": "$values",
    "php_items": "$entries",
    "items": "$entries",
    "list": "$list",
    "int": "$int",
    "float": "$float",
    "basename": "$basename",
    "truthy": "$truthy",
    "upper": "$upper",
    "lower": "$lower",
    "title": "$title",
    "capitalize": "$capitalize",
    "trim": "$trim",
    "first": "$first",
    "last": "$last",
    "php_first": "$first",
    "reverse": "$reverse",
    "sort": "$sort",
    "unique": "$unique",
    "keys": "$keys",
    "php_number": "$number",
    "php_string": "$str",
    "string": "$str",
    "abs": "Math.abs",
    "round": "$round",
    "escape": "$str",
    "e": "$str",
    "ucwords": "$ucwords",
    "ucfirst": "$capitalize",
    "nl2br": "$str",
    "striptags": "$striptags",
    "slugify": "$slug",
    "min": "$minOf",
    "max": "$maxOf",
    "sum": "$sum",
    "join": "$join",
    "replace": "$replace",
    "split": "$split",
    "map": "$map",
    "select": "$select",
    "reject": "$reject",
    "selectattr": "$selectattr",
    "rejectattr": "$rejectattr",
    "batch": "$batch",
    "dictsort": "$entries",
    "tojson": "JSON.stringify",
    "json_encode": "JSON.stringify",
    "js": "JSON.stringify",
    "urlencode": "encodeURIComponent",
    "format": "$format",
    "default": "$default",
    "d": "$default",
    "after": "$after",
    "before": "$before",
    "starts_with": "$startsWith",
    "ends_with": "$endsWith",
    "contains": "$includes",
    "number_format": "$numberFormat",
    "kebab": "$kebab",
    "snake": "$snake",
    "camel": "$camel",
    "studly": "$studly",
    "plural": "$plural",
    "limit": "$limit",
    "words": "$words",
    "min_value": "$minOf",
    "max_value": "$maxOf",
    "pluck": "$pluck",
    "merge": "$merge",
    "date_format": "$dateFormat",
}


class Unsupported(Exception):
    pass


@dataclass
class Report:
    unit: str
    notes: list = field(default_factory=list)
    events: list = field(default_factory=list)
    includes: list = field(default_factory=list)
    components: list = field(default_factory=list)
    core: set = field(default_factory=set)
    props_mode: bool = False
    # A partial reads free names from `partialScope`: its includer's locals over the page props.
    partial: bool = False
    # view name -> its parsed nodes; set by the converter so an include can be inlined.
    loader: object = None
    # Pushed blocks (x-templates) of inlined partials, emitted after the unit's own markup.
    deferred: list = field(default_factory=list)
    pushed: set = field(default_factory=set)
    props_used: set = field(default_factory=set)
    config_keys: set = field(default_factory=set)

    def note(self, kind: str, detail: str, line: int = 0):
        self.notes.append({"kind": kind, "detail": detail[:300], "line": line})


def js_str(s: str, quote: str = "'") -> str:
    out = [quote]
    for c in s:
        if c == "\\":
            out.append("\\\\")
        elif c == quote:
            out.append("\\" + quote)
        elif c == "\n":
            out.append("\\n")
        elif c == "\r":
            out.append("\\r")
        elif c == "\t":
            out.append("\\t")
        elif c == '"':
            out.append("\\x22")
        elif c == "<" and quote == "'":
            out.append("<")
        else:
            out.append(c)
    out.append(quote)
    return "".join(out)


def tpl_escape(s: str) -> str:
    return s.replace("\\", "\\\\").replace("`", "\\`").replace("${", "\\${")


@dataclass
class Scope:
    names: dict  # name -> ("local", js) | ("subst", expr, scope)
    parent: "Scope | None" = None
    loops: list = field(default_factory=list)

    def lookup(self, name):
        s = self
        while s:
            if name in s.names:
                return s.names[name]
            s = s.parent
        return None

    def child(self):
        return Scope({}, self)


class ExprCompiler:
    def __init__(self, report: Report, mode: str):
        self.report = report
        self.mode = mode  # "tpl" or "script"

    def page_prop(self, name):
        if self.report.props_mode:
            self.report.props_used.add(name)
            return f"$props.{name}"
        if self.mode == "tpl":
            return f"partialScope.{name}" if self.report.partial else f"$page.props.{name}"
        return f"$props().{name}"

    def c(self, e, scope: Scope) -> str:
        kind = e[0]
        m = getattr(self, "c_" + kind)
        return m(e, scope)

    def cond(self, e, scope: Scope, strip: bool = True) -> str:
        """A condition with Jinja's truthiness: empty lists and maps are false. An operand of
        `&&` or `||` keeps its parentheses (`strip=False`): `a && (b || c)` isn't `a && b || c`."""
        if e[0] in ("cmp", "test", "in", "not", "and", "or") or (e[0] == "filter" and e[1] == "truthy"):
            js = self.c(e, scope)
            return strip_parens(js) if strip else js
        if e[0] == "const":
            return "true" if e[1] else "false"
        return f"$truthy({self.c(e, scope)})"

    def c_const(self, e, scope):
        v = e[1]
        if v is None:
            return "null"
        if v is True:
            return "true"
        if v is False:
            return "false"
        if isinstance(v, (int, float)):
            return repr(v)
        return js_str(v)

    def c_name(self, e, scope):
        name = e[1]
        found = scope.lookup(name)
        if found:
            if found[0] == "local":
                return found[1]
            if found[0] == "subst":
                return "(" + self.c(found[1], found[2]) + ")"
            if found[0] == "js":
                return found[2] if self.mode == "script" and len(found) > 2 else found[1]
        if name == "loop":
            raise Unsupported("bare loop")
        if name in ("errors",):
            return "$errors()" if self.mode == "script" else "$errors()"
        if name == "app":
            return "$app"
        return self.page_prop(name)

    def c_list(self, e, scope):
        return "[" + ", ".join(self.c(x, scope) for x in e[1]) + "]"

    def c_dict(self, e, scope):
        parts = []
        for k, v in e[1]:
            key = js_str(str(k[1])) if k[0] == "const" else "[" + self.c(k, scope) + "]"
            parts.append(f"{key}: {self.c(v, scope)}")
        return "{ " + ", ".join(parts) + " }"

    def c_cond(self, e, scope):
        _, cond, a, b = e
        return f"({self.cond(cond, scope)} ? {self.c(a, scope)} : {self.c(b, scope)})"

    def c_or(self, e, scope):
        return f"({self.cond(e[1], scope, False)} || {self.cond(e[2], scope, False)})" if self._boolish(e) else f"$or({self.c(e[1], scope)}, {self.c(e[2], scope)})"

    def c_and(self, e, scope):
        return f"({self.cond(e[1], scope, False)} && {self.cond(e[2], scope, False)})"

    def _boolish(self, e):
        return all(x[0] in ("cmp", "test", "in", "not", "and", "or", "const") for x in (e[1], e[2]))

    def c_not(self, e, scope):
        return f"!{self.cond(e[1], scope, False)}" if e[1][0] in ("test", "cmp", "in", "and", "or", "not") else f"!$truthy({self.c(e[1], scope)})"

    def c_cmp(self, e, scope):
        _, op, a, b = e
        if b == ("const", None) or a == ("const", None):
            op = {"==": "==", "!=": "!="}.get(op, op)
        return f"({self.c(a, scope)} {op} {self.c(b, scope)})"

    def c_in(self, e, scope):
        return f"$in({self.c(e[1], scope)}, {self.c(e[2], scope)})"

    def c_test(self, e, scope):
        _, name, x, args = e
        v = self.c(x, scope)
        if name == "truthy":
            if v.startswith("$can(") and v.endswith(")"):
                return v
            return f"$truthy({v})"
        if name == "defined":
            return f"({v} !== undefined)"
        if name == "undefined":
            return f"({v} === undefined)"
        if name in ("none", "null"):
            return f"({v} == null)"
        if name in ("string",):
            return f"(typeof {v} === 'string')"
        if name in ("number",):
            return f"(typeof {v} === 'number')"
        if name in ("mapping",):
            return f"$isMapping({v})"
        if name in ("sequence", "iterable"):
            return f"Array.isArray({v})"
        if name == "startingwith":
            return f"$str({v}).startsWith({self.c(args[0], scope)})"
        if name == "endingwith":
            return f"$str({v}).endsWith({self.c(args[0], scope)})"
        if name == "even":
            return f"({v} % 2 === 0)"
        if name == "odd":
            return f"({v} % 2 === 1)"
        if name in ("true",):
            return f"({v} === true)"
        if name in ("false",):
            return f"({v} === false)"
        if name in ("in",):
            return f"$in({v}, {self.c(args[0], scope)})"
        self.report.note("test", name)
        return f"$is.{name}({v})"

    def c_concat(self, e, scope):
        return "$cat(" + ", ".join(self.c(x, scope) for x in e[1]) + ")"

    def c_bin(self, e, scope):
        _, op, a, b = e
        if op == "//":
            return f"Math.floor({self.c(a, scope)} / {self.c(b, scope)})"
        left, right = self.c(a, scope), self.c(b, scope)
        if op == "+" and any(x.lstrip("(").startswith(("[", "$add(")) for x in (left, right)):
            # Jinja's `+` joins lists, where JavaScript's would make a string of them.
            return f"$add({left}, {right})"
        return f"({left} {op} {right})"

    def c_neg(self, e, scope):
        return f"-{self.c(e[1], scope)}"

    def c_pos(self, e, scope):
        return f"+{self.c(e[1], scope)}"

    def c_attr(self, e, scope):
        _, obj, name = e
        if obj == ("name", "loop"):
            return self.loop_attr(name, scope)
        base = self.c(obj, scope)
        if re.fullmatch(r"\d+", name):
            return f"{base}?.[{name}]"
        if base.startswith("$page.props") and base.count(".") == 2 and obj[0] == "name":
            pass
        return f"{base}?.{name}"

    def loop_attr(self, name, scope):
        s = scope
        while s and not s.loops:
            s = s.parent
        if not s:
            raise Unsupported("loop outside a for")
        idx, iterable = s.loops[-1]
        return {
            "index": f"({idx} + 1)",
            "index0": idx,
            "first": f"({idx} === 0)",
            "last": f"({idx} === $len({iterable}) - 1)",
            "length": f"$len({iterable})",
            "revindex": f"($len({iterable}) - {idx})",
            "revindex0": f"($len({iterable}) - {idx} - 1)",
        }[name]

    def c_item(self, e, scope):
        _, obj, idx = e
        return f"{self.c(obj, scope)}?.[{self.c(idx, scope)}]"

    def c_slice(self, e, scope):
        _, obj, start, stop = e
        return f"$slice({self.c(obj, scope)}, {self.c(start, scope) if start else 'undefined'}, {self.c(stop, scope) if stop else 'undefined'})"

    def args(self, args, kwargs, scope):
        out = [self.c(a, scope) for a in args]
        if kwargs:
            out.append("{ " + ", ".join(f"{k}: {self.c(v, scope)}" for k, v in kwargs.items()) + " }")
        return ", ".join(out)

    def c_call(self, e, scope):
        _, fn, args, kwargs = e
        if fn[0] == "name":
            name = fn[1]
            if name in OBJECTS and not args:
                return OBJECTS[name]
            if name == "request" and args:
                return f"$requestInput({self.args(args, kwargs, scope)})"
            if name in FUNCTIONS:
                return f"{FUNCTIONS[name]}({self.args(args, kwargs, scope)})"
            if name == "namespace":
                return "{ " + ", ".join(f"{k}: {self.c(v, scope)}" for k, v in kwargs.items()) + " }"
            if name == "view_render_event":
                raise Unsupported("view_render_event")
            self.report.note("function", name)
            return f"${camel(name)}({self.args(args, kwargs, scope)})"
        if fn[0] == "attr":
            _, obj, method = fn
            if obj[0] == "call" and obj[1][0] == "name" and obj[1][1] in OBJECTS and not obj[2]:
                helper = obj[1][1]
                if helper == "bouncer" and method == "hasPermission":
                    return f"$can({self.args(args, kwargs, scope)})"
                if helper == "core":
                    self.report.core.add(method)
                    if method == "getConfigData" and args and args[0][0] == "const":
                        self.report.config_keys.add(args[0][1])
                return f"{OBJECTS[helper]}.{method}({self.args(args, kwargs, scope)})"
            self.report.note("method", f"{method}()")
            return f"{self.c(obj, scope)}?.{method}?.({self.args(args, kwargs, scope)})"
        raise Unsupported(f"call of {fn}")

    def c_filter(self, e, scope):
        _, name, x, args, kwargs = e
        v = self.c(x, scope)
        if name == "safe":
            return v
        if name == "if_null":
            return f"({v} ?? {self.c(args[0], scope)})"
        if name == "default" and not args:
            return f"({v} ?? '')"
        if name in FILTER_SIMPLE:
            extra = self.args(args, kwargs, scope)
            return f"{FILTER_SIMPLE[name]}({v}{', ' + extra if extra else ''})"
        self.report.note("filter", name)
        extra = self.args(args, kwargs, scope)
        return f"$f.{name}({v}{', ' + extra if extra else ''})"


def _continue_condition(n):
    """The condition under which an `if` node only continues the loop, or None. Nested ifs
    whose bodies only continue combine with `and`: `if a {% if b %}continue{% endif %}`."""
    if n.kind != "if" or len(n.branches) != 1 or n.branches[0][0] is None:
        return None
    cond, body = n.branches[0]
    inner = [b for b in body if not (b.kind == "text" and not str(b.value).strip())]
    if len(inner) == 1 and inner[0].kind == "continue":
        return cond
    if len(inner) == 1:
        nested = _continue_condition(inner[0])
        if nested is not None:
            return ("and", cond, nested)
    return None


def rewrite_continue(body):
    """`{% if c %}{% continue %}{% endif %} rest` in a loop body → `{% if not c %} rest {% endif %}`:
    Vue's `v-for` has no `continue`, but a skipped rest is the same."""
    for i, n in enumerate(body):
        cond = _continue_condition(n)
        if cond is not None:
            rest = rewrite_continue(body[i + 1 :])
            return body[:i] + [type(n)("if", n.line, branches=[(("not", cond), rest)])]
    return body


def strip_parens(js: str) -> str:
    """`(a == b)` → `a == b` where the parentheses wrap the whole expression."""
    if not (js.startswith("(") and js.endswith(")")):
        return js
    depth = 0
    for i, c in enumerate(js):
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0 and i != len(js) - 1:
                return js
    return js[1:-1]


def camel(name: str) -> str:
    parts = re.split(r"[_\-]+", name)
    return parts[0] + "".join(p[:1].upper() + p[1:] for p in parts[1:])


def is_call_to(e, name):
    if e[0] == "filter":
        return is_call_to(e[2], name)
    return e[0] == "call" and e[1] == ("name", name)


def strip_filters(e, names=("safe",)):
    while e[0] == "filter" and e[1] in names:
        e = e[2]
    return e


# ---------------------------------------------------------------------------------------------


DATA, TAGNAME, TAG, ATTRNAME, AFTERNAME, BEFOREVAL, VAL_DQ, VAL_SQ, VAL_UQ, COMMENT, RAW = range(11)

VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}


class Emitter:
    def __init__(self, report: Report, state=DATA):
        self.report = report
        self.out = ""
        self.state = state
        self.placeholders: dict[int, tuple] = {}  # id -> (expr, scope, ctx)
        self.counter = [0]
        self.tag_start = 0
        self.tag_name = ""
        self.tag_closing = False
        self.attr_start = 0
        self.raw_start = 0
        self.raw_tag = ""
        self.line = 0
        self.in_xtemplate = False

    # -- the HTML state machine -------------------------------------------------------------

    def feed(self, text: str):
        for c in text:
            self.step(c)

    def step(self, c: str):
        s = self.state
        self.out += c
        if s == DATA:
            if c == "<":
                self.state = TAGNAME
                self.tag_start = len(self.out) - 1
                self.tag_name = ""
                self.tag_closing = False
        elif s == TAGNAME:
            if self.out.endswith("<!--"):
                self.state = COMMENT
            elif c == "/" and self.tag_name == "":
                self.tag_closing = True
            elif c.isspace():
                if self.tag_name == "":
                    self.state = DATA
                else:
                    self.state = TAG
            elif c == ">":
                self.close_tag()
            elif c == "!" and self.tag_name == "":
                self.tag_name = "!"
            else:
                if self.tag_name == "" and not (c.isalpha() or c == "!"):
                    self.state = DATA
                else:
                    self.tag_name += c
        elif s == TAG:
            if c == ">":
                self.close_tag()
            elif c.isspace() or c == "/":
                pass
            else:
                self.state = ATTRNAME
                self.attr_start = len(self.out) - 1
        elif s == ATTRNAME:
            if c == "=":
                self.state = BEFOREVAL
            elif c.isspace():
                self.state = AFTERNAME
            elif c == ">":
                self.finish_attr()
                self.close_tag()
            elif c == "/":
                self.finish_attr()
                self.state = TAG
        elif s == AFTERNAME:
            if c == "=":
                self.state = BEFOREVAL
            elif c == ">":
                self.finish_attr(upto=len(self.out) - 1)
                self.close_tag()
            elif not c.isspace():
                self.finish_attr(upto=len(self.out) - 1)
                self.state = ATTRNAME
                self.attr_start = len(self.out) - 1
        elif s == BEFOREVAL:
            if c == '"':
                self.state = VAL_DQ
            elif c == "'":
                self.state = VAL_SQ
            elif not c.isspace():
                self.state = VAL_UQ
        elif s == VAL_DQ:
            if c == '"':
                self.finish_attr()
                self.state = TAG
        elif s == VAL_SQ:
            if c == "'":
                self.finish_attr()
                self.state = TAG
        elif s == VAL_UQ:
            if c.isspace():
                self.finish_attr(upto=len(self.out) - 1)
                self.state = TAG
            elif c == ">":
                self.finish_attr(upto=len(self.out) - 1)
                self.close_tag()
        elif s == COMMENT:
            if self.out.endswith("-->"):
                self.state = DATA
        elif s == RAW:
            end = "</" + self.raw_tag
            if self.out[-len(end) :].lower() == end:
                content_end = len(self.out) - len(end)
                self.finish_raw(self.raw_start, content_end)
                self.state = TAGNAME
                self.tag_start = len(self.out) - len(end)
                self.tag_closing = True
                self.tag_name = self.raw_tag

    def close_tag(self):
        name = self.tag_name.lower()
        tag_text = self.out[self.tag_start :]
        self.state = DATA
        if self.tag_closing and name == "script":
            self.in_xtemplate = False
        if not self.tag_closing and name in ("script", "style"):
            if name == "script" and "text/x-template" in tag_text:
                self.in_xtemplate = True
                return
            self.state = RAW
            self.raw_tag = name
            self.raw_start = len(self.out)
        if not self.tag_closing:
            self.fix_tag()

    def fix_tag(self):
        """Merges the `class` and `style` bindings an element ends up with twice."""
        tag_text = self.out[self.tag_start :]
        attrs = list(re.finditer(r'(?<=\s)(:class|:style|v-bind:class)="([^"]*)"', tag_text))
        if len([a for a in attrs if a.group(1) in (":class", "v-bind:class")]) > 1:
            values = [a.group(2) for a in attrs if a.group(1) in (":class", "v-bind:class")]
            first = True
            def repl(m):
                nonlocal first
                if m.group(1) in (":class", "v-bind:class"):
                    if first:
                        first = False
                        return ':class="[' + ", ".join(values) + ']"'
                    return ""
                return m.group(0)
            tag_text = re.sub(r'(?<=\s)(:class|:style|v-bind:class)="([^"]*)"', repl, tag_text)
            self.out = self.out[: self.tag_start] + tag_text

    def finish_attr(self, upto=None):
        end = len(self.out) if upto is None else upto
        text = self.out[self.attr_start : end]
        stripped = text.rstrip()
        end -= len(text) - len(stripped)
        text = stripped
        m = re.match(r'^([^\s=]+)(?:\s*=\s*(.*))?$', text, re.S)
        if not m:
            return
        name, raw = m.group(1), m.group(2)
        if name == "v-pre":
            self.out = self.out[: self.attr_start] + self.out[end:]
            return
        dyn = re.match(r'^(v-[\w-]+):' + PH_OPEN + r'(\d+)' + PH_CLOSE + '$', name)
        if dyn:
            # `v-slugify-target:{{ code ~ '[slug]' }}="setValues"`: a directive argument computed
            # by Jinja, which Vue cannot take with quotes in it, goes in the value instead.
            js = self.compile_placeholder(int(dyn.group(2)), "tpl", in_string=False, as_value=True)
            value = raw[1:-1] if raw and raw[:1] in "\"'" else (raw or "undefined")
            new = f'{dyn.group(1)}="{{ target: {js}, set: {value} }}"'
            self.out = self.out[: self.attr_start] + new + self.out[end:]
            return
        if PH_OPEN in name:
            # A Jinja output where an attribute stands, such as `{{ attributes(...) }}`.
            # Each becomes a `v-bind` of the attributes its text names (`selected`, `checked`...).
            ids = [int(x) for x in PH_RE.findall(name)]
            binds = []
            for i in ids:
                js = self.compile_placeholder(i, "tpl", in_string=False, as_value=True)
                binds.append(f'v-bind="$attrString({js})"')
            rest = PH_RE.sub("", name)
            self.out = self.out[: self.attr_start] + " ".join(binds + ([rest] if rest else [])) + self.out[end:]
            return
        if raw is None or PH_OPEN not in raw:
            return
        quote = raw[0] if raw[:1] in "\"'" else ""
        value = raw[1:-1] if quote else raw
        dynamic = name.startswith((":", "@", "v-", "#"))
        if dynamic:
            new_value = self.js_with_placeholders(value, "tpl")
            new = f'{name}="{new_value}"'
        else:
            parts = PH_RE.split(value)
            if len(parts) == 3 and parts[0] == "" and parts[2] == "":
                js = self.compile_placeholder(int(parts[1]), "tpl", in_string=False, as_value=True)
            else:
                pieces = []
                for k, p in enumerate(parts):
                    if k % 2 == 0:
                        pieces.append(tpl_escape(p))
                    else:
                        pieces.append("${" + self.compile_placeholder(int(p), "tpl", in_string=True) + "}")
                js = "`" + "".join(pieces) + "`"
            new = f':{name}="{js}"'
        self.out = self.out[: self.attr_start] + new + self.out[end:]

    def finish_raw(self, start, end):
        content = self.out[start:end]
        if PH_OPEN not in content:
            return
        mode = "script" if self.raw_tag == "script" else "style"
        if mode == "style":
            new = PH_RE.sub(lambda m: "/*" + self.compile_placeholder(int(m.group(1)), "tpl", True) + "*/", content)
            self.report.note("style-output", content[:120])
        else:
            new = self.js_with_placeholders(content, "script")
        self.out = self.out[:start] + new + self.out[end:]

    def js_with_placeholders(self, code: str, mode: str) -> str:
        """Replaces the placeholders in JavaScript code: inside a string literal the string becomes
        a template literal, elsewhere the value takes the placeholder's place."""
        out = []
        i = 0
        n = len(code)
        while i < n:
            c = code[i]
            if c == "/" and i + 1 < n and code[i + 1] == "/":
                j = code.find("\n", i)
                j = n if j < 0 else j
                out.append(code[i:j])
                i = j
                continue
            if c == "/" and i + 1 < n and code[i + 1] == "*":
                j = code.find("*/", i + 2)
                j = n if j < 0 else j + 2
                out.append(code[i:j])
                i = j
                continue
            if c == "/":
                prev = "".join(out).rstrip()[-1:] if out else ""
                if prev == "" or prev in "(,=:[!&|?{};":
                    j = i + 1
                    in_class = False
                    while j < n and code[j] != "\n":
                        if code[j] == "\\":
                            j += 2
                            continue
                        if code[j] == "[":
                            in_class = True
                        elif code[j] == "]":
                            in_class = False
                        elif code[j] == "/" and not in_class:
                            break
                        j += 1
                    if j < n and code[j] == "/":
                        out.append(code[i : j + 1])
                        i = j + 1
                        continue
            if c in "'\"`":
                j = i + 1
                buf = []
                has_ph = False
                while j < n and code[j] != c:
                    if code[j] == "\\" and j + 1 < n:
                        buf.append(code[j : j + 2])
                        j += 2
                        continue
                    if code[j] == PH_OPEN:
                        has_ph = True
                    buf.append(code[j])
                    j += 1
                body = "".join(buf)
                if has_ph:
                    pieces = []
                    for k, p in enumerate(PH_RE.split(body)):
                        if k % 2 == 0:
                            raw = p if c == "`" else p.replace("`", "\\`").replace("${", "\\${")
                            if c == "'":
                                raw = raw.replace("\\'", "'")
                            pieces.append(raw)
                        else:
                            pieces.append("${" + self.compile_placeholder(int(p), mode, in_string=True) + "}")
                    out.append("`" + "".join(pieces) + "`")
                else:
                    out.append(c + body + (c if j < n else ""))
                i = j + 1
                continue
            if c == PH_OPEN:
                m = PH_RE.match(code, i)
                out.append(self.compile_placeholder(int(m.group(1)), mode, in_string=False, as_value=True, bare_js=True))
                i = m.end()
                continue
            out.append(c)
            i += 1
        return "".join(out)

    def compile_placeholder(self, pid: int, mode: str, in_string: bool, as_value=False, bare_js=False) -> str:
        expr, scope, kind = self.placeholders[pid]
        comp = ExprCompiler(self.report, mode)
        if kind == "js":
            return expr  # already compiled
        e = strip_filters(expr, ("safe",))
        if bare_js and not in_string:
            # Printed into code, a JSON value is the value itself.
            e = strip_filters(e, ("json_encode", "js", "tojson", "safe"))
            try:
                return "(" + comp.c(e, scope) + ")"
            except Unsupported as err:
                self.report.note("unsupported", str(err), self.line)
                return "undefined"
        try:
            return comp.c(e, scope)
        except Unsupported as err:
            self.report.note("unsupported", str(err), self.line)
            return "''"

    def placeholder(self, expr, scope, kind="expr") -> str:
        self.counter[0] += 1
        pid = self.counter[0]
        self.placeholders[pid] = (expr, scope, kind)
        return f"{PH_OPEN}{pid}{PH_CLOSE}"

    def raw(self, text: str):
        """Appends a placeholder or markup without stepping the state machine on it.

        A placeholder standing where an attribute would (`<option {{ 'selected' if x }}>`) opens an
        attribute of its own, which `finish_attr` turns into a `v-bind`."""
        if PH_RE.fullmatch(text) and self.state in (TAG, AFTERNAME):
            if self.state == AFTERNAME:
                self.finish_attr(upto=len(self.out))
            self.state = ATTRNAME
            self.attr_start = len(self.out)
        self.out += text

    # -- nodes ------------------------------------------------------------------------------

    def emit_all(self, nodes, scope: Scope):
        for n in nodes:
            self.line = n.line or self.line
            self.emit(n, scope)

    def emit(self, n: Node, scope: Scope):
        getattr(self, "n_" + n.kind)(n, scope)

    def n_text(self, n, scope):
        self.feed(n.value)

    def n_continue(self, n, scope):
        self.report.note("continue", "", n.line)

    def n_break(self, n, scope):
        self.report.note("break", "", n.line)

    def n_out(self, n, scope):
        e = n.expr
        bare = strip_filters(e, ("safe",))
        if bare[0] == "name":
            found = scope.lookup(bare[1])
            if found and found[0] == "nodes":
                self.emit_all(found[1], found[2])
                return
        if bare[0] == "const" and isinstance(bare[1], str):
            if self.state in (VAL_DQ, VAL_SQ, VAL_UQ, RAW, COMMENT) and "{{" not in bare[1]:
                self.raw(self.placeholder(("const", bare[1]), scope))
            else:
                self.feed(bare[1])
            return
        if is_call_to(bare, "view_render_event"):
            args = bare[2] if bare[0] == "call" else bare[2][2]
            self.report.events.append(args[0][1] if args and args[0][0] == "const" else "?")
            return
        if is_call_to(bare, "csrf_field"):
            self.feed('<input type="hidden" name="_token" :value="$csrf()" />')
            return
        if is_call_to(bare, "method_field"):
            m = bare[2][0][1]
            self.feed(f'<input type="hidden" name="_method" value="{m.upper()}" />')
            return
        if is_call_to(bare, "component"):
            self.component(bare, None, scope, n.line)
            return
        if self.state == DATA:
            if e[0] == "filter" and e[1] == "safe" and not is_call_to(e, "trans") and not is_call_to(e, "trans_choice"):
                self.report.note("safe-output", repr(e)[:200], n.line)
            comp = ExprCompiler(self.report, "tpl")
            try:
                js = comp.c(bare, scope)
            except Unsupported as err:
                self.report.note("unsupported", str(err), n.line)
                return
            self.feed("{{ " + js + " }}")
            return
        if self.state == COMMENT:
            return
        self.raw(self.placeholder(e, scope))

    def n_set(self, n, scope):
        if "." in n.target:
            obj, attr = n.target.split(".", 1)
            found = scope.lookup(obj)
            if found and found[0] == "subst" and found[1][0] == "dict":
                items = [(k, v) for k, v in found[1][1] if not (k[0] == "const" and k[1] == attr)]
                items.append((("const", attr), n.expr))
                scope.names[obj] = ("subst", ("dict", items), scope)
                return
            self.report.note("set-attribute", n.target, n.line)
            return
        if "," in n.target:
            self.report.note("set-tuple", n.target, n.line)
            return
        scope.names[n.target] = ("subst", n.expr, scope.child() if False else scope_snapshot(scope))

    def n_setblock(self, n, scope):
        sub = Emitter(self.report, VAL_DQ)
        sub.counter = self.counter
        sub.placeholders = self.placeholders
        sub.emit_all(n.body, scope)
        js = self.value_expr(sub, "tpl")
        scope.names[n.target] = ("js", js)

    def n_with(self, n, scope):
        child = scope.child()
        for k, v in n.args:
            child.names[k] = ("subst", v, scope_snapshot(scope))
        self.emit_all(n.body, child)

    def inline_include(self, name, scope):
        """An include inside a component's x-template: Blade pasted the partial into the template,
        where it reads the component's data and slot names, so it's pasted here too. The partial's
        pushed x-templates can't nest inside the template: they follow the unit's markup."""
        nodes = self.report.loader(name)
        if nodes is None:
            self.report.note("missing-include", name)
            return
        self.report.note("inlined-include", name)
        kept = []
        for n in nodes:
            if n.kind == "call" and n.expr[0] == "call" and n.expr[1] in (("name", "push_once"), ("name", "push")):
                key = repr(n.expr)
                if key not in self.report.pushed:
                    self.report.pushed.add(key)
                    self.report.deferred.append(n)
                continue
            kept.append(n)
        self.emit_all(kept, scope.child())

    def include_scope(self, scope) -> str:
        """The includer's locals, as the object a partial's `scope` prop takes: Jinja gives an
        included template the whole context, loop variables and `with` names included."""
        seen = {}
        s = scope
        while s:
            for name, v in s.names.items():
                if name not in seen and v[0] in ("local", "subst", "js") and re.fullmatch(r"[A-Za-z_]\w*", name):
                    seen[name] = v
            s = s.parent
        if not seen:
            return ""
        comp = ExprCompiler(self.report, "tpl")
        parts = []
        for name in sorted(seen):
            try:
                js = comp.c(("name", name), scope)
            except Unsupported:
                continue
            parts.append(js if js == name else f"{name}: {js}")
        if not parts:
            return ""
        return ("{ " + ", ".join(parts) + " }").replace("&", "&amp;").replace('"', "&quot;")

    def n_include(self, n, scope):
        e = n.expr
        if e[0] == "const" and self.in_xtemplate and self.state == DATA and self.report.loader:
            self.inline_include(e[1], scope)
            return
        if e[0] == "const":
            name = e[1]
            self.report.includes.append(name)
            tag = include_tag(name)
            if self.state == DATA:
                passed = self.include_scope(scope)
                if passed:
                    self.feed(f'<{tag} :scope="{passed}" />')
                else:
                    self.feed(f"<{tag} />")
            else:
                self.report.note("include-outside-markup", name, n.line)
            return
        self.report.note("dynamic-include", repr(e), n.line)
        comp = ExprCompiler(self.report, "tpl")
        passed = self.include_scope(scope)
        bound = f' :scope="{passed}"' if passed else ""
        self.feed(f'<component :is="$include({comp.c(e, scope)})"{bound} />')

    def n_for(self, n, scope):
        comp = ExprCompiler(self.report, "tpl")
        it = n.expr
        child = scope.child()
        depth = loop_depth(scope) + 1
        idx = f"idx{depth}"
        try:
            iter_js = comp.c(it, scope)
        except Unsupported as err:
            self.report.note("unsupported", str(err), n.line)
            return
        if len(n.target) == 1:
            alias = n.target[0]
            child.names[alias] = ("local", alias)
            head = f"({alias}, {idx})"
        else:
            for t in n.target:
                child.names[t] = ("local", t)
            head = f"([{', '.join(n.target)}], {idx})"
            if not iter_js.startswith("$entries("):
                iter_js = f"$entries({iter_js})"
        child.loops.append((idx, iter_js))
        if self.state == DATA:
            source = iter_js if iter_js.startswith("$entries(") or iter_js.startswith("$values(") else f"$iter({iter_js})"
            self.feed(f'<template v-for="{head} in {source}" :key="{idx}">')
            self.emit_all(rewrite_continue(n.body), child)
            self.feed("</template>")
            if n.else_body:
                self.feed(f'<template v-if="!$len({iter_js})">')
                self.emit_all(n.else_body, scope)
                self.feed("</template>")
            return
        if self.state in (VAL_DQ, VAL_SQ, VAL_UQ):
            sub = Emitter(self.report, VAL_DQ)
            sub.counter = self.counter
            sub.placeholders = self.placeholders
            sub.emit_all(n.body, child)
            body_js = self.value_expr(sub, "tpl")
            js = f"$iter({iter_js}).map({head.replace(' in ', '')} => {body_js}).join('')"
            self.raw(self.placeholder(js, scope, "js"))
            return
        self.report.note("for-outside-markup", repr(n.expr)[:100], n.line)

    def value_expr(self, sub: "Emitter", mode: str) -> str:
        parts = PH_RE.split(sub.out)
        pieces = []
        for k, p in enumerate(parts):
            if k % 2 == 0:
                if p:
                    pieces.append(js_str(p))
            else:
                pieces.append(sub.compile_placeholder(int(p), mode, in_string=True))
        if not pieces:
            return "''"
        if len(pieces) == 1:
            return pieces[0]
        return "$cat(" + ", ".join(pieces) + ")"

    def n_if(self, n, scope):
        comp = ExprCompiler(self.report, "tpl")
        if self.state == DATA:
            # Jinja's `if` shares the enclosing scope: a `set` in a branch holds only when that
            # branch is taken, so each name a branch sets becomes a conditional over the branches.
            before = dict(scope.names)
            conds, assigned = [], []
            for k, (cond, body) in enumerate(n.branches):
                c = None
                if cond is None:
                    self.feed("<template v-else>")
                else:
                    try:
                        c = comp.cond(cond, scope)
                    except Unsupported as err:
                        self.report.note("unsupported", str(err), n.line)
                        c = "false"
                    self.feed(f'<template {"v-if" if k == 0 else "v-else-if"}="{c}">')
                scope.names = dict(before)
                self.emit_all(body, scope.child_shared() if hasattr(scope, "child_shared") else scope)
                self.feed("</template>")
                conds.append(c)
                assigned.append({name: entry for name, entry in scope.names.items() if before.get(name) is not entry})
            scope.names = dict(before)
            # The value is read from the template or from a component's script, which spell page
            # props differently (`$page.props` and `$props()`), so it's kept in both spellings.
            names = list(dict.fromkeys(name for branch in assigned for name in branch))

            def spell(compiler, cs):
                spelled = {}
                for name in names:
                    def value(entry):
                        return compiler.c(("name", name), Scope({name: entry}, None)) if entry else compiler.c(("name", name), scope)
                    js = value(before.get(name))
                    for c, branch in reversed(list(zip(cs, assigned))):
                        taken = value(branch[name]) if name in branch else value(before.get(name))
                        js = taken if c is None else f"({c} ? {taken} : {js})"
                    spelled[name] = js
                return spelled

            in_template = spell(comp, conds)
            noted = len(self.report.notes)  # the template pass has noted all there is to note
            script_comp = ExprCompiler(self.report, "script")
            script_conds = []
            for cond, _ in n.branches:
                try:
                    script_conds.append(None if cond is None else script_comp.cond(cond, scope))
                except Unsupported:
                    script_conds.append("false")
            in_script = spell(script_comp, script_conds)
            del self.report.notes[noted:]
            for name in names:
                scope.names[name] = ("js", in_template[name], in_script[name])
            return
        if self.state in (VAL_DQ, VAL_SQ, VAL_UQ):
            js = self.if_value(n, scope)
            self.raw(self.placeholder(js, scope, "js"))
            return
        if self.state in (TAG, AFTERNAME):
            self.conditional_attributes(n, scope)
            return
        if self.state == RAW:
            # An if inside a script: the branches become a template literal.
            self.report.note("if-in-script", "", n.line)
            js = self.if_value(n, scope, mode="script")
            self.raw(self.placeholder(js, scope, "js"))
            return
        if self.state == COMMENT:
            return
        self.report.note("if-in-state", str(self.state), n.line)

    def if_value(self, n, scope, mode="tpl"):
        comp = ExprCompiler(self.report, mode)
        js = "''"
        for cond, body in reversed(n.branches):
            sub = Emitter(self.report, VAL_DQ)
            sub.counter = self.counter
            sub.placeholders = self.placeholders
            sub.emit_all(body, scope)
            val = self.value_expr(sub, mode)
            if cond is None:
                js = val
            else:
                js = f"({comp.cond(cond, scope)} ? {val} : {js})"
        return js

    def conditional_attributes(self, n, scope):
        comp = ExprCompiler(self.report, "tpl")
        per_attr: dict[str, list] = {}
        order = []
        for cond, body in n.branches:
            sub = Emitter(self.report, TAG)
            sub.counter = self.counter
            sub.placeholders = self.placeholders
            sub.emit_all(body, scope)
            text = sub.out
            for m in re.finditer(r'([^\s=]+)(?:\s*=\s*("([^"]*)"|\'([^\']*)\'))?', text):
                name = m.group(1)
                value = m.group(3) if m.group(3) is not None else m.group(4)
                if name not in per_attr:
                    per_attr[name] = []
                    order.append(name)
                per_attr[name].append((cond, value, sub))
        for name in order:
            if name.startswith(("v-", "@", "#")) or name.startswith(":"):
                self.report.note("conditional-directive", name, n.line)
                continue
            js = "undefined" if name not in ("class",) else "''"
            for cond, value, sub in reversed(per_attr[name]):
                if value is None:
                    val = "true"
                else:
                    parts = PH_RE.split(value)
                    pieces = []
                    for k, p in enumerate(parts):
                        if k % 2 == 0:
                            if p:
                                pieces.append(js_str(p))
                        else:
                            pieces.append(sub.compile_placeholder(int(p), "tpl", in_string=True))
                    val = pieces[0] if len(pieces) == 1 else ("''" if not pieces else "$cat(" + ", ".join(pieces) + ")")
                js = val if cond is None else f"({comp.cond(cond, scope)} ? {val} : {js})"
            self.feed(f' :{name}="{js}" ')

    def n_call(self, n, scope):
        e = n.expr
        if e[0] == "call" and e[1][0] == "name":
            fn = e[1][1]
            if fn in ("push_once", "push", "prepend"):
                self.emit_all(n.body, scope)
                return
            if fn == "component":
                self.component(e, n, scope, n.line)
                return
        self.report.note("call-block", repr(e)[:120], n.line)
        self.emit_all(n.body, scope)

    # -- Blade components -----------------------------------------------------------------------

    def component(self, e, node: Node | None, scope: Scope, line: int):
        args, kwargs = e[2], e[3]
        name = args[0][1] if args and args[0][0] == "const" else None
        attrs = args[1] if len(args) > 1 else ("dict", [])
        slots_expr = kwargs.get("slots")
        slot_attrs = kwargs.get("slot_attrs")
        if name in LAYOUTS:
            self.layout(name, node, scope)
            return
        if name in INLINE_COMPONENTS:
            self.inline_component(name, attrs, node, scope)
            return
        tag = COMPONENTS.get(name)
        if tag is None:
            if name and name.startswith("admin::shimmer"):
                tag = "Shimmer"
                attrs = ("dict", [(("const", "name"), ("const", name[len("admin::shimmer."):] if "." in name else ""))] + list(attrs[1] if attrs[0] == "dict" else []))
            else:
                self.report.note("component", str(name), line)
                tag = "MissingComponent"
                attrs = ("dict", [(("const", "name"), ("const", str(name)))])
        self.report.components.append(name)
        comp = ExprCompiler(self.report, "tpl")
        out = [f"<{tag}"]
        if attrs[0] != "dict":
            out.append(f' v-bind="{comp.c(attrs, scope)}"')
        else:
            for k, v in attrs[1]:
                key = k[1] if k[0] == "const" else None
                if key is None:
                    self.report.note("component-attr", repr(k), line)
                    continue
                out.append(" " + self.component_attr(key, v, scope, comp, line))
        if slot_attrs is not None:
            out.append(f' :slot-attrs="{comp.c(slot_attrs, scope)}"')
        if name == "admin::form" and node is not None and attrs[0] == "dict":
            keys = {k[1] for k, _ in attrs[1] if k[0] == "const"}
            if not keys & {"as", "v-slot"}:
                # Blade's form gave its content `v-form`'s scope: the markup inside reads these by name.
                out.append(' v-slot="{ meta, errors, setValues, setFieldError }"')
        if node is None:
            out.append(" />")
            self.feed("".join(out))
            return
        out.append(">")
        self.feed("".join(out))
        slots = slot_bodies(node.body, slots_expr)
        for slot_name, body in slots:
            if slot_name is None:
                self.emit_all(body, scope)
            else:
                self.feed(f"<template #{slot_name}>")
                self.emit_all(body, scope)
                self.feed("</template>")
        self.feed(f"</{tag}>")

    def inline_component(self, name, attrs, node, scope):
        import os
        from jinja import parse_template
        view = INLINE_COMPONENTS[name]
        from sources import VIEWS
        path = os.path.join(VIEWS, *view.split(".")) + ".html"
        nodes = parse_template(open(path).read(), view)
        kept = []
        for n in nodes:
            if n.kind == "call" and n.expr[0] == "call" and n.expr[1] == ("name", "push_once"):
                break
            kept.append(n)
        inner = Scope({}, scope)
        if attrs[0] == "dict":
            for k, v in attrs[1]:
                if k[0] == "const":
                    inner.names[k[1]] = ("subst", v, scope)
        body = node.body if node is not None else []
        inner.names["slot"] = ("nodes", body, scope)
        self.report.components.append(name)
        self.emit_all(kept, inner)

    def component_attr(self, key, v, scope, comp, line):
        dynamic = key.startswith((":", "@", "v-", "#"))
        if dynamic:
            if v[0] == "const" and isinstance(v[1], str):
                return f'{key}="{html_attr(v[1])}"'
            inner = strip_filters(v, ("safe",))
            if inner[0] == "filter" and inner[1] in ("json_encode", "js", "tojson"):
                return f'{key}="{html_attr(comp.c(inner[2], scope))}"'
            # The value is Vue code that MiniJinja wrote: work out the code it wrote.
            sub = Emitter(self.report, VAL_DQ)
            sub.counter = self.counter
            sub.placeholders = self.placeholders
            sub.raw(sub.placeholder(v, scope))
            self.report.note("component-code-attr", f"{key}={v!r}"[:200], line)
            return f'{key}="{html_attr(sub.js_with_placeholders(sub.out, "tpl"))}"'
        if v[0] == "const":
            if v[1] is True:
                return f":{key}=\"true\""
            if v[1] is False:
                return f":{key}=\"false\""
            if v[1] is None:
                return f":{key}=\"null\""
            if isinstance(v[1], (int, float)):
                return f':{key}="{v[1]}"'
            return f'{key}="{html_attr(str(v[1]))}"'
        try:
            return f':{key}="{html_attr(comp.c(strip_filters(v), scope))}"'
        except Unsupported as err:
            self.report.note("unsupported", str(err), line)
            return ""

    def layout(self, name, node, scope):
        slots = slot_bodies(node.body, ("list", [("const", "title")])) if node else []
        for slot_name, body in slots:
            if slot_name == "title":
                sub = Emitter(self.report, VAL_DQ)
                sub.counter = self.counter
                sub.placeholders = self.placeholders
                sub.emit_all(body, scope)
                js = self.value_expr(sub, "tpl")
                self.raw(f'\n<Head :title="{html_attr(trim_js(js))}" />\n')
                self.report.layout = LAYOUTS[name]
        for slot_name, body in slots:
            if slot_name is None:
                self.emit_all(body, scope)
        if not hasattr(self.report, "layout"):
            self.report.layout = LAYOUTS[name]


def trim_js(js: str) -> str:
    return re.sub(r"^\$cat\('\\n\s*', (.*), '\s*'\)$", r"\1", js)


def html_attr(s: str) -> str:
    return s.replace("&", "&amp;").replace('"', "&quot;")


def scope_snapshot(scope: Scope) -> Scope:
    snap = Scope(dict(scope.names), scope.parent)
    snap.loops = list(scope.loops)
    return snap


def loop_depth(scope: Scope) -> int:
    d = 0
    s = scope
    while s:
        d += len(s.loops)
        s = s.parent
    return d


def slot_bodies(body: list[Node], slots_expr):
    """Splits a component call's body into its named slots and its default slot."""
    named = []
    if slots_expr is not None and slots_expr[0] == "list":
        named = [x[1] for x in slots_expr[1]]
    if not named:
        return [(None, body)]
    # The converter wrote `{% if slot == "a" %}..{% elif slot == "b" %}..{% else %}default{% endif %}`.
    significant = [x for x in body if not (x.kind == "text" and not x.value.strip())]
    if len(significant) == 1 and significant[0].kind == "if":
        out = []
        for cond, b in significant[0].branches:
            if cond is None:
                out.append((None, b))
            elif cond[0] == "cmp" and cond[2] == ("name", "slot"):
                out.append((cond[3][1], b))
            else:
                out.append((None, [Node("if", branches=[(cond, b)])]))
        return out
    return [(None, body)]


def include_tag(name: str) -> str:
    return "Include" + "".join(p[:1].upper() + p[1:] for p in re.split(r"[._\-]", name.removeprefix("admin.")))


Scope.child_shared = lambda self: self  # if blocks share their scope with the enclosing block
