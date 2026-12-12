import { expect, test } from "../setup";
import { LoginPage } from "../pages/admin/auth/LoginPage";
import { TwoFactorPage } from "../pages/admin/auth/TwoFactorPage";
import { env } from "../utils/env";

test.describe("admin authentication", () => {
    for (const path of ["login", "forget-password", "reset-password/preview"]) {
        test(`should show the ${path} form without default branding`, async ({ page }) => {
            await page.goto(`admin/${path}`);

            const main = page.locator("#admin-main");
            await expect(main.locator("form button").last()).toBeVisible();
            await expect(main).not.toContainText(/Bagisto|Webkul|<a class=|powered-by-description/i);
            await expect(main.locator('img[src*="/assets/logo-"], img[src$="/images/logo.svg"]')).toHaveCount(0);
        });
    }

    test("should sign in with valid credentials and reach the dashboard", async ({
        page,
    }) => {
        const loginPage = new LoginPage(page);

        await loginPage.login(env.adminEmail, env.adminPassword);
    });

    test("should refuse a wrong password", async ({ page }) => {
        const loginPage = new LoginPage(page);

        await loginPage.attemptLogin(env.adminEmail, `${env.adminPassword}x`);

        await loginPage.expectLoginRefused(
            "Please check your credentials and try again.",
        );
        await loginPage.expectDashboardRequiresLogin();
    });

    test("should end the session on logout", async ({ page }) => {
        const loginPage = new LoginPage(page);

        await loginPage.login(env.adminEmail, env.adminPassword);
        await loginPage.logout();

        await loginPage.expectDashboardRequiresLogin();
    });
});

test.describe("admin two factor verification page", () => {
    test("should send an admin with two factor authentication off to the dashboard", async ({
        adminPage,
    }) => {
        const twoFactorPage = new TwoFactorPage(adminPage);

        await twoFactorPage.openVerificationPage();

        await twoFactorPage.expectSentToDashboard();
    });

    test("should send a signed out visitor to the login page", async ({ page }) => {
        const twoFactorPage = new TwoFactorPage(page);

        await twoFactorPage.openVerificationPage();

        await twoFactorPage.expectSentToLogin();
    });
});
