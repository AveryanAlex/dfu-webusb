import { test, expect } from "@playwright/test";

test("app boots and wasm initializes without errors", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (err) => errors.push(err.message));

  await page.goto("/");

  await expect(page.getByTestId("app-root")).toBeVisible();
  await expect(page.getByTestId("app-ready")).toBeAttached();
  await expect(page.getByTestId("connect-button")).toBeVisible();
  await expect(page.getByTestId("status")).toBeVisible();

  expect(errors).toEqual([]);
});

test("status shows a non-error message after init", async ({ page }) => {
  await page.goto("/");

  await expect(page.getByTestId("app-ready")).toBeAttached();

  const statusText = await page.getByTestId("status").textContent();
  expect(statusText).not.toContain("WASM init failed");
});
