import { test, expect } from "../setup";

test("edit, preview and withdraw a blog article", async ({
    adminPage,
    browser,
}) => {
    const page = adminPage;
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("console", (line) => {
        if (line.type() === "error") errors.push(line.location().url + " " + line.text());
    });
    const slug = "catalog-guide-" + Date.now();
    const title = "Catalog guide " + slug.slice("catalog-guide-".length);
    const guest = await browser.newContext({ baseURL: process.env.APP_URL });
    const shop = await guest.newPage();
    try {
        await page.goto("/admin/blog");
        await page
            .getByRole("button", { name: "Categories", exact: true })
            .click();
        for (const suffix of ["one", "two"]) {
            await page
                .getByLabel("Administrative name")
                .fill(slug + "-" + suffix);
            await page.getByLabel("Public name").fill(slug + "-" + suffix);
            await page
                .getByLabel("Slug", { exact: true })
                .fill(slug + "-" + suffix);
            await page.getByLabel("Ready", { exact: true }).check();
            await page.getByRole("button", { name: "Save category" }).click();
            await expect(
                page.getByRole("button", {
                    name: slug + "-" + suffix,
                    exact: true,
                }),
            ).toBeVisible();
        }
        await page.getByRole("button", { name: "New post" }).click();
        await page.getByLabel("Title", { exact: true }).fill(title);
        await page.getByLabel("Slug", { exact: true }).fill(slug);
        await page
            .getByRole("textbox", { name: "HTML" })
            .fill("<p>A seasonal guide.</p>");
        for (const suffix of ["one", "two"]) {
            await page.getByLabel(slug + "-" + suffix, { exact: true }).check();
        }
        await page
            .getByLabel("Primary category")
            .selectOption({ label: slug + "-one" });
        await page
            .locator('input[type="file"]')
            .setInputFiles(
                new URL("../../../shop/fixtures/image.png", import.meta.url)
                    .pathname,
            );
        await expect(page.getByLabel("Cover", { exact: true })).toHaveValue(
            /\.webp$/,
        );
        for (const id of ["1", "5"]) {
            await page.getByRole("button", { name: "Choose products" }).click();
            await page.getByPlaceholder("Search by name").fill(id);
            await page.getByPlaceholder("Search by name").press("Tab");
            await page
                .locator('label[for="searched-product' + id + '"]')
                .click();
            await page
                .getByText("Add Selected Product", { exact: true })
                .click();
        }
        await page
            .locator("li")
            .filter({ hasText: "wj-skyline-jeans" })
            .getByRole("button", { name: "↑" })
            .click();
        await expect(page.getByLabel("SKU", { exact: true })).toHaveValue(
            "wj-skyline-jeans\nws-blossom-skirt",
        );
        await page.getByRole("button", { name: "Visual editor" }).click();
        await expect(
            page.frameLocator(".tox-edit-area iframe").locator("body"),
        ).toContainText("A seasonal guide.");
        await page.getByRole("button", { name: "HTML", exact: true }).click();
        await expect(page.getByRole("textbox", { name: "HTML" })).toHaveValue(
            "<p>A seasonal guide.</p>",
        );
        await page
            .getByRole("button", { name: "Preview", exact: true })
            .click();
        await expect(
            page.frameLocator('iframe[title="Preview"]').locator("article"),
        ).toContainText(title);
        await page.screenshot({
            path: test.info().outputPath("blog-desktop.png"),
        });
        await page.getByRole("checkbox", { name: "Phone" }).check();
        await page.screenshot({
            path: test.info().outputPath("blog-phone-preview.png"),
        });
        await page.getByRole("button", { name: "Save language" }).click();
        await expect(page.getByText("Unsaved changes")).toHaveCount(0);
        const path = "/en/blog/posts/" + slug;
        expect((await shop.goto(path))?.status()).toBe(404);
        await page
            .locator("fieldset select")
            .filter({ has: page.locator('option[value="enabled"]') })
            .selectOption("enabled");
        await page.getByLabel("Translation ready").check();
        await page.getByLabel("News", { exact: true }).check();
        await page.getByRole("button", { name: "Save language" }).click();
        await expect(page.getByText("Unsaved changes")).toHaveCount(0);
        await shop.goto(path);
        await expect(shop.getByRole("heading", { name: title })).toBeVisible();
        const products = shop.locator("article li a");
        await expect(products).toHaveCount(2);
        await products.first().click();
        await expect(shop.getByRole("link", { name: title, exact: true })).toBeVisible();
        const feed = await shop.request.get("/en/blog/rss.xml");
        expect(feed.status()).toBe(200);
        expect(await feed.text()).toContain(slug);
        await shop.goto("/en/blog/news");
        await expect(shop.getByRole("link", { name: title })).toBeVisible();
        if (
            await page.getByRole("button", { name: "Copy translation" }).count()
        ) {
            page.once("dialog", (dialog) => dialog.accept("pl"));
            await page
                .getByRole("button", { name: "Copy translation" })
                .click();
            await expect(
                page.getByLabel("Translation ready"),
            ).not.toBeChecked();
            await page
                .getByLabel("Title", { exact: true })
                .fill("Poradnik katalogowy");
            await page.getByRole("button", { name: "Save language" }).click();
            await expect(page.getByText("Unsaved changes")).toHaveCount(0);
            expect((await shop.goto("/pl/blog/posts/" + slug))?.status()).toBe(
                404,
            );
            await page.getByLabel("Translation ready").check();
            await page.getByRole("button", { name: "Save language" }).click();
            await expect(page.getByText("Unsaved changes")).toHaveCount(0);
            await shop.goto("/pl/blog/posts/" + slug);
            await expect(
                shop.getByRole("heading", { name: "Poradnik katalogowy" }),
            ).toBeVisible();
            await page
                .getByRole("combobox", { name: "Language", exact: true })
                .selectOption("en");
        }
        await page.setViewportSize({ width: 390, height: 844 });
        await page.keyboard.press("Tab");
        await expect(page.locator(":focus")).toHaveCount(1);
        await page.screenshot({
            path: test.info().outputPath("blog-mobile-editor.png"),
        });
        await page.setViewportSize({ width: 1280, height: 800 });
        await page.getByLabel("Slug", { exact: true }).fill(slug + "-updated");
        await page.getByRole("button", { name: "Save language" }).click();
        await expect(page.getByText("Unsaved changes")).toHaveCount(0);
        expect(
            (await shop.request.get(path, { maxRedirects: 0 })).status(),
        ).toBe(301);
        await page
            .locator("fieldset select")
            .filter({ has: page.locator('option[value="enabled"]') })
            .selectOption("disabled");
        await page.getByRole("button", { name: "Save language" }).click();
        await expect(page.getByText("Unsaved changes")).toHaveCount(0);
        expect((await shop.goto(path + "-updated"))?.status()).toBe(404);
        expect(errors).toEqual([]);
    } finally {
        await guest.close();
    }
});
