import { expect, test, type Page } from '@playwright/test';

async function add(page: Page, identity: string) {
  await page.getByRole('button', { name: 'Reinforcements', exact: true }).click();
  await page.getByRole('searchbox', { name: 'Find an identity' }).fill(identity);
  await page.getByRole('button', { name: 'Add planning counter', exact: true }).click();
  await page.keyboard.press('Enter');
}

async function note(page: Page, value: string) {
  await page.getByLabel('Rulebook adjudication and costs').fill(value);
}

async function endPortion(page: Page) {
  await page.getByRole('button', { name: 'Complete player portion / advance stage', exact: true }).click();
  await note(page, 'Test players adjudicated applicable phases using the rulebook.');
  await page.getByRole('button', { name: 'Confirm player portion complete', exact: true }).click();
}

async function startGame(page: Page, firstPlayer = 'axis', finalStage = false) {
  const errors: string[] = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.goto('/');
  await page.getByRole('button', { name: 'Map detail scale', exact: true }).click();
  await add(page, 'unit-commonwealth-2nd-bays');
  await add(page, 'unit-italian-vii-m-tank-bn');
  if (finalStage) {
    await page.getByRole('button', { name: 'Open campaign calendar' }).click();
    await page.getByRole('button', { name: /Game-Turn 111:/ }).click();
    await page.getByRole('button', { name: 'Stage 3', exact: true }).click();
    await page.keyboard.press('Escape');
  }
  await page.getByRole('button', { name: 'Play / Save', exact: true }).click();
  await page.getByLabel('Operation / setup reference').fill('Browser integration fixture, not a historical setup');
  await page.getByLabel('First player (adjudicated initiative)').selectOption(firstPlayer);
  await page.getByLabel('Rules mode').selectOption({ label: 'Abstract logistics, detailed air (§47)' });
  await page.getByRole('button', { name: 'Start hot-seat game', exact: true }).click();
  return errors;
}

test('a plotted march and barrage replay through the combat segment', async ({ page }) => {
  await page.goto('/');
  await page.locator('[data-action=play]').click();
  await page.locator('[data-action=play-graziani]').click();
  const detail = page.locator('#board-detail');
  const attacker = page.locator('#board-roster [data-counter="39"]');
  const target = page.locator('#board-roster [data-counter="172"]');
  await attacker.click();
  await detail.getByText('Plot route').click();
  await page.locator('#route-cpa').fill('8');
  await page.locator('[data-action=route-step][data-hex=C4021]').click();
  await expect(page.locator('#route-observations')).toContainText('No unique terrain observation');
  await page.locator('#route-surface').selectOption('clear');
  await expect(page.locator('#order-preview')).toHaveText('1 hex · 2 CP');
  await expect(page.locator('[data-action=route-step][data-hex=C3922]')).toBeDisabled();
  await page.locator('[data-action=play-march]').click();
  await expect(detail).toContainText('C4021');
  await detail.getByText('Barrage', { exact: true }).click();
  await page.locator('#salvo-toe').fill('4');
  await page.locator('#salvo-attack').fill('18x10');
  await page.locator('[data-action=play-barrage]').click();
  await expect(page.locator('#board-message')).toContainText('Roll 13. Lost 0 TOE; 4 remaining. Pinned.');
  await page.reload();
  await attacker.click();
  await expect(detail).toContainText('2 CP marched');
  await target.click();
  await expect(detail).toContainText('4 TOE left · Pinned');
  await detail.getByText('End combat segment').click();
  await expect(detail).not.toContainText('Pinned');
  await expect(detail).toContainText('4 TOE left');
});

test('a Bardia departure spends shared fuel without a unit ledger', async ({ page }) => {
  await page.goto('/');
  const play = page.getByRole('button', { name: 'Play / Save', exact: true });
  await play.click();
  await page.getByRole('button', { name: /Graziani/ }).click();
  await page.locator('#board-roster [data-counter]').filter({ hasText: 'C4321' }).first().click();
  await page.getByRole('button', { name: 'Move', exact: true }).click();
  await page.getByLabel('Destination hex').fill('C4221');
  await page.getByLabel(/Draw from Bardia dump/).check();
  await page.getByLabel('Movement CP').fill('12');
  await page.getByLabel('Moving TOE').fill('1');
  await page.getByLabel('Fuel rate per TOE').fill('4');
  await note(page, 'Departure from Bardia');
  await page.getByRole('button', { name: 'Record order', exact: true }).click();
  await expect(page.locator('#board-detail')).toContainText('C4221');
  await page.reload();
  await play.click();
  await page.getByText('Fixed fuel dumps', { exact: true }).click();
  await expect(page.getByText('Axis · Bardia C4321 · 988 fuel', { exact: true })).toBeVisible();
});

test('Italian Campaign applies the previewed segment cost once across reload', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Play / Save', exact: true }).click();
  await page.getByRole('button', { name: /The Italian Campaign/ }).click();
  await expect(page.locator('.calendar-chip')).toContainText('1 of 20');
  const unit = page.locator('#board-roster [data-counter="1"]');
  await unit.click();
  await page.getByRole('button', { name: 'Supply ledger', exact: true }).click();
  for (const label of ['Fuel', 'Ammunition', 'Stores', 'Water']) {
    await page.getByLabel(`${label} points`, { exact: true }).fill(label === 'Fuel' ? '13' : '0');
  }
  await note(page, 'Accessible stock');
  const record = page.getByRole('button', { name: 'Record order', exact: true });
  await record.click();
  await page.getByRole('button', { name: 'Move', exact: true }).click();
  await page.getByLabel('Destination hex').fill('A4131');
  await page.getByLabel('Movement CP').fill('5');
  await page.getByLabel('Moving TOE').fill('3/2');
  await page.getByLabel('Fuel rate per TOE').fill('4');
  await expect(page.locator('#drive-preview')).toHaveText('Fuel required: 6');
  await page.getByLabel('Movement CP').fill('11/2');
  await expect(page.locator('#drive-preview')).toHaveText('Fuel required: 12');
  await note(page, 'One segment');
  await record.click();
  await expect(page.locator('#board-detail')).toContainText('Fuel 1 ·');
  await page.reload();
  await unit.click();
  await expect(page.locator('#board-detail')).toContainText('A4131');
  await expect(page.locator('#board-detail')).toContainText('Fuel 1 ·');
});

test('Italian scenarios deploy fixed forces and score only after the last portion', async ({ page }) => {
  await page.goto('/');
  const play = page.getByRole('button', { name: 'Play / Save', exact: true });
  await play.click();
  await page.getByRole('button', { name: /Graziani/ }).click();
  await expect(page.locator('#board-roster [data-counter]')).toHaveCount(206);
  await expect(page.locator('.calendar-chip')).toContainText('1 of 6');
  await expect(page.locator('#board-detail')).toContainText('Weather');
  await expect(page.locator('.counter-marker[data-counter="1"]')).toHaveText('×14');
  const layers = await page.locator('.research-viewport').evaluate(view =>
    [...view.children].map(el => [el.id, Number(getComputedStyle(el).zIndex) || 0] as const));
  const [counters, terrain] = [layers.find(([id]) => id === 'board-counters')![1], Math.max(...layers.filter(([id]) => id !== 'board-counters').map(([, z]) => z))];
  expect(counters).toBeGreaterThan(terrain);
  await play.click();
  await page.getByText('Save / replace this game', { exact: true }).click();
  const json = page.getByLabel('Session JSON');
  const save = JSON.parse(await json.inputValue());
  expect(new Set(save.setup.pieces.map(p => p.identity)).size).toBe(206);
  expect(save.setup.pieces.filter(p => p.side === 'commonwealth')).toHaveLength(38);
  for (let i = 1; i <= 18; i++) {
    save.orders.push({ kind: 'end_turn', note: 'First portion' });
    if (i === 18) break;
    save.orders.push({ kind: 'end_turn', note: 'Second portion' }, { kind: 'begin_stage', first: 'axis', note: 'Initiative declared' });
  }
  await json.fill(JSON.stringify(save));
  await page.getByRole('button', { name: 'Replace with imported game' }).click();
  await expect(page.locator('.calendar-chip')).toContainText('Commonwealth to act');
  await endPortion(page);
  await page.getByRole('button', { name: 'Complete player portion / advance stage' }).click();
  await page.getByLabel('Tobruk', { exact: true }).selectOption('commonwealth');
  await note(page, 'Confirmed convoy to Cairo');
  await page.getByRole('button', { name: 'Record final result' }).click();
  await page.reload();
  await expect(page.locator('.calendar-chip')).toContainText('Commonwealth strategic victory');
});

async function assaultSetup(page: Page, mixed = false) {
  const errors: string[] = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.goto('/');
  await page.locator('[data-action=play]').click();
  await page.getByText('Import a saved game', { exact: true }).click();
  const identities = ['unit-commonwealth-1-2-gurkha-rifles', 'unit-italian-114th-infantry-bn'];
  if (mixed) identities.push('unit-commonwealth-2nd-bays', 'unit-italian-vii-m-tank-bn');
  const pieces = identities.map((identity, i) => ({
    identity, id: i + 1, side: i % 2 ? 'axis' : 'commonwealth', hex: i % 2 ? 'D1026' : 'D1027',
    supplies: null, dug_in: false, eliminated: false,
  }));
  await page.getByLabel('Session JSON').fill(JSON.stringify({
    schema: 1, orders: [], setup: { name: 'Adjacent stacks', first: 'axis', seed: 2026, pieces,
      mode: 'abstract47', calendar: { game_turn: 1, operations_stage: 1 } },
  }));
  await page.getByRole('button', { name: 'Import game', exact: true }).click();
  await page.locator('#board-roster [data-counter="2"]').click();
  await page.locator('[data-action=assault]').click();
  return errors;
}

test('mixed stacks resolve once, respect casualty priority and retreat at separate costs', async ({ page }) => {
  const errors = await assaultSetup(page, true);
  await expect(page.locator('#assault-target option')).toHaveCount(1);
  await page.locator('#assault-a-4-include').check();
  for (const [side, id] of [['a', 4], ['d', 3]]) {
    await page.locator(`#assault-${side}-toe`).fill('4');
    await page.locator(`#assault-${side}-rating`).fill('4');
    await expect(page.locator(`#assault-${side}-${id}-kind`)).toHaveValue('tank');
    await page.locator(`#assault-${side}-${id}-toe`).fill('6');
    await page.locator(`#assault-${side}-${id}-rating`).fill('7');
  }
  await page.locator('#assault-defenders-first').selectOption('tank');
  await page.locator('#assault-shift').fill('3');
  await expect(page.locator('#assault-preview')).toContainText('Attack 58 raw → 5 actual (2 unsupported tank TOE) · Defense 58 raw → 5 actual');
  await page.locator('[data-action=play-assault]').click();
  await expect(page.locator('#board-dialog')).toContainText('#2 lost 2 TOE; 2 left');
  await page.reload();
  await page.locator('#board-detail [data-action=retreat]').click();
  await page.locator('[data-action=withdraw-step][data-hex=D1028]').click();
  await expect(page.locator('#withdraw-preview')).toContainText('#3 lost 2 TOE; 4 left');
  await page.locator('[data-action=play-retreat]').click();
  await page.reload();
  for (const [id, cp] of [[1, '3/2'], [3, '2']]) {
    await page.locator(`#board-roster [data-counter="${id}"]`).click();
    await expect(page.locator('#board-detail')).toContainText('D1028');
    await expect(page.locator('#board-detail')).toContainText(`4 TOE left · ${cp} CP retreated`);
  }
  expect(errors).toEqual([]);
});

test('close assault resumes the defender decision and prices a tracked retreat', async ({ page }) => {
  const errors = await assaultSetup(page);
  for (const side of ['a', 'd']) {
    await page.locator(`#assault-${side}-toe`).fill('10');
    await page.locator(`#assault-${side}-rating`).fill('4');
  }
  await page.locator('#assault-shift').fill('3');
  await page.locator('[data-action=play-assault]').click();
  await expect(page.locator('#withdraw-preview')).toContainText('lost 3 TOE (30%)');
  await page.reload();
  await page.locator('#board-detail [data-action=retreat]').click();
  await page.locator('#withdraw-city').check();
  await expect(page.locator('#withdraw-preview')).toContainText('lost 2 TOE (20%)');
  await page.locator('[data-action=withdraw-step][data-hex=D1028]').click();
  await expect(page.locator('#withdraw-city')).not.toBeChecked();
  await expect(page.locator('#withdraw-preview')).toContainText('D1027 → D1028, 3/2 CP');
  await page.locator('[data-action=play-retreat]').click();
  await page.reload();
  await page.locator('#board-roster [data-counter="1"]').click();
  await expect(page.locator('#board-detail')).toContainText('8 TOE left · 3/2 CP retreated');
  expect(errors).toEqual([]);
});

test('anti-armor fire applies both volleys even when the first destroys the defender', async ({ page }) => {
  await startGame(page);
  await page.locator('[data-action=play]').click();
  await page.getByText('Save / replace this game', { exact: true }).click();
  const json = page.getByLabel('Session JSON');
  const save = JSON.parse(await json.inputValue());
  save.setup.pieces[0].hex = 'C4021';
  save.setup.pieces[1].hex = 'C4020';
  await json.fill(JSON.stringify(save));
  await page.getByRole('button', { name: 'Replace with imported game' }).click();
  await page.locator('#board-roster [data-counter="2"]').click();
  await page.locator('[data-action=armor]').click();
  for (const side of ['a', 'd']) {
    await page.locator(`#armor-${side}-toe`).fill('10');
    await page.locator(`#armor-${side}-rating`).fill('16');
    await page.locator(`#armor-${side}-protection`).fill('2');
  }
  await page.locator('[data-action=play-armor]').click();
  await expect(page.locator('#board-message')).toContainText('#1 lost 10 TOE; 0 left. #2 lost 10 TOE; 0 left.');
  await page.reload();
  await expect(page.locator('#board-roster [data-counter]').filter({ hasText: /eliminated/i })).toHaveCount(2);
});

test('combat uses one target total and replays strength with the setup mode', async ({ page }) => {
  const errors = await startGame(page, 'commonwealth');
  await page.locator('#board-roster [data-counter="1"]').click();
  await page.getByRole('button', { name: 'Combat result', exact: true }).click();
  const fire = page.getByLabel('Combat strength');
  const attack = page.getByLabel('Attack rating');
  const output = page.locator('#strength-total');
  await fire.selectOption('assault');
  await attack.fill('9x1');
  await page.getByLabel('Defense rating').fill('4*2');
  await expect(output).toContainText('9 raw → 9 actual · Defense 8 raw → 8 actual');
  await fire.selectOption('barrage');
  await expect(page.getByLabel('Defense rating')).toBeHidden();
  await attack.fill('9×3 +');
  await note(page, 'Barrage against one target');
  const record = page.getByRole('button', { name: 'Record order' });
  await record.click();
  await expect(page.getByRole('alert')).toContainText('Use whole rating');
  await attack.fill('9×3 + 18x3 + 9*3');
  await expect(output).toHaveText('Barrage · 108 raw → 11 actual');
  await record.click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.reload();
  await page.getByRole('button', { name: 'Play / Save', exact: true }).click();
  await expect(page.locator('.play-log')).toContainText('Barrage · 108 raw → 11 actual');
  await expect(page.locator('.play-panel .play-summary').first()).toContainText('Abstract logistics, detailed air (§47)');
  await expect(page.getByLabel('Rules mode')).toHaveCount(0);
  expect(errors).toEqual([]);
});

test('campaign ends by points after both final portions, including half points', async ({ page }) => {
  const errors = await startGame(page, 'axis', true);
  await endPortion(page);
  await endPortion(page);
  const play = page.getByRole('button', { name: 'Play / Save', exact: true });
  await play.click();
  await page.getByRole('button', { name: 'Score campaign' }).click();
  await page.getByLabel('Tobruk', { exact: true }).selectOption('axis');
  await page.getByLabel('Benghazi', { exact: true }).selectOption('commonwealth');
  await page.getByLabel('Weeks absent per unit', { exact: false }).fill('3, 7');
  await page.getByLabel('Returning units').fill('3');
  await note(page, 'Both players checked eligibility, routes and stocks.');
  const record = page.getByRole('button', { name: 'Record final score' });
  await record.click();
  await expect(page.getByRole('alert')).toContainText('withdrawal ledger');
  await page.getByLabel('Returning units').fill('1');
  await record.click();
  await expect(page.locator('.calendar-chip')).toContainText('Axis decisive victory');
  await page.reload();
  await play.click();
  await expect(page.locator('.play-log')).toContainText('Axis 200 VP · Commonwealth 102.5 VP');
  await expect(page.getByRole('button', { name: 'Concede game' })).toHaveCount(0);
  expect(errors).toEqual([]);
});

// Each independent flow creates its game through the real UI. Keeping orders,
// turn/save progression and game completion separate avoids sharing one 30s
// deadline across all three flows, without retries or a longer timeout.
test('hot-seat setup enforces ownership and records exact supplies, moves and construction', async ({ page }) => {
  const errors = await startGame(page);
  await expect(page.locator('.calendar-chip')).toContainText('Axis to act');
  await page.locator('#board-roster [data-counter="1"]').click();
  await expect(page.locator('#board-detail')).toContainText('Only the active player');
  await page.locator('#board-roster [data-counter="2"]').click();
  await page.getByRole('button', { name: 'Supply ledger', exact: true }).click();
  await page.getByLabel('Fuel points', { exact: true }).fill('7/2');
  await page.getByLabel('Ammunition points', { exact: true }).fill('3');
  await page.getByLabel('Stores points', { exact: true }).fill('1');
  await page.getByLabel('Water points', { exact: true }).fill('5');
  await note(page, 'Test ledger, player-entered balances');
  await page.getByRole('button', { name: 'Record order', exact: true }).click();
  await expect(page.locator('#board-detail')).toContainText('Fuel 7/2');
  await page.getByRole('button', { name: 'Move', exact: true }).click();
  await page.getByLabel('Destination hex').fill('C4021');
  await page.getByLabel('Adjudicated fuel cost (optional)').fill('4');
  await note(page, 'Adjudicated route and cost for integration test');
  await page.getByRole('button', { name: 'Record order', exact: true }).click();
  await expect(page.getByRole('alert')).toHaveText('Insufficient fuel for this adjudicated move.');
  await page.getByLabel('Adjudicated fuel cost (optional)').fill('2/3');
  await page.getByRole('button', { name: 'Record order', exact: true }).click();
  await expect(page.locator('#board-detail')).toContainText('C4021');
  await expect(page.locator('#board-detail')).toContainText('Fuel 17/6');
  await page.getByRole('button', { name: 'Construction', exact: true }).click();
  await note(page, 'Construction completion adjudicated');
  await page.getByRole('button', { name: 'Record order', exact: true }).click();
  await expect(page.locator('#board-detail')).toContainText('Construction recorded');
  await page.reload();
  await page.locator('#board-roster [data-counter="2"]').click();
  await expect(page.locator('#board-detail')).toContainText('C4021');
  await expect(page.locator('#board-detail')).toContainText('Fuel 17/6');
  await expect(page.locator('#board-detail')).toContainText('Construction recorded');
  expect(errors).toEqual([]);
});

test('hot-seat opposing turns, initiative and dice survive resume and validated import', async ({ page }) => {
  const errors = await startGame(page);
  await page.getByRole('button', { name: 'Play / Save', exact: true }).click();
  await page.getByRole('button', { name: 'Roll D6', exact: true }).click();
  await expect(page.locator('#board-message')).toContainText('D6 =');
  const die = await page.locator('#board-message').innerText();
  await endPortion(page);
  await expect(page.locator('.calendar-chip')).toContainText('Commonwealth to act');
  await endPortion(page);
  await expect(page.locator('.calendar-chip')).toContainText('Stage complete');
  await page.getByRole('button', { name: 'Complete player portion / advance stage', exact: true }).click();
  await page.getByLabel('First player (adjudicated initiative)').selectOption('commonwealth');
  await note(page, 'Initiative and preliminary phases adjudicated');
  await page.getByRole('button', { name: 'Begin next stage', exact: true }).click();
  await expect(page.locator('.calendar-chip')).toContainText('Stage 2 of 3');
  await page.reload();
  await expect(page.locator('.calendar-chip')).toContainText('Commonwealth to act');
  await page.getByRole('button', { name: 'Play / Save', exact: true }).click();
  await expect(page.locator('.play-log')).toContainText(die);
  await page.getByText('Save / replace this game', { exact: true }).click();
  const save = await page.getByLabel('Session JSON').inputValue();
  await page.getByLabel('Session JSON').fill('{"schema":999}');
  await page.getByRole('button', { name: 'Replace with imported game', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('Invalid rulebook session save');
  await page.getByLabel('Session JSON').fill(save);
  await page.getByRole('button', { name: 'Replace with imported game', exact: true }).click();
  await expect(page.locator('.calendar-chip')).toContainText('Commonwealth to act');
  await expect(page.locator('.calendar-chip')).toContainText('Stage 2 of 3');
  await page.getByRole('button', { name: 'Play / Save', exact: true }).click();
  await expect(page.locator('.play-log')).toContainText(die);
  expect(errors).toEqual([]);
});

test('hot-seat elimination and concession persist on the real board', async ({ page }) => {
  const errors = await startGame(page, 'commonwealth');
  await expect(page.locator('.calendar-chip')).toContainText('Commonwealth to act');
  await page.locator('#board-roster [data-counter="1"]').click();
  await page.getByRole('button', { name: 'Combat result', exact: true }).click();
  await page.getByLabel('Defender eliminated', { exact: true }).check();
  await note(page, 'Whole-counter elimination adjudicated from rulebook');
  await page.getByRole('button', { name: 'Record order', exact: true }).click();
  await expect(page.locator('#board-roster [data-counter="2"]')).toContainText('Eliminated');
  await expect(page.locator('.counter-marker[data-counter="2"]')).toHaveCount(0);
  await endPortion(page);
  await page.getByRole('button', { name: 'Play / Save', exact: true }).click();
  await page.getByRole('button', { name: 'Concede game', exact: true }).click();
  await page.getByRole('button', { name: 'Confirm concession', exact: true }).click();
  await expect(page.locator('.calendar-chip')).toContainText('Commonwealth wins by concession');
  await page.reload();
  await expect(page.locator('.calendar-chip')).toContainText('Commonwealth wins by concession');
  expect(errors).toEqual([]);
});
