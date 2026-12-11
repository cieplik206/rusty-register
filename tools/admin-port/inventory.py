#!/usr/bin/env python3
"""Lists the admin panel's routes: method, URI, route name, handler, the view the handler renders,
the ACL permission that guards the route and whether the menu links to it.

    python3 tools/admin-port/inventory.py            # writes tools/admin-port/inventory.json
    python3 tools/admin-port/inventory.py --markdown # prints the screen table

The port to Inertia started from this list: every GET route that rendered an HTML view is a
screen, and every screen got an Inertia page.
"""

from __future__ import annotations

import json
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))

# Views the reporting handler and the cart rules' edit helper pick at run time.
VIEW_OVERRIDES = {
    "reporting::sales::index": ["admin.reporting.sales.index"],
    "reporting::customers::index": ["admin.reporting.customers.index"],
    "reporting::products::index": ["admin.reporting.products.index"],
    "reporting::sales::view": ["admin.reporting.view"],
    "reporting::customers::view": ["admin.reporting.view"],
    "reporting::products::view": ["admin.reporting.view"],
    "marketing::promotions::cart_rules::edit": ["admin.marketing.promotions.cart-rules.edit"],
    "marketing::promotions::cart_rules::copy": ["admin.marketing.promotions.cart-rules.edit"],
}

# Routes that render no view of their own: a redirect, or another page's view after a redirect.
NOT_SCREENS = {
    "index",  # `/admin`: redirects to the dashboard or the login
    "sales::orders::reorder",  # redirects to the order form
    "catalog::products::sync",  # redirects to the products
    "settings::exchange_rates::update_rates",  # redirects to the exchange rates
    "notifications::viewed_notifications",  # redirects to the order
    "customers::addresses::index",  # JSON for the customer page
}

# The view a handler renders when it names several (its redirects name the others).
VIEW_CHOICE = {
    "sales::orders::create": "admin.sales.orders.create",
    "sessions::create": "admin.users.sessions.create",
    "forget_password::create": "admin.users.forget-password.create",
    "appearance::sections::index": "admin.appearance.sections.index",
    "configuration::index": "admin.configuration.index",
}

# Screens a route renders besides its main view: the configuration's sections.
EXTRA_SCREENS = [
    {
        "method": "GET",
        "uri": "/admin/configuration/{slug}/{slug2}",
        "name": "admin.configuration.index",
        "handler": "configuration::index",
        "view": "admin.configuration.edit",
    },
    {
        "method": "GET",
        "uri": "(any admin error: 401, 403, 404, 500, 503)",
        "name": "",
        "handler": "support::core::exceptions::respond",
        "view": "admin.errors.index",
    },
]


def named_routes():
    src = open(os.path.join(ROOT, "src/routes/names.rs")).read()
    out = {}
    for m in re.finditer(r'\(\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)",?\s*\)', src):
        name, methods, uri = m.groups()
        for method in methods.split("|"):
            out[(method, uri)] = name
    return out


def acl():
    items = json.load(open(os.path.join(ROOT, "resources/data/config/acl.json")))
    roles = {}
    for item in items:
        routes = item.get("route") or []
        if isinstance(routes, str):
            routes = [routes]
        for r in routes:
            roles[r] = item["key"]
    return roles


def menu_routes():
    menu = json.load(open(os.path.join(ROOT, "resources/data/config/menu.json")))["admin"]
    return {m["route"]: m["key"] for m in menu}


def middleware_lists():
    src = open(os.path.join(ROOT, "src/http/middleware/admin.rs")).read()
    def const(name):
        m = re.search(name + r": &\[&str\] = &\[(.*?)\];", src, re.S)
        return set(re.findall(r'"([^"]+)"', m.group(1)))
    return const("UNRESTRICTED_ROUTES"), const("OPEN_ROUTES")


def parse_routes():
    web = open(os.path.join(ROOT, "src/routes/web.rs")).read()
    funcs = {m.group(1): m.group(2) for m in re.finditer(r"\nfn (\w+)\(route: &mut Router\) \{(.*?)\n\}", web, re.S)}
    main = re.search(r"pub fn routes\(.*?\n\}", web, re.S).group(0)
    guest_part, auth_part = main.split(".middleware(bouncer)")
    auth_part = auth_part.split("// The installer")[0]
    sections = [("guest", guest_part, {})]
    for name in re.findall(r"(\w+)\(route\);", auth_part):
        sections.append(("admin", funcs[name], uses(funcs[name])))
    sections.append(("admin", auth_part, {}))
    guest_funcs = re.findall(r"(\w+)\(route\);", guest_part)
    for name in guest_funcs:
        sections.append(("guest", funcs[name], uses(funcs[name])))
    routes = []
    seen = set()
    for area, body, al in sections:
        for method, path, handler in walk(body):
            key = (method, path, handler)
            if key in seen:
                continue
            seen.add(key)
            routes.append((area, method, "/admin" + path if path != "/" else "/admin", resolve(handler, al)))
    return routes


def uses(body):
    al = {}
    for u in re.finditer(r"use ([\w:]+)::\{([^}]*)\}", body):
        for n in re.split(r"[,\s]+", u.group(2)):
            n = n.strip()
            if not n:
                continue
            al[n] = u.group(1) + "::" + n if n != "self" else u.group(1)
            if n == "self":
                al[u.group(1).split("::")[-1]] = u.group(1)
    for u in re.finditer(r"use ([\w:]+)::(\w+);", body):
        al[u.group(2)] = u.group(1) + "::" + u.group(2)
    return al


def walk(body):
    stack = [""]
    toks = re.finditer(
        r'route\s*\.prefix\("([^"]*)"\)\s*\.group\(\|route\| \{|\.(get|post|put|delete|patch)\(\s*"([^"]*)",\s*([\w:]+)\s*,?\s*\)|\}\);',
        body,
    )
    for t in toks:
        if t.group(1) is not None:
            stack.append(stack[-1] + t.group(1))
        elif t.group(2):
            yield t.group(2).upper(), stack[-1] + t.group(3), t.group(4)
        elif len(stack) > 1:
            stack.pop()


def resolve(handler, al):
    parts = handler.split("::")
    if parts[0] in al:
        parts = al[parts[0]].split("::") + parts[1:]
    if parts[0] == "admin":
        parts = parts[1:]
    return "::".join(parts)


def handler_views(handler):
    if handler in VIEW_OVERRIDES:
        return VIEW_OVERRIDES[handler]
    *mod, fn = handler.split("::")
    base = os.path.join(ROOT, "src/http/handlers/admin", *mod)
    for f in (base + ".rs", os.path.join(base, "mod.rs")):
        if os.path.exists(f):
            src = open(f).read()
            m = re.search(r"pub(?:\(crate\))? async fn " + fn + r"\b(.*?)\n\}", src, re.S)
            if not m:
                return []
            return sorted(set(re.findall(r'"(admin\.[\w.\-]+)"', m.group(1))))
    return []


def page_of(view):
    return "Admin/" + "/".join("".join(p[:1].upper() + p[1:] for p in re.split(r"[-_]", s)) for s in view.split(".")[1:])


def tests_for(uri):
    """The admin Playwright specs that open the route, by the path their page objects visit."""
    stem = re.sub(r"\{[^}]+\}.*$", "", uri).rstrip("/").removeprefix("/")
    if stem in ("admin",):
        return []
    hits = set()
    pages = os.path.join(ROOT, "tests/e2e/admin")
    for dirpath, _, files in os.walk(pages):
        for f in files:
            if f.endswith(".ts"):
                text = open(os.path.join(dirpath, f)).read()
                if re.search(r"[\"'`/]" + re.escape(stem.removeprefix("admin/")) + r"[\"'`/?]", text):
                    hits.add(os.path.relpath(os.path.join(dirpath, f), os.path.join(ROOT, "tests/e2e/admin")))
    return sorted(hits)


_BACKEND = None


def backend_tests_for(name, uri, page=None):
    """The backend test files (tests/admin) that request the route, by its name or its path, or
    that assert its page."""
    global _BACKEND
    if _BACKEND is None:
        _BACKEND = {}
        for dirpath, _, files in os.walk(os.path.join(ROOT, "tests/admin")):
            for f in files:
                if f.endswith(".rs"):
                    path = os.path.join(dirpath, f)
                    _BACKEND[os.path.relpath(path, ROOT)] = open(path).read()
    stem = re.sub(r"\{[^}]+\}.*$", "", uri).rstrip("/")
    needles = [f'"{name}"'] if name else []
    if page:
        needles.append(f'"{page}"')
    if stem not in ("", "/admin"):
        needles.append(stem.removeprefix("/admin") + '"')
        needles.append(stem.removeprefix("/admin") + "/")
    return sorted(path for path, text in _BACKEND.items() if any(n in text for n in needles))


def actions_of(screen, routes):
    """The routes a screen's forms and buttons send to: the other routes of its resource."""
    prefix = screen["name"].rsplit(".", 1)[0] + "."
    return sorted(
        f"{r['method']} {r['name'].removeprefix(prefix)}"
        for r in routes
        if r is not screen and r["name"].startswith(prefix) and not r["screen"]
    )


def main():
    names = named_routes()
    roles = acl()
    menu = menu_routes()
    unrestricted, open_routes = middleware_lists()
    screens = []
    for area, method, uri, handler in parse_routes():
        name = names.get((method, uri), "")
        views = handler_views(handler)
        is_screen = method == "GET" and bool(views) and handler not in NOT_SCREENS
        if area == "guest":
            permission = "guest"
        elif name in open_routes:
            permission = "signed-in (open)"
        elif name in unrestricted:
            permission = "any admin"
        else:
            permission = roles.get(name, "")
        page = None
        view = None
        if is_screen:
            view = VIEW_CHOICE.get(handler) or views[0]
            page = page_of(view)
        screens.append({
            "method": method,
            "uri": uri,
            "name": name,
            "handler": handler,
            "screen": is_screen,
            "view": view,
            "page": page,
            "permission": permission,
            "menu": menu.get(name),
            "tests": tests_for(uri) if is_screen else [],
        })
    for extra in EXTRA_SCREENS:
        screens.append({**extra, "screen": True, "page": page_of(extra["view"]),
                        "permission": "configuration" if extra["view"].startswith("admin.configuration") else "any",
                        "menu": None, "tests": tests_for(extra["uri"]) if extra["uri"].startswith("/") else []})
    data = {"screens": screens}
    if "--markdown" in sys.argv:
        print("| URI | Route | Vue page | Actions | Permission | Menu | Verified by |")
        print("| --- | --- | --- | --- | --- | --- | --- |")
        for s in screens:
            if s["screen"]:
                actions = ", ".join(actions_of(s, screens)) if s["name"] else ""
                specs = [f"e2e `{t}`" for t in s["tests"] if t.startswith("tests/")]
                backend = backend_tests_for(s["name"], s["uri"], s["page"])
                specs += [f"`{t.removeprefix('tests/')}`" for t in backend[:4]]
                if len(backend) > 4:
                    specs.append(f"+{len(backend) - 4} more")
                print(f"| `{s['uri']}` | `{s['name']}` | `{s['page']}` | {actions} | {s['permission']} | {s['menu'] or ''} | {', '.join(specs)} |")
        return
    with open(os.path.join(os.path.dirname(__file__), "inventory.json"), "w") as f:
        json.dump(data, f, indent=1)
    print(len(screens), "routes,", sum(1 for s in screens if s["screen"]), "screens")


if __name__ == "__main__":
    main()
