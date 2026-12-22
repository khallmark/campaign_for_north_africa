import { expect, test } from '@playwright/test';

test('solo battle resumes orders without replacing the campaign board', async ({ page }) => {
  const base = process.env.CNA_PUBLIC_BASE || '/';
  const errors: string[] = [];
  page.on('pageerror', e => errors.push(e.message));
  page.on('response', r => {
    if (r.url().includes('/sprites/') && r.status() >= 400) errors.push(r.url());
  });
  await page.goto(base);
  await page.getByRole('link', { name: 'Play solo' }).click();
  await expect(page.locator('.battle-map .map-unit')).toHaveCount(7);
  await page.getByRole('button', { name: 'Move', exact: true }).click();
  await page.locator('[data-hex="7,5"]').click();
  await page.getByRole('button', { name: 'Assault', exact: true }).click();
  await page.locator('.targetable[data-unit="15pz"]').click();
  await page.getByRole('button', { name: 'Launch attack' }).click();
  const panzer = page.locator('.map-unit[data-unit="15pz"]');
  await expect(panzer).toHaveAttribute('aria-label', /strength 60%/);
  await page.getByRole('button', { name: 'End stage' }).click();
  // The Axis attacks back, taking 15 more damage from return fire.
  await expect(panzer).toHaveAttribute('aria-label', /strength 45%/);
  await page.reload();
  await expect(page.locator('.turn-date')).toContainText('Stage 2');
  await expect(page.locator('.hex-coordinate')).toHaveText('08:06');
  await expect(panzer).toHaveAttribute('aria-label', /strength 45%/);
  await page.getByRole('link', { name: 'Full board' }).click();
  await expect(page.locator('#board-roster')).toContainText('0 planning counters');
  expect(errors).toEqual([]);
});

test('solo defeat is final across reload and can be restarted', async ({ page }) => {
  await page.goto(`${process.env.CNA_PUBLIC_BASE || '/'}?solo`);
  const end = page.getByRole('button', { name: 'End stage', exact: true });
  await expect(end).toBeVisible();
  for (let i = 0; i < 12 && await end.isVisible(); i++) await end.click();
  const report = page.getByRole('dialog', { name: 'Operation result' });
  await expect(report).toContainText('The advance has ended');
  await page.reload();
  await expect(report).toContainText('The advance has ended');
  await page.getByRole('button', { name: 'Try a new operation' }).click();
  await page.reload();
  await expect(end).toBeVisible();
  await expect(page.locator('.turn-date')).toContainText('Stage 1');
});

test('one opening reserve enters on the eastern edge', async ({ page }) => {
  await page.goto(`${process.env.CNA_PUBLIC_BASE || '/'}?solo`);
  const reserves = page.locator('[data-action="reinforcements"]');
  await reserves.click();
  await page.locator('.sandbox-roles summary').click();
  await page.locator('[data-action="deploy-role"]').first().click();
  const entries = page.locator('[data-hex]');
  await expect(entries.first()).toBeVisible();
  expect(await entries.evaluateAll(nodes => nodes.every(n => Number(n.getAttribute('data-hex')!.split(',')[0]) >= 12))).toBe(true);
  await entries.first().click();
  await expect(reserves).toBeDisabled();
  await page.reload();
  await expect(page.locator('.battle-map .map-unit')).toHaveCount(8);
  await expect(reserves).toBeDisabled();
});

test('Commonwealth can take Tobruk without a reserve', async ({ page }) => {
  test.setTimeout(120_000);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto(`${process.env.CNA_PUBLIC_BASE || '/'}?solo`);
  const end = () => page.getByRole('button', { name: 'End stage', exact: true }).click();
  async function move(unit: string, hex: string) {
    await page.locator(`.roster-unit[data-unit="${unit}"]`).click();
    await page.getByRole('button', { name: 'Move', exact: true }).click();
    await page.locator(`[data-hex="${hex}"]`).click();
  }
  async function attack(unit: string, target: string) {
    await page.locator(`.roster-unit[data-unit="${unit}"]`).click();
    await page.getByRole('button', { name: 'Assault', exact: true }).click();
    await page.locator(`.targetable[data-unit="${target}"]`).click();
    await page.getByRole('button', { name: 'Launch attack' }).click();
  }
  await move('22inf', '7,5');
  await move('7arm', '7,6');
  await attack('7arm', '15pz');
  await move('4arm', '6,8');
  await end();
  await attack('4arm', '21pz');
  await attack('4arm', '21pz');
  await attack('22inf', '15pz');
  await move('22inf', '7,4');
  await attack('7arm', '15pz');
  await move('7arm', '5,4');
  await end();
  await move('7arm', '2,3');
  await move('4arm', '6,4');
  await move('22inf', '5,4');
  await end();
  await move('22inf', '4,3');
  await attack('22inf', 'garrison');
  await attack('7arm', 'garrison');
  await attack('7arm', 'garrison');
  await end();
  await attack('22inf', 'garrison');
  await attack('4arm', '21pz');
  await end();
  await attack('22inf', 'garrison');
  await end();
  await attack('22inf', 'garrison');
  await move('22inf', '3,3');
  const result = page.getByRole('dialog', { name: 'Operation result' });
  await expect(result).toContainText('Tobruk is secured');
  await page.reload();
  await expect(result).toContainText('Stages played: 7');
});
