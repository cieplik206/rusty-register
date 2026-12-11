#!/usr/bin/env python3
"""Converts the admin panel's MiniJinja views into Vue single-file components.

    python3 tools/admin-port/convert.py admin.sales.orders.view [more views...]
    python3 tools/admin-port/convert.py --all

A page view (one a handler renders) becomes `resources/js/pages/Admin/<Path>.vue`; a view that
pages include becomes `resources/js/admin/screens/<path>/Partial.vue`. The components a view
defines in `x-template` scripts become `resources/js/admin/screens/<path>/<Name>.vue`. Every
conversion writes its notes to `tools/admin-port/reports/<view>.json` for review: what the
converter could not translate is listed there and fixed in the generated files by hand.

The converter is the starting point of the port, not a build step: the generated files are
reviewed, edited and committed, and the views they replace are removed.
"""

from __future__ import annotations

import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(__file__))

from jinja import parse_template  # noqa: E402
from emit import Emitter, Report, Scope, include_tag, PH_OPEN  # noqa: E402

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
from sources import VIEWS
PAGES = os.path.join(ROOT, "resources/js/pages/Admin")
SCREENS = os.path.join(ROOT, "resources/js/admin/screens")
INTERNAL = os.path.join(ROOT, "resources/js/admin/components/internal")
SHIMMERS = os.path.join(ROOT, "resources/js/admin/components/shimmer")
REPORTS = os.path.join(ROOT, "tools/admin-port/reports")


def view_path(view: str) -> str:
    return os.path.join(VIEWS, *view.split(".")) + ".html"


def pascal(seg: str) -> str:
    return "".join(p[:1].upper() + p[1:] for p in re.split(r"[-_]", seg))


def page_component(view: str) -> str:
    """`admin.sales.orders.view` → `Admin/Sales/Orders/View`."""
    return "Admin/" + "/".join(pascal(s) for s in view.split(".")[1:])


def screen_dir(view: str) -> str:
    return os.path.join(SCREENS, *view.split(".")[1:])


def component_name(tag: str) -> str:
    """`v-create-invoice` → `VCreateInvoice`."""
    return "".join(p[:1].upper() + p[1:] for p in tag.split("-"))


X_TEMPLATE_RE = re.compile(
    r'<script\s+type="text/x-template"\s+id="([^"]+)"\s*>(.*?)</script>', re.S
)
SCRIPT_RE = re.compile(r"<script(\s[^>]*)?>(.*?)</script>", re.S)
STYLE_RE = re.compile(r"<style(\s[^>]*)?>(.*?)</style>", re.S)


def find_matching(code: str, start: int, open_c="{", close_c="}") -> int:
    depth = 0
    i = start
    quote = None
    while i < len(code):
        c = code[i]
        if quote:
            if c == "\\":
                i += 2
                continue
            if c == quote:
                quote = None
        elif c in "\"'`":
            quote = c
        elif code.startswith("//", i):
            nl = code.find("\n", i)
            i = len(code) if nl < 0 else nl
            continue
        elif code.startswith("/*", i):
            i = code.index("*/", i) + 2
            continue
        elif c == open_c:
            depth += 1
        elif c == close_c:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ValueError("unbalanced")


def split_components(js: str):
    """The `app.component('v-x', {...})` definitions of a script, and the code around them."""
    import subprocess

    out = subprocess.run(
        ["node", os.path.join(os.path.dirname(__file__), "components.mjs")],
        input=js, capture_output=True, text=True, check=True,
    )
    result = json.loads(out.stdout)
    if result["error"]:
        raise ValueError("script does not parse: " + result["error"])
    comps = {}
    rest = []
    pos = 0
    # acorn counts UTF-16 code units; the scripts are ASCII but for a few characters in strings.
    units = js.encode("utf-16-le")
    def cut(a, b):
        return units[a * 2 : b * 2].decode("utf-16-le")
    total = len(units) // 2
    for c in result["found"]:
        rest.append(cut(pos, c["statementStart"]))
        comps[c["name"]] = cut(c["start"], c["end"])
        pos = c["statementEnd"]
    rest.append(cut(pos, total))
    return comps, "".join(rest)


def strip_template_key(body: str) -> str:
    return re.sub(r"\n?\s*template:\s*['\"]#[\w-]+['\"]\s*,", "", body, count=1)


def indent(text: str, n: int) -> str:
    pad = " " * n
    return "\n".join(pad + line if line.strip() else "" for line in text.splitlines())


def dedent_block(text: str) -> str:
    lines = text.splitlines()
    while lines and not lines[0].strip():
        lines.pop(0)
    while lines and not lines[-1].strip():
        lines.pop()
    widths = [len(l) - len(l.lstrip()) for l in lines if l.strip()]
    w = min(widths) if widths else 0
    return "\n".join(l[w:] if len(l) >= w else l.lstrip() for l in lines)


def tidy(markup: str) -> str:
    # The views put their closing tags after the last expression's padding: `}}      </p>`.
    markup = re.sub(r"(\S)[ \t]{2,}(</?[A-Za-z])", lambda m: m.group(1) + "\n" + m.group(2), markup)
    markup = re.sub(r"(>)[ \t]{2,}(<)", lambda m: m.group(1) + "\n" + m.group(2), markup)
    markup = re.sub(r"[ \t]+\n", "\n", markup)
    markup = re.sub(r"\n{3,}", "\n\n", markup)
    return dedent_block(markup)


HELPER_IMPORT = "import { $t, $tc, $route, $can, $core, $old, $asset, $props, $truthy, $cat, $len } from '@admin/runtime'\n"


# Blade left in the MiniJinja views, which never rendered: what it meant, in Jinja.
# Form-context names a partial needs that its markup only gets from a later fix (postprocess.py).
FORM_CONTEXT_NAMES = {"admin.catalog.products.edit.controls": ("setValues",)}

SOURCE_FIXES = [
    # The images partial read the import type through the page's `$refs`; a partial has its own:
    # it reads the enclosing form's values.
    (
        "{\"type\": \":type:\"}) }}'.replace(':type:', $refs['importType']?.value)",
        "{\"type\": \":type:\"}) }}'.replace(':type:', formValues.type)",
    ),
    # The panel's screens change without a page load: sync the images panel after each visit too.
    (
        "window.addEventListener('load', sync);",
        "window.addEventListener('load', sync);\n\n            document.addEventListener('inertia:navigate', function () {\n                setTimeout(sync);\n            });",
    ),
    # The clipboard button's flash went through `window.app`'s `$emitter`: the panel's bus is `window.emitter`.
    (
        "const emitter = window?.app?.config?.globalProperties?.$emitter;",
        "const emitter = window.emitter;",
    ),
    # Markup built inside an expression: written as markup, so Vue renders the tag.
    (
        '{{ ((attribute.admin_name)|escape ~ (("<span class=\\"required\\"></span>" if (attribute.is_required) is truthy else "")))|safe }}',
        '{{ attribute.admin_name }}{% if (attribute.is_required) is truthy %}<span class="required"></span>{% endif %}',
    ),
    (
        '{{ ((rmaItem.reason.title)|e)|wordwrap(50, "<br>\\n")|safe }}',
        '<span class="break-words">{{ rmaItem.reason.title }}</span>',
    ),
    # A translation pasted into a JS template literal inside a Vue mustache: Vue looks it up.
    (
        '{{ "{{" }} `{{ trans("admin::app.catalog.products.edit.types.bundle.option.sku")|safe }}`.replace(\':sku\', element.product.sku) }}',
        '{{ "{{" }} $t(\'admin::app.catalog.products.edit.types.bundle.option.sku\').replace(\':sku\', element.product.sku) }}',
    ),
    ("...@json(core()->getAllChannels()),", "...{{ core().getAllChannels()|json_encode|safe }},"),
]


def load_view_nodes(view: str):
    """A view's parsed nodes, with the source fixes applied; `None` for a missing view."""
    if not os.path.exists(view_path(view)):
        return None
    source = open(view_path(view)).read()
    for broken, fixed in SOURCE_FIXES:
        source = source.replace(broken, fixed)
    return parse_template(source, view)


class Unit:
    def __init__(self, view: str, is_page: bool):
        self.view = view
        self.is_page = is_page
        self.report = Report(view)
        self.report.partial = not is_page
        self.markup = ""
        self.components: dict[str, dict] = {}  # tag -> {template, script}
        self.module_code = ""
        self.styles = []

    def convert(self):
        source = open(view_path(self.view)).read()
        for broken, fixed in SOURCE_FIXES:
            source = source.replace(broken, fixed)
        nodes = parse_template(source, self.view)
        self.report.loader = load_view_nodes
        em = Emitter(self.report)
        em.emit_all(nodes, Scope({}))
        while self.report.deferred:
            em.emit_all([self.report.deferred.pop(0)], Scope({}))
        out = em.out
        if PH_OPEN in out:
            self.report.note("leftover-placeholder", out[out.index(PH_OPEN) - 80 : out.index(PH_OPEN) + 40])
        templates = {}
        for m in X_TEMPLATE_RE.finditer(out):
            templates[m.group(1)] = m.group(2)
        out = X_TEMPLATE_RE.sub("", out)
        scripts = []
        for m in SCRIPT_RE.finditer(out):
            attrs = m.group(1) or ""
            if "src=" in attrs:
                self.report.note("external-script", attrs)
                continue
            scripts.append(m.group(2))
        out = SCRIPT_RE.sub("", out)
        for m in STYLE_RE.finditer(out):
            self.styles.append(m.group(2))
        out = STYLE_RE.sub("", out)
        module = []
        for js in scripts:
            try:
                comps, rest = split_components(js)
            except ValueError as err:
                self.report.note("script-parse-error", str(err) + " :: " + js[:400])
                comps, rest = {}, js
            for tag, body in comps.items():
                tid = f"{tag}-template"
                tmpl = templates.pop(tid, None)
                if tmpl is None:
                    m = re.search(r"template:\s*['\"]#([\w-]+)['\"]", body)
                    if m:
                        tmpl = templates.pop(m.group(1), None)
                if tmpl is None:
                    self.report.note("component-without-template", tag)
                    tmpl = ""
                self.components[tag] = {"template": tmpl, "script": strip_template_key(body)}
            if rest.strip():
                module.append(dedent_block(rest))
        for tid in templates:
            self.report.note("template-without-component", tid)
        self.module_code = "\n\n".join(m for m in module if m.strip())
        self.markup = out
        self.layout = getattr(self.report, "layout", None)


def internal_tags() -> dict[str, str]:
    """`v-datagrid-mass-action` → the file of every shared component converted so far."""
    out = {}
    for dirpath, _, files in os.walk(INTERNAL):
        for f in files:
            if f.startswith("V") and f.endswith(".vue"):
                name = f[:-4]
                tag = "v" + re.sub(r"([A-Z])", lambda m: "-" + m.group(1).lower(), name[1:])
                out[tag] = os.path.join(dirpath, f)
    return out


def custom_tags(template: str) -> set[str]:
    return set(re.findall(r"<(v-[\w-]+)", template)) | set(re.findall(r"<(Include[A-Za-z0-9]+)", template))


def drop_placeholder_children(markup: str, tags: set[str], with_slots: set[str]) -> str:
    """A component's tag in a page holds the markup shown until Vue mounted it: drop it."""
    for tag in tags:
        if tag in with_slots:
            continue
        pattern = re.compile(rf"<{tag}(\s[^>]*)?>(.*?)</{tag}>", re.S)
        markup = pattern.sub(lambda m: f"<{tag}{m.group(1) or ''} />", markup)
    return markup


def write(path: str, text: str):
    """Write a converted file, unless it was taken over by hand (`hand-maintained` on line 1)."""
    if os.path.exists(path):
        with open(path) as f:
            if "hand-maintained" in f.readline():
                return
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


def relpath(frm: str, to: str) -> str:
    r = os.path.relpath(to, os.path.dirname(frm))
    return r if r.startswith(".") else "./" + r


class Converter:
    def __init__(self):
        self.units: dict[str, Unit] = {}

    def unit(self, view: str, is_page: bool) -> Unit:
        if view in self.units:
            u = self.units[view]
            u.is_page = u.is_page or is_page
            return u
        u = Unit(view, is_page)
        self.units[view] = u
        u.convert()
        for inc in u.report.includes:
            if os.path.exists(view_path(inc)):
                self.unit(inc, False)
            else:
                u.report.note("missing-include", inc)
        return u

    def file_of(self, u: Unit) -> str:
        if u.is_page:
            return os.path.join(PAGES, *[pascal(s) for s in u.view.split(".")[1:]]) + ".vue"
        return os.path.join(screen_dir(u.view), "Partial.vue")

    def comp_file(self, u: Unit, tag: str) -> str:
        if u.view.startswith("admin.components."):
            path = u.view.split(".")[2:]
            if path[-1] == "index":
                path = path[:-1]
            return os.path.join(INTERNAL, *path, component_name(tag) + ".vue")
        return os.path.join(screen_dir(u.view), component_name(tag) + ".vue")

    def available(self, u: Unit, seen=None) -> dict[str, str]:
        """Tag → file of every component the unit's markup may use: the shared components', its
        own and its includes'."""
        seen = seen or set()
        if u.view in seen:
            return {}
        seen.add(u.view)
        out = dict(internal_tags())
        # The booking editor includes these components alongside the dynamically selected form.
        booking = "admin.catalog.products.edit.types.booking."
        if u.view.startswith(booking):
            for view in (booking + "slots", booking + "empty-info"):
                shared = self.units.get(view)
                if shared:
                    for tag in shared.components:
                        out[tag] = self.comp_file(shared, tag)
        for inc in u.report.includes:
            if inc in self.units:
                iu = self.units[inc]
                out.update(self.available(iu, seen))
                out[include_tag(inc)] = self.file_of(iu)
        for tag in u.components:
            out[tag] = self.comp_file(u, tag)
        return out

    def imports_for(self, file: str, template: str, avail: dict[str, str], self_tag=None):
        lines = []
        names = []
        for tag in sorted(custom_tags(template)):
            if tag == self_tag or tag not in avail:
                continue
            name = component_name(tag) if tag.startswith("v-") else tag
            lines.append(f"import {name} from '{relpath(file, avail[tag])}'")
            names.append(name)
        return lines, names

    def write_shimmer(self, u: Unit):
        file = os.path.join(SHIMMERS, *u.view.split(".")[3:]) + ".vue"
        markup = tidy(u.markup)
        props = sorted(u.report.props_used)
        src = [f"<!-- Ported from resources/views/{u.view.replace('.', '/')}.html -->"]
        src.append('<script setup lang="ts">')
        src.append("defineProps<{ " + "; ".join(f"{p}?: any" for p in props) + " }>()" if props else "")
        src.append("</script>")
        src.append("")
        src.append("<template>")
        src.append(indent(markup, 4))
        src.append("</template>")
        write(file, "\n".join(x for x in src) + "\n")

    def write_components_only(self, u: Unit):
        """A Blade component: only its x-templates become files; its wrapper is hand-written."""
        avail = self.available(u)
        saved = self.file_of
        u_markup = u.markup
        u.markup = ""
        self._skip_page = True
        self.write_unit(u)
        self._skip_page = False
        u.markup = u_markup

    def write_unit(self, u: Unit):
        avail = self.available(u)
        slot_tags = {t for t, c in u.components.items() if "<slot" in c["template"]}
        markup = drop_placeholder_children(u.markup, set(u.components), slot_tags)
        markup = tidy(markup)
        file = self.file_of(u)
        lines, names = self.imports_for(file, markup, avail)
        head = [f"<!-- Ported from resources/views/{u.view.replace('.', '/')}.html -->"]
        script = []
        if u.is_page and u.layout:
            script.append("import { Head } from '@inertiajs/vue3'")
            if u.layout == "GuestLayout":
                script.append("import GuestLayout from '@admin/layouts/GuestLayout.vue'")
        script += lines
        if not u.is_page:
            # Names the enclosing `<x-admin::form>` slot gave the Blade partial: here they come
            # from the form's context, which vee-validate provides to everything inside it.
            form_names = {"errors": "useFormErrors", "setValues": "useSetFormValues", "formValues": "useFormValues"}
            used = [n for n in form_names if re.search(r"(?<![\w$.'\"])" + n + r"\b", markup) or n in FORM_CONTEXT_NAMES.get(u.view, ())]
            scoped = "partialScope." in markup
            if scoped:
                script.append("import { computed } from 'vue'")
                script.append("import { usePage } from '@inertiajs/vue3'")
            if used:
                script.append("import { " + ", ".join(form_names[n] for n in used) + " } from 'vee-validate'")
            if scoped:
                script.append("")
                script.append("// The includer's locals (a loop's item, `with` names) over the page's props.")
                script.append("const props = defineProps<{ scope?: Record<string, any> }>()")
                script.append("const page = usePage()")
                script.append("const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))")
            if used:
                script.append("")
                for n in used:
                    script.append(f"const {n} = {form_names[n]}()")
        if u.module_code.strip():
            # The view's own `<script>`s, which Blade ran once when the page loaded: a module the
            # screen imports runs them once too, however often the screen is visited.
            self.report_module(u)
            js_file = re.sub(r"\.vue$", ".view.js", file)
            js = [
                f"// The own scripts of resources/views/{u.view.replace('.', '/')}.html, run once as the page ran them.",
                u.module_code.strip(),
            ]
            declared = re.findall(r"^(?:async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\(", u.module_code, re.M)
            if declared:
                js += [
                    "",
                    "// Blade declared these globally: the view's components and its `onclick` attributes call them by name.",
                    "Object.assign(window, { " + ", ".join(declared) + " })",
                ]
            if not getattr(self, "_skip_page", False):
                write(js_file, "\n".join(js) + "\n")
            script.append(f"import './{os.path.basename(js_file)}'")
        body = "<script setup lang=\"ts\">\n" + "\n".join(script) + "\n"
        if u.is_page and u.layout == "GuestLayout":
            body += "\ndefineOptions({ layout: GuestLayout })\n"
        body += "</script>\n\n"
        template = "<template>\n" + indent(markup, 4) + "\n</template>\n"
        style = ""
        if u.styles:
            style = "\n<style>\n" + "\n".join(dedent_block(s) for s in u.styles) + "\n</style>\n"
        if not getattr(self, "_skip_page", False):
            write(file, "\n".join(head) + "\n" + body + template + style)

        for tag, c in u.components.items():
            cf = self.comp_file(u, tag)
            tmpl = tidy(drop_placeholder_children(c["template"], set(u.components), slot_tags))
            # A component's template has no includer: it reads the page's props.
            tmpl = tmpl.replace("partialScope.", "$page.props.")
            ilines, inames = self.imports_for(cf, tmpl, avail, self_tag=tag)
            obj = c["script"].strip()
            assert obj.startswith("{") and obj.endswith("}")
            inner = obj[1:-1].rstrip()
            comps = ""
            if inames:
                comps = "\n    components: { " + ", ".join(inames) + " },\n"
            uses = helpers_used(obj)
            src = [f"<!-- `{tag}`, ported from resources/views/{u.view.replace('.', '/')}.html -->"]
            # Bagisto's Options API code, kept as the JavaScript it was: the typechecker reads it
            # with `checkJs` (tsconfig.ported.json), the panel's own TypeScript strictly.
            src.append("<script>")
            src.append("import { defineComponent } from 'vue'")
            if uses:
                src.append("import { " + ", ".join(sorted(uses)) + " } from '@admin/runtime'")
            src += ilines
            src.append("")
            src.append("export default defineComponent({")
            body = dedent_obj(inner)
            # The component's own `name:` would repeat the one given here: keep ours.
            body = re.sub(r"^    name: ['\"][^'\"]*['\"],\n", "", body, count=1, flags=re.M)
            src.append(f"    name: '{component_name(tag)}',{comps}")
            src.append(body)
            if not tmpl.strip() and "render(" not in inner:
                src.append("    render: () => null,")
            src.append("})")
            src.append("</script>")
            if tmpl.strip():
                src.append("")
                src.append("<template>")
                src.append(indent(tmpl, 4))
                src.append("</template>")
            write(cf, "\n".join(src) + "\n")

    def report_module(self, u: Unit):
        u.report.note("module-code", u.module_code[:200])

    def write_reports(self):
        os.makedirs(REPORTS, exist_ok=True)
        for u in self.units.values():
            r = u.report
            data = {
                "view": u.view,
                "page": page_component(u.view) if u.is_page else None,
                "file": os.path.relpath(self.file_of(u), ROOT),
                "components": sorted(os.path.relpath(self.comp_file(u, t), ROOT) for t in u.components),
                "layout": u.layout,
                "includes": r.includes,
                "dropped_render_events": r.events,
                "core_methods": sorted(r.core),
                "config_keys": sorted(r.config_keys),
                "blade_components": sorted(set(x for x in r.components if x)),
                "notes": r.notes,
            }
            with open(os.path.join(REPORTS, u.view + ".json"), "w") as f:
                json.dump(data, f, indent=2)


def runtime_exports() -> list[str]:
    src = open(os.path.join(os.path.dirname(__file__), "../../resources/js/admin/runtime.ts")).read()
    names = set(re.findall(r"^export (?:async )?(?:function|const|let) (\$\w+)", src, re.M))
    for block in re.findall(r"^export \{([^}]*)\}", src, re.M):
        names |= {n.strip().split(" as ")[-1] for n in block.split(",") if n.strip().startswith("$")}
    return sorted(names, key=len, reverse=True)


_HELPERS = None


def helpers_used(code: str) -> set[str]:
    global _HELPERS
    if _HELPERS is None:
        _HELPERS = re.compile(r"(?<![\w.$])(" + "|".join(re.escape(n) for n in runtime_exports()) + r")(?![\w$])")
    return set(_HELPERS.findall(code))


def dedent_obj(inner: str) -> str:
    lines = inner.splitlines()
    while lines and not lines[0].strip():
        lines.pop(0)
    widths = [len(l) - len(l.lstrip()) for l in lines if l.strip()]
    w = min(widths) if widths else 0
    return "\n".join(("    " + l[w:]) if l.strip() else "" for l in lines)


DYNAMIC_PARTIALS = [
    "admin.catalog.products.edit.types.",
    "admin.catalog.products.edit.types.booking.",
    "admin.configuration.custom-views.",
]


def page_views() -> list[str]:
    inv = json.load(open(os.path.join(os.path.dirname(__file__), "inventory.json")))
    return sorted({s["view"] for s in inv["screens"] if s.get("view")})


def component_views(prefix: str) -> list[str]:
    base = os.path.join(VIEWS, "admin/components")
    out = []
    for dirpath, _, files in os.walk(base):
        for f in files:
            if f.endswith(".html"):
                rel = os.path.relpath(os.path.join(dirpath, f), VIEWS)
                view = rel[:-5].replace("/", ".")
                if view.startswith(prefix):
                    out.append(view)
    return sorted(out)


def main(argv):
    conv = Converter()
    if argv == ["--shimmers"]:
        for v in component_views("admin.components.shimmer."):
            u = Unit(v, False)
            u.report.props_mode = True
            u.convert()
            conv.write_shimmer(u)
        print("shimmers written")
        return
    if argv == ["--components"]:
        for v in component_views("admin.components."):
            if ".shimmer." in v:
                continue
            try:
                conv.unit(v, False)
            except Exception as err:  # noqa: BLE001
                conv.units.pop(v, None)
                print(f"FAILED {v}: {err}")
        for u in conv.units.values():
            if u.view.startswith("admin.components."):
                conv.write_components_only(u)
        conv.write_reports()
        print(f"{len(conv.units)} component views, {sum(len(u.components) for u in conv.units.values())} components")
        return
    views = page_views() if argv == ["--all"] else argv
    for v in views:
        conv.unit(v, True)
    if argv == ["--all"]:
        # Views an include names at run time (`{% include "...types." ~ product.type %}`, a
        # configuration field's `path`): each becomes a partial `$include()` finds.
        for prefix in DYNAMIC_PARTIALS:
            folder = os.path.dirname(view_path(prefix + "x"))
            for name in sorted(os.listdir(folder)):
                if name.endswith(".html"):
                    conv.unit(prefix + name[: -len(".html")], False)
    for u in conv.units.values():
        conv.write_unit(u)
    conv.write_reports()
    notes = sum(len(u.report.notes) for u in conv.units.values())
    print(f"{len(conv.units)} views, {sum(len(u.components) for u in conv.units.values())} components, {notes} notes")


if __name__ == "__main__":
    main(sys.argv[1:])
