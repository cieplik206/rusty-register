"""Fixes applied to the converter's output, kept here so that re-running the conversion keeps them.

Each fix is (file, old, new): `old` must occur in the converted file, or the fix is reported as
stale. Run after `convert.py`: `python3 tools/admin-port/postprocess.py`.
"""
import glob
import json
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "../.."))
JS = os.path.join(ROOT, "resources/js")

FIXES = [
    ('admin/screens/catalog/products/edit/types/booking/event/VEventBooking.vue', "($cat('ticketItem.special_price_from ? \\'required|after:', $date('Y-m-d H:i:s', ($date($now()?.toDateString?.())?.timestamp?.() - 1)), '\\' : \\'\\''))", "ticketItem.special_price_from ? 'required|after:' + $page.props.bookingDateMin : ''"),
    ('admin/screens/catalog/products/edit/types/booking/event/VEventBooking.vue', 'name="[description]"', 'name="description"'),
    ('admin/screens/catalog/products/edit/types/booking/event/VEventBooking.vue', 'tickets: (($truthy($props().bookingProduct) ? $props().bookingProduct?.event_tickets : [])),', 'ticketItem: {},\n            tickets: $props().bookingProduct?.event_tickets ?? [],'),
    ('admin/screens/catalog/products/edit/types/booking/event/VEventBooking.vue', '...this.tickets[foundIndex].params,', '...this.tickets[foundIndex],'),
    ('admin/screens/catalog/products/edit/types/booking/slots/VSlots.vue', ' ::type="bookingType"', ' :type="bookingType"'),
    ('admin/screens/catalog/products/edit/types/booking/default/VDefaultBooking.vue', ' ::type="bookingType"', ' type="default"'),
    ('admin/screens/catalog/products/edit/types/booking/event/VEventBooking.vue', ' ::type="event"', ' type="event"'),
    ('admin/screens/catalog/products/edit/types/booking/appointment/Partial.vue', '$bookingProduct ?? []', '$page.props.bookingProduct ?? []'),
    ('admin/screens/catalog/products/edit/types/booking/VBookingInformation.vue', '<option :value="`${item}>`"\n                                v-bind="$attrString($t($cat(\'admin::app.catalog.products.edit.types.booking.type.\', item)))"\n    </option>', '<option :value="item">{{ $t(\'admin::app.catalog.products.edit.types.booking.type.\' + item) }}</option>'),
    ("admin/screens/catalog/attributes/create/VCreateAttributes.vue", "($cat('{ \\'', ($core.getDefaultLocaleCodeFromDefaultChannel() == locale?.code ? 'required' : ''), '\\' : ! isNullOptionChecked }'))", "{ required: $core.getDefaultLocaleCodeFromDefaultChannel() == locale?.code && !isNullOptionChecked }"),
    ("admin/screens/catalog/attributes/edit/VEditAttributes.vue", "($cat('{ \\'', ($core.getDefaultLocaleCodeFromDefaultChannel() == locale?.code ? 'required' : ''), '\\' : ! isNullOptionChecked }'))", "{ required: $core.getDefaultLocaleCodeFromDefaultChannel() == locale?.code && !isNullOptionChecked }"),
    ("admin/screens/settings/taxes/rates/create/VCreateTaxrate.vue", "`${$old('country')}`", "$old('country', '')"),
    ("admin/screens/settings/taxes/rates/create/VCreateTaxrate.vue", "`${$old('state')}`", "$old('state', '')"),
    ("admin/screens/sales/refunds/create/VCreateRefund.vue", "items: {},", "items: Object.fromEntries(($props().order?.items ?? []).map(item => [item.id, item.qty_to_refund])),"),
    ("admin/screens/catalog/products/edit/types/downloadable/VDownloadableLinks.vue",
     ":href=\"selectedLink.sample_file_url\"\n                                                    class=\"break-all text-sm text-blue-600 transition-all hover:underline\"\n                                                    target=\"_blank\"\n                                                    v-if=\"selectedLink.file_url\"",
     ":href=\"selectedLink.file_url\"\n                                                    class=\"break-all text-sm text-blue-600 transition-all hover:underline\"\n                                                    target=\"_blank\"\n                                                    v-if=\"selectedLink.file_url\""),
    ("admin/screens/configuration/field-type/VConfigurable.vue", "parseInt(value || 0)", "[true, 1, '1', 'true'].includes(value)"),
    ("admin/screens/catalog/products/edit/types/downloadable/VDownloadableLinks.vue", "$page.props.currentLocale?.code", "$page.props.editLocale?.code"),
    # Blade put `v-slugify` / `v-slugify-target` on the input only for `url_key` / `name`; the
    # directives take that condition as their value instead.
    (
        "admin/screens/catalog/products/edit/controls/Partial.vue",
        """                    v-bind="field"
                                                >""",
        """                    v-bind="field"
                    v-slugify="partialScope.attribute?.code == 'url_key'"
                    v-slugify-target="partialScope.attribute?.code == 'name' ? { target: 'url_key', set: setValues } : null"
                >""",
    ),
    # The datagrid's shimmer sizes were Blade props of `admin::datagrid.table`; `DataTable` provides them.
    ("admin/components/internal/datagrid/table/VDatagridTable.vue", "$page.props.shimmerMultiRow", "shimmer.multiRow"),
    ("admin/components/internal/datagrid/table/VDatagridTable.vue", "$page.props.shimmerColumns", "shimmer.columns"),
    ("admin/components/internal/datagrid/table/VDatagridTable.vue", "$page.props.shimmerMassAction", "shimmer.massAction"),
    (
        "admin/components/internal/datagrid/table/VDatagridTable.vue",
        "    name: 'VDatagridTable',",
        "    name: 'VDatagridTable',\n    inject: { shimmer: { from: 'datagridShimmer', default: () => ({ columns: 6, multiRow: null, massAction: null }) } },",
    ),
    # The Blade view passed `value` twice; Jinja kept the last one.
    (
        "admin/screens/sales/rma/custom-fields/edit/VRmaCustomField.vue",
        ''':value="(($old('type') ?? $page.props.rmaData?.type))" ''',
        "",
    ),
    # An inline handler cannot `return`: the decline button's checks run in a function.
    ("pages/Admin/Sales/EuWithdrawals/View.vue", '@click="\n                                    if (! $refs', '@click="() => {\n                                    if (! $refs'),
    ("pages/Admin/Sales/EuWithdrawals/View.vue", "agree: () => $refs['declineForm'].submit(),\n                                    });\n                                \"", "agree: () => $refs['declineForm'].submit(),\n                                    });\n                                }\""),
    # The Blade view built the `v-model` expression as a string; it is the expression itself.
    ("admin/screens/sales/refunds/create/VCreateRefund.vue", "v-model=\"($cat('refund.items[', item?.id, ']'))\"", "v-model=\"refund.items[item.id]\""),
    # A button busy with its request ignores clicks, so a slow save can't be sent twice.
    (
        "admin/components/internal/button/VButton.vue",
        "    <button\n        v-else\n        :class=\"[buttonClass, '']\"\n    >",
        "    <button\n        v-else\n        :class=\"[buttonClass, '']\"\n        aria-busy=\"true\"\n        @click.capture.prevent.stop\n    >",
    ),
    # TinyMCE comes from the panel's build, loaded when the first editor mounts, and an editor
    # is removed with its screen, so Inertia can show the screen again.
    (
        "admin/components/internal/tinymce/VTinymce.vue",
        "import { defineComponent } from 'vue'\n",
        "import { defineComponent } from 'vue'\nimport { loadTinymce, removeTinymce } from '@admin/plugins/tinymce'\n",
    ),
    ("admin/components/internal/tinymce/VTinymce.vue", "    mounted() {\n        this.init();", "    mounted() {\n        loadTinymce().then(() => this.init());"),
    (
        "admin/components/internal/tinymce/VTinymce.vue",
        "    methods: {\n        init() {",
        "    beforeUnmount() {\n        removeTinymce(this.selector);\n    },\n\n    methods: {\n        init() {",
    ),
    # The Blade view defined `BASE_URL` in its script tag.
    (
        "admin/components/internal/seo/VSeoHelper.vue",
        "import { defineComponent } from 'vue'\n",
        "import { defineComponent } from 'vue'\nimport { $url } from '@admin/runtime'\n\nconst BASE_URL = $url('/').replace(/\\/$/, '')\n",
    ),
    # The payment block's extension point: sections packages add at `admin.order.details.payment`.
    (
        "pages/Admin/Sales/Orders/View.vue",
        "                    </Accordion>\n                    <!-- Invoice Information-->",
        "                    </Accordion>\n                    <!-- Sections packages add beside the payment information -->\n                    <SectionOutlet mount=\"admin.order.details.payment\" :sections=\"$page.props.sections\" />\n                    <!-- Invoice Information-->",
    ),
]


# Every converted file gets these, by pattern rather than by place.
PATTERN_FIXES = [
    # The Blade views wrote `@json(core()->getAllChannels())` into a script, which never rendered.
    ("...@json(core()->getAllChannels())", "...$core.getAllChannels()"),
    ("{ 'content': { 'v-pre': true } }", "{ 'content': {} }"),
]

# A Jinja `{{ trans(...) }}` inside a JS string of a Vue expression came out as a nested
# mustache: `{{ x ? '{{ $t('a') }}' : '...' }}`, or `'@{{ name }}'` where Blade escaped it for Vue.
# Inside an expression, the string is the expression itself: `(… $t('a') …)`.
NESTED = re.compile(r"""(['"])([^'"{}\n]*?)@?\{\{\s*(.+?)\s*\}\}([^'"{}\n]*?)\1""")


def unnest(expr: str) -> str:
    def repl(m: re.Match) -> str:
        quote, before, inner, after = m.group(1), m.group(2), m.group(3), m.group(4)
        parts = []
        if before:
            parts.append(quote + before + quote)
        parts.append("(" + inner + ")")
        if after:
            parts.append(quote + after + quote)
        return "(" + " + ".join(parts) + ")" if len(parts) > 1 else parts[0]

    previous = None
    while previous != expr:
        previous, expr = expr, NESTED.sub(repl, expr)
    return expr


def mustaches(template: str) -> str:
    """Rewrite nested mustaches inside each top-level `{{ … }}` and bound attribute value."""
    out, i, n = [], 0, len(template)
    while i < n:
        start = template.find("{{", i)
        if start < 0:
            out.append(template[i:])
            break
        out.append(template[i:start])
        depth, j = 0, start
        while j < n:
            if template.startswith("{{", j):
                depth += 1
                j += 2
            elif template.startswith("}}", j):
                depth -= 1
                j += 2
                if depth == 0:
                    break
            else:
                j += 1
        region = template[start:j]
        if region.count("{{") > 1:
            region = "{{" + unnest(region[2:-2]) + "}}"
        out.append(region)
        i = j
    text = "".join(out)
    return re.sub(
        r'((?:\s:|\s@|\sv-)[\w.:\-\[\]]*=")([^"]*\{\{[^"]*)(")',
        lambda m: m.group(1) + unnest(m.group(2)) + m.group(3),
        text,
    )


def converted_files():
    for top in ("pages", "admin/screens", "admin/components/internal", "admin/components/shimmer"):
        for dirpath, _, files in os.walk(os.path.join(JS, top)):
            for f in files:
                if f.endswith(".vue"):
                    yield os.path.join(dirpath, f)


_HTML_TRANSLATIONS = None


def html_translations() -> list[str]:
    """The English translations holding markup, by key (`admin::app.errors.support`)."""
    global _HTML_TRANSLATIONS
    if _HTML_TRANSLATIONS is None:
        def flat(d, prefix=""):
            for k, v in d.items():
                if isinstance(v, dict):
                    yield from flat(v, prefix + k + ".")
                else:
                    yield prefix + k, v
        found = []
        for path in sorted(glob.glob(os.path.join(ROOT, "resources/lang/*/en.json"))):
            ns = os.path.basename(os.path.dirname(path))
            for k, v in flat(json.load(open(path))):
                if isinstance(v, str) and re.search(r"<[a-zA-Z/]", v):
                    found.append(f"{ns}::{k}")
        _HTML_TRANSLATIONS = found
    return _HTML_TRANSLATIONS


def pattern_fixes() -> None:
    for path in converted_files():
        text = open(path).read()
        if "hand-maintained" in text.split("\n", 1)[0]:
            continue
        new = text
        if "/edit/types/booking/" in path:
            new = re.sub(r"[ \t]+$", "", new, flags=re.M)
        for old, rep in PATTERN_FIXES:
            new = new.replace(old, rep)
        # A translation holding markup, which Blade printed unescaped: `v-html`, its replacements escaped.
        new = re.sub(
            r"\{\{\s*\$t\('(" + "|".join(re.escape(k) for k in html_translations()) + r")'(.*?)\s*\}\}",
            lambda m: f'<span v-html="$tHtml(\'{m.group(1)}\'{m.group(2)}"></span>',
            new,
            flags=re.S,
        )
        # Blade wrote the shipment quantity's `:disabled` as code (`'' || source != '1'`); bound
        # as a string it would always disable the input: it is that code here.
        new = re.sub(
            r''':disabled="\(\$cat\('\\'', \(\$truthy\((.*?)\) \? '' : '1'\), '\\' \|\| source != \\'', inventorySource\?\.id, '\\''\)\)"''',
            lambda m: f':disabled="!$truthy({m.group(1)}) || source != inventorySource?.id"',
            new,
        )
        # The datagrid's `body` slot never gave `setCurrentSelectionMode`: the listener was a no-op
        # (the datagrid sets the mode when its indices change).
        new = re.sub(r'\n[ \t]*@change="setCurrentSelectionMode"', "", new)
        # An attribute's `validations` is the object literal Blade printed into `:rules`.
        new = re.sub(r':rules="\((?=[^"]*\bvalidations)', ':rules="$rules(', new)
        start = new.find("<template>")
        end = new.rfind("</template>")
        if start >= 0 and end > start:
            # Template expressions have no `this`: `this.$refs` there is `$refs`.
            template = mustaches(new[start:end]).replace("this.$", "$")
            # `v-pre` kept Vue off text the server had already rendered; that text is Vue's now.
            template = re.sub(r"[ \t]*\bv-pre\b(?![-=\w])\s*?(?=[\s/>])", "", template)
            if '<script setup lang="ts">' in new:
                # Blade's arrow callbacks in a TypeScript screen's template: their items are the
                # list's untyped JSON.
                template = re.sub(r"(?<=\()(\s*)([A-Za-z_$][\w$]*) =>", r"\1(\2: any) =>", template)
                # A grid's column groups, written as a literal list of lists.
                template = re.sub(
                    r'(v-for="[^"]*? in )(\[\[[^"\]]*\](?:, \[[^"\]]*\])*\])"',
                    r'\1(\2 as string[][])"',
                    template,
                )
            # Vue decodes `&amp;` in a directive's expression, vue-tsc does not, and Tailwind reads
            # `[&>*]:` variants from the source text: write `&`.
            template = re.sub(
                r'(\s(?:(?::|@|#|v-)[^\s="]*|class)=")([^"]*)"',
                lambda m: m.group(1) + m.group(2).replace("&amp;", "&") + '"',
                template,
            )
            new = new[:start] + template + new[end:]
        if new != text:
            open(path, "w").write(new)


def view_globals() -> None:
    """Declare, for the typechecker, the functions views expose on `window` as Blade's scripts did."""
    names = set()
    scripts = glob.glob(os.path.join(JS, "**/*.view.js"), recursive=True)
    for path in [*converted_files(), *scripts]:
        for m in re.finditer(r"^Object\.assign\(window, \{ ([^}]*) \}\)$", open(path).read(), re.M):
            names.update(n.strip() for n in m.group(1).split(","))
    lines = [
        "// Generated by tools/admin-port/postprocess.py: the functions the converted views expose on",
        "// `window`, as Blade's inline scripts declared them globally.",
        "export {}",
        "",
        "declare global {",
    ]
    lines += [f"    function {n}(...args: any[]): any" for n in sorted(names)]
    lines += ["}", ""]
    out = os.path.join(JS, "admin/screens/view-globals.d.ts")
    text = "\n".join(lines)
    if not os.path.exists(out) or open(out).read() != text:
        open(out, "w").write(text)


def main() -> int:
    pattern_fixes()
    view_globals()
    stale = 0
    for rel, old, new in FIXES:
        path = os.path.join(JS, rel)
        text = open(path).read()
        if new and new in text:
            continue
        if old not in text and not new:
            continue
        if old not in text:
            print(f"stale fix: {rel}: {old[:60]!r}")
            stale += 1
            continue
        text = text.replace(old, new)
        open(path, "w").write(text)
    return 1 if stale else 0


if __name__ == "__main__":
    sys.exit(main())
