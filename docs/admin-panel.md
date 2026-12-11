# The admin panel

The admin panel is an [Inertia](https://inertiajs.com) application: Rust handlers answer with a page
component's name and its props, and Vue 3 + TypeScript renders it in the browser. There is no
server-side rendering. The MiniJinja admin views are gone. The one HTML template left is the root
view, which boots the app. The admin e-mail templates and the order items partial stay, because Rust
still renders them.

- Screen-by-screen map (route → page → actions → permission → test): [`admin-screens.md`](admin-screens.md)
- `view_render_event` points the views had, and what replaces each: [`admin-render-events.md`](admin-render-events.md)

## Architecture

| Piece | Where |
| --- | --- |
| Inertia adapter, root view, shared props (`panel`) | `src/admin_ui/mod.rs` (`AdminInertia`, `middleware()`, `page()`) |
| Built-asset lookup (Vite manifests, import map) | `src/admin_ui/assets.rs` |
| Section registry (extension API, server side) | `src/admin_ui/sections.rs` |
| Add-on Vue sources for the shop's bundle | `src/admin_ui/frontend.rs` |
| Panel entry, runtime helpers | `resources/js/admin/app.ts`, `resources/js/admin/runtime.ts` |
| Page components (one per screen) | `resources/js/pages/Admin/**` |
| Converted screen parts (components, partials) | `resources/js/admin/screens/**` |
| Layouts | `resources/js/admin/layouts/` (`AdminLayout`, `GuestLayout`, `SidebarNav`) |
| Page shells | `resources/js/admin/components/page/` (`ListPage`, `DetailPage`, `FormPage`) |
| Shared controls | `resources/js/admin/components/ui/` (`Button`, `FormField`, `TextInput`, `Select`, `Dialog`, `Badge`, `DataTable`, `variants.ts`) |
| Section rendering (client side) | `resources/js/admin/sections/` (`SectionOutlet`, `SectionBoundary`, `PanelSection`, `registry.ts`) |
| SDK for add-ons (`@rusty-register/admin`) | `resources/js/admin/sdk/index.ts` |
| Theme | `resources/css/admin/theme.css` |
| Built bundle (committed, published) | `public/themes/admin/panel` |

Each admin route keeps its URL, name, prefix (`APP_ADMIN_URL`), middleware, redirects, flash
messages, validation errors, JSON endpoints and downloads. A screen handler now returns
`admin_ui::page("admin.sales.orders.view", props)`, not a view.

Every page receives the `panel` prop:

- `csrf_token`, `old` (old input), `admin`, `permissions`;
- `menu`, built in Rust from the menu tree and filtered by the admin's ACL;
- `route` (the current route name);
- `ui`: locale, direction, dark mode, sidebar state, `theme`, translation bootstrap URL;
- `app` and `core`: a few configuration values the screens read.

Translations come from `panel.ui.bootstrap_url`, a JSON file per locale whose URL carries a hash of
its content, so the browser caches it until the translations change.

`AdminLayout` draws the header and the sidebar for every screen, and the login and password screens
use `GuestLayout`. The sidebar keeps the menu's order and groups and marks the current item with
`aria-current="page"`. It works by keyboard, and on narrow screens it opens as a drawer from the
header's menu button.

## Install and build

In a shop (an application that depends on `rusty-register`):

```bash
cargo run -- rusty-register:publish
```

```bash
cargo run -- migrate --force
```

`publish` copies the panel's build, its manifest and the theme into the application. A production
shop needs neither Node nor Vite to serve the panel. Node is needed only to build the shop's own
extensions bundle when an add-on ships a Vue component:

```bash
npm install
```

```bash
npm run build:admin-extensions
```

In this repository, rebuild the core bundle after changing anything under `resources/js` or
`resources/css`, and commit `public/themes/admin/panel`:

```bash
npm run build:admin
```

```bash
npm run typecheck:admin
```

```bash
npm run typecheck:ported
```

`typecheck:admin` is strict and covers the layouts, controls, sections, SDK, runtime and pages. It
must report 0 errors. `typecheck:ported` checks the screens converted from Blade, with `strict` off
and `checkJs` on. Its findings are mostly dynamic-shape property access carried over from the Bagisto
sources and are informational.

## Extending a screen

A screen exposes **mount points**, each with a stable name. Today the order detail page has
`admin.order.details.payment` (`sections::ORDER_DETAILS_PAYMENT`, context `OrderContext`).
The product edit page exposes `admin.product.edit.details` (`sections::PRODUCT_EDIT_DETAILS`).
Its `ProductContext` contains `product_id` and `admin`. Extension forms render after the core
form and submit to their own authorized routes. The core filters each provider's permission before resolving its props.
`sections::MOUNT_POINTS` lists them all.

A package registers a `SectionProvider` at a mount point from its service provider's `register`:

```rust
use rusty_register::admin_ui::sections::{self, OrderContext, Panel, Section, SectionFuture, SectionProvider, Tone, Action};

struct TransferSection;

impl SectionProvider<OrderContext> for TransferSection {
    fn id(&self) -> &str { "acme-pay.transfer" }            // unique at the mount point, namespaced
    fn order(&self) -> i32 { 10 }                            // lower first; ties by id
    fn permission(&self) -> Option<&str> { Some("sales.orders.view") }

    fn resolve<'a>(&'a self, context: &'a OrderContext) -> SectionFuture<'a> {
        Box::pin(async move {
            if context.order.payment_method.as_deref() != Some("moneytransfer") {
                return Ok(None);                             // not this order: no section
            }
            let mut panel = Panel::new("Acme Pay — bank transfer")
                .status("Awaiting transfer", Tone::Warning)
                .text("Reference", format!("AP-{}", context.order.increment_id))
                .money("Amount due", context.order.grand_total, "USD");
            if context.admin.can("sales.invoices.create") {
                panel = panel.action(
                    Action::post("confirm", "Confirm transfer received", confirm_url(context.order.id))
                        .confirm("Record the transfer as received?"),
                );
            }
            Ok(Some(Section::panel(panel)))
        })
    }
}

// in ServiceProvider::register
sections::register(app, sections::ORDER_DETAILS_PAYMENT, TransferSection);
admin_ui::admin_routes(app, |route| {
    route.post("/acme-pay/orders/{order}/confirm-transfer", confirm_transfer);
});
```

The full working examples are `tests/fixtures/addons/acme-pay` (a declarative panel with an action)
and `tests/fixtures/addons/acme-notes` (a Vue component with a form).

### Rules the registry enforces

- **Order.** Sections are sorted by `order()`, then by `id()`, so the order is the same on every
  request, whatever order the packages registered in.
- **Collisions.** Registering a second section with the same id at the same mount point panics at
  boot. The message names the id and the mount point, so one package can never silently hide
  another. On the client, registering a component key twice keeps the first registration and logs
  the refusal (`registrationErrors()`).
- **Removal.** A section exists only while its package registers it. Removing the package removes
  the section; there is nothing to clean up in the shop.
- **Permission.** A section whose `permission()` the admin lacks is skipped before `resolve` runs,
  so its data never reaches the page.
- **Applicability.** `resolve` returns `Ok(None)` when the section doesn't apply, for example for
  another payment method or a missing record. Everything `resolve` returns is sent to the browser,
  so return only what the section shows.

### Declarative sections: `Section::panel`

`Panel::new(title)` takes, in any order:

- `.description(text)` and `.status(label, Tone)`;
- fields: `.text`, `.money`, `.date`, `.badge` and `.linked`, or `.field(label, FieldValue)`;
- `.link(label, url)` and `.action(Action::post(id, label, url).confirm(message).tone(Tone))`.

`Tone` is one of `Neutral`, `Success`, `Warning`, `Danger` or `Info`.

The core draws a panel with its own controls and theme, from the bundle already shipped. A
declarative section therefore needs **no npm build** in the shop. Every value is rendered as text,
never as HTML. An action posts with the panel's CSRF token, through the panel's confirm dialog when
`confirm` is set.

### Component sections: `Section::component`

`Section::component("acme-notes.order-notes", props)` names a Vue component by **key**, and the props
must serialize to a JSON object. The add-on ships the component's source and registers its folder:

```rust
rusty_register::admin_ui::frontend::register(app, "acme-notes", concat!(env!("CARGO_MANIFEST_DIR"), "/frontend"));
```

`rusty-register:publish` copies it to `resources/js/vendor/acme-notes/`. The shop registers the
component in **its own** entry, `resources/js/admin-extensions.ts`, which `publish` writes once and
never overwrites:

```ts
import { registerSectionComponents } from '@rusty-register/admin'
import acmeNotes from './vendor/acme-notes'   // { 'acme-notes.order-notes': OrderNotes }

registerSectionComponents(acmeNotes)
```

Then the shop rebuilds its bundle with `npm run build:admin-extensions`. The output goes to
`public/themes/admin/extensions` and is loaded before the panel's own bundle.

- **Shared imports.** `vue`, `@inertiajs/vue3` and `@rusty-register/admin` stay external, and the
  root view's import map points them at the panel's own chunks. A component therefore runs on the
  panel's Vue instance and uses the panel's controls and theme.
- **What a component receives.** It gets `{ sectionId, mount, props }`.
- **What the SDK offers.** It exports:
  - the controls: `Button`, `FormField`, `TextInput`, `Select`, `Dialog`, `Badge` and `DataTable`;
  - `variants`, the class names the controls use;
  - `useAdmin()`, which gives translations, routes, the CSRF token and permissions;
  - `http`, an axios instance that sends the CSRF token.
- **A missing registration.** If the shop's bundle doesn't register the key, or the component
  throws, the section shows a readable diagnostic card (`data-section-diagnostic`) naming the key and
  how to register it. The rest of the screen keeps working.
- **Only local, registered code.** The server sends only a key, never code or a URL. Only components
  the shop compiled into its bundle can render, and after the build the panel loads only local
  files: no Vite server and no CDN.

### Handlers check for themselves

A section hides what the admin may not see, but its routes must still refuse requests on their own:

```rust
async fn confirm_transfer(session: Session, Params(order): Params<u32>) -> laravel::Result<Response> {
    admin_ui::authorize("sales.invoices.create")?;          // 403 without the permission
    let order = Order::find_or_fail(order).await?;          // 404 for an unknown order
    if payment_method(order.id).await?.as_deref() != Some("moneytransfer") {
        return Err(laravel::abort(403));                    // not an order this add-on handles
    }
    // ... change the order, flash, redirect back to the order
}
```

- **The admin prefix and its guards.** `admin_ui::admin_routes` places a package's routes under the
  admin prefix, behind the admin session, the ACL bouncer, the no-cache headers and the
  maintenance-mode check.
- **CSRF.** Writes go through the standard CSRF middleware. Inertia forms and the SDK's `http`
  send the token.

## Distribution and upgrade

`rusty-register:publish` sorts the files it delivers into three groups:

| Kind | Files | Existing file | `--force` | `--assets` |
| --- | --- | --- | --- | --- |
| Customisable | views, translations, `resources/data`, theme assets, fonts | kept | overwritten | kept |
| Package-managed | `public/themes/admin/panel` (build + manifest), `resources/css/vendor/rusty-register/theme.css`, `vite.admin-extensions.config.mjs`, `resources/js/vendor/<package>/` | kept | overwritten | **replaced whole** |
| The shop's own | `resources/js/admin-extensions.ts`, `resources/css/admin-extensions.css`, `package.json` | kept | kept | kept |

A translation file the shop already has is kept, but `publish` adds the keys the package added since
it was published. The shop's own lines, customised or not, stay as they are, so new screens are
translated in an upgraded shop.

`--assets` writes each managed directory next to the old one and then swaps it in. The manifest and
the files it names therefore always change together, and files from the previous build don't linger.

To update the core, or an add-on that ships Vue sources:

```bash
cargo update -p rusty-register
```

```bash
cargo run -- migrate --force
```

```bash
cargo run -- rusty-register:publish --assets
```

```bash
npm run build:admin-extensions
```

The last step is needed only when the shop has an extensions bundle. A shop never copies a core
`.vue` file, either to install an add-on or to update the core. To customise a screen's look, change
the theme; to add to a screen, use a section.

### Upgrading from the MiniJinja panel

1. Run the update commands above. Customised published files, such as shop views and translations,
   are kept, translation files gain the new keys, and the new panel build replaces the old one.
2. The old build in `public/themes/admin/default` is no longer used and can be deleted.
3. Copies of `resources/views/admin/**` that the shop customised are no longer read, except
   `admin/emails/**` and `admin/sales/orders/items.html`: the admin screens are Vue pages now.
   Move such changes into a section or the theme.
4. `theme::listen_render` listeners for `bagisto.admin.*` events are still accepted but never
   called, and registering one logs a warning. [`admin-render-events.md`](admin-render-events.md)
   lists every former point and what replaces it.

## Theme and variants

`resources/css/admin/theme.css` defines every colour, font, radius and control size as a CSS
variable (`--rr-*`), and `@theme inline` maps Tailwind's utilities onto them.

- **A palette.** The root element's `data-theme` attribute selects it. Set `ADMIN_THEME=<name>`, and
  define the variables under `[data-theme="<name>"]` in the shop's `resources/css/admin-extensions.css`.
  `forest` ships as an example. Dialogs and drawers teleported to `<body>` inherit the palette, and
  dark mode is the `.dark` class.
- **One place per look.** `resources/js/admin/components/ui/variants.ts` holds the classes of every
  shared control. Changing `--rr-action` or `--rr-button-height`, or one entry there, changes lists,
  forms, dialogs and both kinds of add-on section at once. The acceptance spec checks exactly that.

## The converter

The screens under `resources/js/admin/screens` and most pages were generated from the MiniJinja views
by `tools/admin-port`, then fixed where the generator couldn't follow:

```bash
python3 tools/admin-port/convert.py --all
```

```bash
python3 tools/admin-port/postprocess.py
```

```bash
node tools/admin-port/check-sfc.mjs
```

The views are read from a git ref that still has them, the port's base, named by
`ADMIN_PORT_SOURCE_REF` (`tools/admin-port/sources.py`); the published history doesn't carry it, so
the converter only runs in a checkout that does. A file whose first line says "hand-maintained" is
never regenerated. The two inventory documents are generated as well:

```bash
python3 tools/admin-port/inventory.py --markdown
```

```bash
python3 tools/admin-port/render_events.py
```

## Tests

| Suite | Command |
| --- | --- |
| Backend admin (handlers, props, ACL, screens) | `cargo test -p rusty-register --test admin` |
| Admin Playwright (PostgreSQL) | `tools/e2e/e2e-sharded.sh admin` |
| Acceptance: fresh shop outside the repo, add-ons, roles, prefix, phone width, palette (`all` adds a shop upgraded from `ACCEPTANCE_BASE_REF`) | `tools/acceptance/run.sh` |
