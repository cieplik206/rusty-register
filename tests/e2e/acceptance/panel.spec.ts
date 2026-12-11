/**
 * The admin panel in an installed shop, through the normal screens and routes: the custom prefix,
 * signing in, two roles and what the server refuses them, both add-on sections on the order
 * detail page, lists, forms, keyboard and phone use, and one theme change reaching everything.
 */
import fs from "node:fs";
import path from "node:path";
import { expect, test, type Locator, type Page } from "@playwright/test";

import { validImage } from "../helpers/media-files";
import { MediaGalleryField } from "../admin/pages/admin/components/MediaGalleryField";
import {
    appRoot,
    expectNoHorizontalScroll,
    expectVisibleFocus,
    login,
    pageObject,
    palette,
    panel,
    postAs,
    prefix,
    seed,
    shot,
    superAdmin,
} from "./support";

const transfer = seed.orders.moneytransfer;
const cash = seed.orders.cashondelivery;

const payment = (page: Page) => page.locator('[data-section="acme-pay.transfer"]');
const notes = (page: Page) => page.locator("[data-acme-notes]");

async function openOrder(page: Page, id: number): Promise<void> {
    const response = await page.goto(panel(`sales/orders/view/${id}`));
    expect(response?.status()).toBe(200);
    await expect(page.locator('[data-mount="admin.order.details.payment"]')).toBeVisible();
}

async function openFirstProduct(page: Page): Promise<void> {
    await page.goto(panel("catalog/products"));
    const row = page.locator("div.row:not(.datagrid-head):not(:has(.shimmer))").first();
    await row.locator("span.icon-sort-right").filter({ visible: true }).first().click();
    await expect(page).toHaveURL(/catalog\/products\/edit\/\d+/);
    await page.waitForLoadState("networkidle");
}

test.describe("prefix and signing in", () => {
    test("a guest is sent to the login page under the custom prefix, then into the panel", async ({ page }) => {
        await page.goto(panel(`sales/orders/view/${transfer}`));
        await expect(page).toHaveURL(new RegExp(`${prefix}/login$`));
        expect((await pageObject(page)).component).toBe("Admin/Users/Sessions/Create");

        await page.getByPlaceholder("Email").fill(superAdmin.email);
        await page.getByPlaceholder("Password").fill(superAdmin.password);
        await page.getByRole("button", { name: "Sign In" }).click();
        // Back to the screen the guest asked for, as Bagisto's intended redirect does.
        await expect(page).toHaveURL(new RegExp(`${prefix}/sales/orders/view/${transfer}$`));
        await expect(page.locator('[data-mount="admin.order.details.payment"]')).toBeVisible();
    });

    test("a wrong password keeps the guest on the login page with the panel's message", async ({ page }) => {
        await page.goto(panel("login"));
        await page.getByPlaceholder("Email").fill(superAdmin.email);
        await page.getByPlaceholder("Password").fill("not-the-password");
        await page.getByRole("button", { name: "Sign In" }).click();
        await expect(page).toHaveURL(new RegExp(`${prefix}/login$`));
        await expect(page.getByText("Please check your credentials and try again.")).toBeVisible();
    });

    test("an empty login form shows each field's error beside it", async ({ page }) => {
        await page.goto(panel("login"));
        await page.getByRole("button", { name: "Sign In" }).click();
        await expect(page.getByText(/email address field is required/i)).toBeVisible();
        await expect(page.getByText(/password field is required/i)).toBeVisible();
    });

    test("only the custom prefix serves the panel", async ({ page }) => {
        if (prefix === "/admin") {
            test.skip(true, "the shop uses the default prefix");
        }
        const response = await page.goto("/admin/login");
        expect(response?.status()).toBe(404);
    });
});

test.describe("the order screen's add-on sections", () => {
    test.beforeEach(async ({ page }) => login(page, superAdmin));

    test("the declarative section shows for the bank-transfer order only, as text", async ({ page }) => {
        await openOrder(page, transfer);
        const section = payment(page);
        await expect(section).toBeVisible();
        await expect(section.getByRole("heading", { name: "Acme Pay — bank transfer" })).toBeVisible();
        await expect(section).toContainText(`AP-`);
        // The plugin's value holds markup: it is shown as text, never parsed.
        await expect(section).toContainText("<b>ACME");
        expect(await section.locator("b").count()).toBe(0);
        await page.locator('[data-mount="admin.order.details.payment"]').screenshot({ path: shot("order-sections") });
        await page.screenshot({ path: shot("order-detail"), fullPage: true });

        await openOrder(page, cash);
        await expect(payment(page)).toHaveCount(0);
        expect(JSON.stringify((await pageObject(page)).props.sections)).not.toContain("acme-pay");
        // The Vue section is for every order.
        await expect(notes(page)).toBeVisible();
    });

    test("the plugin's action refuses an order that isn't paid by bank transfer", async ({ page }) => {
        await openOrder(page, cash);
        const response = await postAs(page, panel(`acme-pay/orders/${cash}/confirm-transfer`));
        expect(response.status()).toBe(403);
    });

    test("the Vue form validates beside its field and adds a note, shown as text", async ({ page }) => {
        await openOrder(page, cash);
        const form = notes(page);
        await form.getByRole("button", { name: "Add note" }).click();
        await expect(form.getByRole("alert")).toHaveText("The note field is required.");
        await expect(form.getByLabel("New note")).toHaveAttribute("aria-invalid", "true");

        const text = `Call <i>back</i> ${Date.now()}`;
        await form.getByLabel("New note").fill(text);
        await form.getByRole("button", { name: "Add note" }).click();
        await expect(form.locator("[data-acme-notes-list] li").last()).toHaveText(text);
        await expect(form.getByRole("alert")).toHaveCount(0);
        expect(await form.locator("i").count()).toBe(0);
    });

    test("without the shop's registration the Vue section explains itself and the screen keeps working", async ({ page }) => {
        const build = path.join(appRoot, "public/themes/admin/extensions");
        const aside = `${build}.aside`;
        fs.renameSync(build, aside);
        try {
            await openOrder(page, transfer);
            const notice = page.locator('[data-section="acme-notes.notes"][data-section-diagnostic]');
            await expect(notice).toBeVisible();
            await expect(notice).toContainText("acme-notes.order-notes");
            await expect(payment(page)).toBeVisible();
            await expect(page.getByText("Payment and Shipping")).toBeVisible();
            await notice.screenshot({ path: shot("missing-registration") });
        } finally {
            fs.renameSync(aside, build);
        }
    });
});

test.describe("roles and what the server refuses", () => {
    test("a clerk sees the order without the action, and the action itself refuses them", async ({ page }) => {
        await login(page, seed.admins.clerk);
        await openOrder(page, transfer);

        await expect(payment(page)).toBeVisible();
        await expect(payment(page).getByRole("button", { name: "Confirm transfer received" })).toHaveCount(0);
        expect(JSON.stringify((await pageObject(page)).props.sections)).not.toContain("confirm-transfer");
        const status = await payment(page).locator("h2 ~ *").first().textContent();

        const response = await postAs(page, panel(`acme-pay/orders/${transfer}/confirm-transfer`));
        expect(response.status()).toBe(403);

        await openOrder(page, transfer);
        expect(await payment(page).locator("h2 ~ *").first().textContent()).toBe(status);
    });

    test("an admin whose role has no orders is refused the order and the add-ons' routes, and the order is unchanged", async ({ page }) => {
        await login(page, seed.admins.catalog);

        const response = await page.goto(panel(`sales/orders/view/${transfer}`));
        expect(response?.status()).toBe(401);
        const props = (await pageObject(page)).props;
        expect(props.order).toBeUndefined();
        expect(props.sections).toBeUndefined();

        expect((await postAs(page, panel(`acme-pay/orders/${transfer}/confirm-transfer`))).status()).toBe(403);
        expect((await postAs(page, panel(`acme-notes/orders/${transfer}/notes`), { note: "from the catalogue" })).status()).toBe(403);

        await page.context().clearCookies();
        await login(page, superAdmin);
        await openOrder(page, transfer);
        await expect(notes(page)).not.toContainText("from the catalogue");
    });
});

test.describe("lists and forms", () => {
    test.beforeEach(async ({ page }) => login(page, superAdmin));

    test("a list keeps its search and page when the admin comes back to it", async ({ page }) => {
        const rows = page.locator("div.row:not(.datagrid-head):not(:has(.shimmer))");
        const search = page.locator('input[name="search"]:visible');
        const pageNumber = page.locator('input[type="text"]:visible').filter({ hasNot: search }).last();

        await page.goto(panel("catalog/products"));
        await search.fill("a");
        await Promise.all([page.waitForResponse((response) => {
            const url = decodeURIComponent(response.url());
            return url.includes("filters[all]") && url.includes("a");
        }), search.press("Enter")]);
        await expect(rows.first()).toBeVisible();
        const next = page.locator("span.icon-sort-right").first();
        await next.click();
        await page.waitForLoadState("networkidle");
        const pageBefore = await pageNumber.inputValue();
        const firstRow = (await rows.first().innerText()).trim();

        await rows.first().locator("span.icon-sort-right").filter({ visible: true }).first().click();
        await expect(page).toHaveURL(/catalog\/products\/edit\/\d+/);
        await page.goBack();
        await expect(page).toHaveURL(/catalog\/products$/);
        await page.waitForLoadState("networkidle");

        await expect(search).toHaveValue("a");
        await expect(pageNumber).toHaveValue(pageBefore);
        await expect(rows.first()).toContainText(firstRow.split("\n")[0]);
    });

    test("the product form shows a field's error beside it and keeps an uploaded image", async ({ page }) => {
        await openFirstProduct(page);
        const editUrl = page.url();

        await page.goto(editUrl);
        const previousImages: { id: number }[] = (await pageObject(page)).props.product.images;
        const previousIds = new Set(previousImages.map(image => image.id));

        const name = page.locator('input[name="name"]');
        const original = await name.inputValue();
        await name.fill("");
        await page.getByRole("button", { name: "Save Product" }).click();
        await expect(page.locator("#name ~ p, input[name=name] ~ p, [id$='name-error']").filter({ hasText: /required/i }).first()).toBeVisible();
        await name.fill(original);

        const images = MediaGalleryField.underHeading(page, "Images");
        const stored = await page
            .getByText("Images", { exact: true })
            .locator('xpath=ancestor::div[.//input[@type="file" and contains(@id, "_imageInput")]][1]')
            .locator("div.group:has(img)")
            .filter({ visible: true })
            .count();
        await images.attach(validImage(`acceptance-${Date.now()}.png`));
        await page.getByRole("button", { name: "Save Product" }).click();
        await expect(page.getByText(/updated successfully/i).first()).toBeVisible();

        // Observe a cold reload even if the successful save already displayed the preview.
        await page.route("**/*", route => route.continue());
        const imageRequests = new Set<string>();
        page.on("request", request => {
            if (request.resourceType() === "image") imageRequests.add(request.url());
        });
        await page.goto(editUrl);
        await MediaGalleryField.underHeading(page, "Images").expectStored(stored + 1);
        const uploaded = (await pageObject(page)).props.product.images.filter((image: { id: number }) => !previousIds.has(image.id));
        expect(uploaded).toHaveLength(1);
        const { preview_url, url } = uploaded[0];
        expect(preview_url).toMatch(/\.webp$/);
        expect(preview_url).not.toBe(url);
        expect(imageRequests.has(new URL(preview_url, editUrl).href)).toBe(true);
        expect(imageRequests.has(new URL(url, editUrl).href)).toBe(false);
        await page.screenshot({ path: shot("product-edit"), fullPage: true });
    });
});

test.describe("keyboard, phone and theme", () => {
    test.beforeEach(async ({ page }) => login(page, superAdmin));

    test("the sidebar is reachable by keyboard with visible focus and marks the current page", async ({ page }) => {
        await page.goto(panel("sales/orders"));
        const current = page.locator('nav [aria-current="page"]').first();
        await expect(current).toBeVisible();
        await expect(current).toHaveAttribute("href", new RegExp(`${prefix}/sales/orders$`));

        await page.keyboard.press("Tab");
        await expect(page.getByRole("link", { name: /skip to content/i })).toBeFocused();
        await expectVisibleFocus(page);

        let reached = false;
        for (let i = 0; i < 40 && !reached; i++) {
            await page.keyboard.press("Tab");
            reached = await page.evaluate(() => !!document.activeElement?.closest("nav") && document.activeElement?.tagName === "A");
        }
        expect(reached, "Tab reaches the sidebar's links").toBe(true);
        await expectVisibleFocus(page);
    });

    test("a dialog opened by keyboard traps focus, closes with Escape and returns focus to its opener", async ({ page }) => {
        await openOrder(page, transfer);
        const opener = page.getByRole("button", { name: /^Cancel$/ }).or(page.locator('[data-action="confirm-transfer"]')).first();
        if ((await opener.count()) === 0) {
            test.skip(true, "the order offers no confirmation to open");
        }
        await opener.focus();
        await page.keyboard.press("Enter");
        const dialog = page.getByRole("alertdialog");
        await expect(dialog).toBeVisible();
        expect(await dialog.evaluate((element) => element.contains(document.activeElement))).toBe(true);
        for (let i = 0; i < 5; i++) {
            await page.keyboard.press("Tab");
            expect(await dialog.evaluate((element) => element.contains(document.activeElement))).toBe(true);
        }
        await expectVisibleFocus(page);
        await page.screenshot({ path: shot("dialog") });
        await page.keyboard.press("Escape");
        await expect(dialog).toBeHidden();
        await expect(opener).toBeFocused();
    });

    test("at 375px the menu opens from its button, works by keyboard and nothing scrolls sideways", async ({ page }) => {
        await page.setViewportSize({ width: 375, height: 812 });
        for (const screen of ["dashboard", "sales/orders", `sales/orders/view/${transfer}`, "catalog/products"]) {
            await page.goto(panel(screen));
            await page.waitForLoadState("networkidle");
            await expectNoHorizontalScroll(page);
        }

        await page.goto(panel("sales/orders"));
        const toggle = page.locator('button[aria-controls="admin-menu-drawer"]');
        await expect(toggle).toBeVisible();
        await expect(toggle).toHaveAttribute("aria-expanded", "false");
        await toggle.focus();
        await page.keyboard.press("Enter");
        await expect(toggle).toHaveAttribute("aria-expanded", "true");
        const drawer = page.locator("#admin-menu-drawer");
        await expect(drawer.getByRole("link", { name: "Dashboard" })).toBeVisible();
        await expect(drawer.locator('[aria-current="page"]').first()).toBeVisible();
        await page.keyboard.press("Tab");
        expect(await drawer.evaluate((element) => element.contains(document.activeElement))).toBe(true);
        await expectVisibleFocus(page);
        // The drawer slides in: picture it once its transition is over.
        await page.evaluate(() =>
            Promise.all(
                document
                    .getAnimations()
                    .filter((animation) => animation.effect?.getTiming().iterations !== Infinity)
                    // A cancelled transition rejects `finished`: it is over all the same.
                    .map((animation) => animation.finished.catch(() => undefined)),
            ),
        );
        await page.screenshot({ path: shot("mobile-menu") });
        await page.keyboard.press("Escape");
        await expect(toggle).toHaveAttribute("aria-expanded", "false");
        await expect(toggle).toBeFocused();

        await openOrder(page, transfer);
        await expectNoHorizontalScroll(page);
        await page.screenshot({ path: shot("mobile-order"), fullPage: true });
    });

    test("one change to the action colour and button height reaches lists, forms, dialogs and both add-on sections", async ({ page }) => {
        const look = async (button: Locator) =>
            button.evaluate((element) => {
                const css = getComputedStyle(element);
                return { background: css.backgroundColor, height: Math.round(element.getBoundingClientRect().height) };
            });
        const change = async () =>
            page.addStyleTag({ content: ":root, :root[data-theme] { --rr-action: rgb(190, 18, 60); --rr-button-height: 3.25rem; }" });
        const expected = { background: "rgb(190, 18, 60)", height: 52 };
        // Buttons animate their colour and size (`transition-all`): read them once settled.
        const settles = (button: Locator) => expect.poll(() => look(button), { timeout: 5000 }).toEqual(expected);

        await page.goto(panel("sales/orders"));
        await change();
        const listButton = page.locator(".primary-button").first();
        await settles(listButton);

        await openFirstProduct(page);
        await change();
        await settles(page.getByRole("button", { name: "Save Product" }));

        await openOrder(page, transfer);
        await change();
        await settles(notes(page).getByRole("button", { name: "Add note" }));
        const action = payment(page).locator("[data-action]");
        if (await action.count()) {
            await settles(action.first());
            await action.first().click();
            await settles(page.getByRole("alertdialog").getByRole("button", { name: "Agree", exact: true }));
            await page.keyboard.press("Escape");
        } else {
            // A shop whose transfer was confirmed by an earlier run: the panel's own confirm
            // dialog, from a list's mass delete, which Escape cancels.
            await page.goto(panel("catalog/products"));
            await change();
            await page.locator('label[for^="mass_action_select_record_"]').filter({ visible: true }).first().click();
            await page.getByRole("button", { name: "Select Action" }).click();
            await page.getByRole("link", { name: "Delete", exact: true }).click();
            await settles(page.getByRole("alertdialog").getByRole("button", { name: "Agree", exact: true }));
            await page.keyboard.press("Escape");
        }
        await page.screenshot({ path: shot("one-change"), fullPage: true });
    });

    test("the shop's palette reaches the page, its teleported dialogs and the add-on sections", async ({ page }) => {
        test.skip(!palette, "run with ADMIN_THEME set");
        await openOrder(page, transfer);
        await expect(page.locator("html")).toHaveAttribute("data-theme", palette);
        const action = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--rr-action").trim());
        const background = (selector: string) =>
            page.locator(selector).first().evaluate((element) => getComputedStyle(element).backgroundColor);
        const resolved = await page.evaluate((value) => {
            const probe = document.createElement("div");
            probe.style.backgroundColor = value;
            document.body.append(probe);
            const color = getComputedStyle(probe).backgroundColor;
            probe.remove();
            return color;
        }, `var(--rr-action)`);
        expect(action).not.toBe("");
        expect(await background("[data-acme-notes] button[type=submit]")).toBe(resolved);
        await page.getByRole("button", { name: /^Cancel$/ }).first().click().catch(() => {});
        const dialog = page.getByRole("alertdialog");
        if (await dialog.isVisible()) {
            expect(await dialog.getByRole("button", { name: "Agree", exact: true }).evaluate((element) => getComputedStyle(element).backgroundColor)).toBe(resolved);
            await page.screenshot({ path: shot("palette-dialog") });
            await page.keyboard.press("Escape");
        }
        await page.screenshot({ path: shot("palette-order"), fullPage: true });
    });
});

// Last: confirming the transfer takes the add-on's action away, and the tests above use it.
test.describe("the add-on's action", () => {
    test("the admin confirms the transfer through the dialog, and the section follows", async ({ page }) => {
        await login(page, superAdmin);
        await openOrder(page, transfer);
        const action = payment(page).getByRole("button", { name: "Confirm transfer received" });
        if ((await action.count()) === 0) {
            test.skip(true, "this shop's transfer was confirmed by an earlier run");
        }
        await action.click();
        const dialog = page.getByRole("alertdialog");
        await expect(dialog).toBeVisible();
        await dialog.getByRole("button", { name: "Agree", exact: true }).click();
        await expect(payment(page)).toContainText("Transfer received");
        await expect(action).toHaveCount(0);
    });
});
