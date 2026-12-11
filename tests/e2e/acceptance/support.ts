import fs from "node:fs";
import path from "node:path";
import { expect, type APIResponse, type Page } from "@playwright/test";

/** What `acceptance:seed` printed. */
export type Seed = {
    orders: { moneytransfer: number; cashondelivery: number };
    admins: Record<"clerk" | "catalog", { id: number; email: string; password: string }>;
};

export const appRoot = process.env.ACCEPTANCE_APP_ROOT ?? "";
export const prefix = `/${(process.env.ACCEPTANCE_PREFIX ?? "admin").replace(/^\/+|\/+$/g, "")}`;
export const shots = process.env.ACCEPTANCE_SHOTS ?? path.join(process.cwd(), "shots");
export const phase = process.env.ACCEPTANCE_PHASE ?? "fresh";
export const palette = process.env.ADMIN_THEME ?? "";

export const seed: Seed = JSON.parse(fs.readFileSync(process.env.ACCEPTANCE_SEED ?? "", "utf8"));

export const superAdmin = { email: "admin@example.com", password: "admin123" };

/** A panel URL under the shop's prefix. */
export function panel(path: string): string {
    return `${prefix}/${path.replace(/^\//, "")}`;
}

export async function login(page: Page, who: { email: string; password: string }): Promise<void> {
    await page.goto(panel("login"));
    await page.getByPlaceholder("Email").fill(who.email);
    await page.getByPlaceholder("Password").fill(who.password);
    await page.getByRole("button", { name: "Sign In" }).click();
    await expect(page).not.toHaveURL(/\/login(\?|$)/);
}

/** The Inertia page object the server rendered into the current document. */
export async function pageObject(page: Page): Promise<any> {
    return page.evaluate(() => JSON.parse(document.querySelector("script[data-page]")?.textContent ?? "null"));
}

/** A form POST with the session's CSRF token, as a hand-made request to a package route would be. */
export async function postAs(page: Page, url: string, data: Record<string, string> = {}): Promise<APIResponse> {
    const token = (await pageObject(page))?.props?.panel?.csrf_token ?? (await pageObject(page))?.props?.csrf_token;
    expect(token, "the page carries a CSRF token").toBeTruthy();
    return page.request.post(url, { form: { _token: token, ...data }, maxRedirects: 0 });
}

export function shot(name: string): string {
    fs.mkdirSync(shots, { recursive: true });
    return path.join(shots, `${phase}${palette ? `-${palette}` : ""}-${name}.png`);
}

export async function expectNoHorizontalScroll(page: Page): Promise<void> {
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow, "the page doesn't scroll sideways").toBeLessThanOrEqual(0);
}

/** The focus outline or ring of the focused element: something must show. */
export async function expectVisibleFocus(page: Page): Promise<void> {
    const style = await page.evaluate(() => {
        const element = document.activeElement as HTMLElement | null;
        if (!element || element === document.body) {
            return null;
        }
        const css = getComputedStyle(element);
        return { outline: css.outlineStyle, outlineWidth: css.outlineWidth, shadow: css.boxShadow };
    });
    expect(style, "an element has focus").not.toBeNull();
    const visible = (style!.outline !== "none" && style!.outlineWidth !== "0px") || (style!.shadow !== "none" && style!.shadow !== "");
    expect(visible, `the focused element shows its focus (${JSON.stringify(style)})`).toBe(true);
}
