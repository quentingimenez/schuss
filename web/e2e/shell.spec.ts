import AxeBuilder from '@axe-core/playwright';

import { STORAGE_KEY, type Appearance } from '../src/lib/theme';
import { TEXTS, colour, expect, test } from './fixtures';

for (const scheme of ['light', 'dark'] as const) {
  test(`the shell shows its texts in Givre ${scheme} when the device is ${scheme}`, async ({
    page,
  }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto('/');
    await expect(page).toHaveTitle(TEXTS['app.name'] ?? '');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(TEXTS['app.name'] ?? '');
    await expect(page.getByRole('status')).toHaveText(TEXTS['map.loading'] ?? '');
    const givre: Appearance = { theme: 'givre', scheme };
    await expect(page.getByRole('main')).toHaveCSS('background-color', colour(givre, 'bg'));
    await expect(page.getByRole('main')).toHaveCSS('color', colour(givre, 'text'));
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  });

  test(`a stored Poudreuse gives its ${scheme} palette`, async ({ page }) => {
    await page.addInitScript(
      ({ key, value }) => {
        localStorage.setItem(key, value);
      },
      { key: STORAGE_KEY, value: JSON.stringify({ theme: 'poudreuse' }) },
    );
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto('/');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'poudreuse');
    const poudreuse: Appearance = { theme: 'poudreuse', scheme };
    await expect(page.getByRole('main')).toHaveCSS('background-color', colour(poudreuse, 'bg'));
    await expect(page.getByRole('main')).toHaveCSS('color', colour(poudreuse, 'text'));
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  });
}

test('the shell follows the device when its scheme changes', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/');
  const main = page.getByRole('main');
  await expect(main).toHaveCSS('color', colour({ theme: 'givre', scheme: 'light' }, 'text'));
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect(main).toHaveCSS('color', colour({ theme: 'givre', scheme: 'dark' }, 'text'));
});
