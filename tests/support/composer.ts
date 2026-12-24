import { expect, type Page } from '@playwright/test';

/**
 * „Neue Session“: opens the fields below the agents (folder, environment,
 * options, „Starten“) when they are folded, and waits for the folder field.
 */
export async function openComposer(page: Page) {
  const toggle = page.locator('form.composer .composer-toggle');
  if ((await toggle.getAttribute('aria-expanded')) === 'false')
    await toggle.click();
  await expect(page.locator('form.composer .folder-input')).toBeVisible();
}
