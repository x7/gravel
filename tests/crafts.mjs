import { Server, Vec3, check, run, sleep, until } from './harness.mjs';

const server = new Server('crafts', 25651);
await server.start();
const alice = await server.bot('Alice');
const maps = [];
alice._client.on('map', packet => maps.push(packet));
await server.command('gamemode 0 Alice');
await server.command('tp Alice 0 4 0');
await server.command('setblock 2 4 0 crafting_table');

async function craft(items, places) {
    await server.command('clear Alice');
    for(const item of items) {
        await server.command(`give Alice ${item}`);
    }

    await until(() => alice.inventory.items().length === items.length, 'the ingredients');
    const table = await alice.openBlock(alice.blockAt(new Vec3(2, 4, 0)));
    for(const [slot, type] of places) {
        const from = table.slots.findIndex((item, idx) => idx > 9 && item?.type === type);
        await alice.clickWindow(from, 0, 0);
        await alice.clickWindow(slot, 1, 0);
        await alice.clickWindow(from, 0, 0);
    }

    await sleep(200);
    const made = await until(() => table.slots[0], 'a result', 3000);
    await alice.clickWindow(0, 0, 1);
    await sleep(200);
    alice.closeWindow(table);
    await sleep(100);

    return made;
}

const failed = await run('crafts', [
    ['leather armor takes a dye and a cauldron washes it off', async () => {
        const made = await craft(['299 1', '351 1 1'], [[1, 299], [2, 351]]);
        check(made.nbt.value.display.value.color.value === 0x993333, 'red leather');
        await server.command('setblock 0 4 2 cauldron 3');
        await alice.equip(alice.inventory.items().find(item => item.type === 299), 'hand');
        await alice.activateBlock(alice.blockAt(new Vec3(0, 4, 2)));
        await until(() => !alice.heldItem?.nbt?.value.display?.value.color, 'plain leather');
        check(alice.blockAt(new Vec3(0, 4, 2)).metadata === 2, 'water used');
    }],
    ['a star and paper make a rocket that flies and bursts', async () => {
        const star = await craft(['289 1', '351 1 1', '348 1'], [[1, 289], [2, 351], [3, 348]]);
        check(star.type === 402 && star.nbt.value.Explosion.value.Flicker.value === 1, 'a twinkling star');
        const tag = '{Explosion:{Type:1b,Colors:[I;255]}}';
        const rocket = await craft(['289 1', '339 1', `402 1 0 ${tag}`], [[1, 289], [2, 339], [3, 402]]);
        check(rocket.nbt.value.Fireworks.value.Explosions.value.value.length === 1, 'one explosion');
        let burst = false;
        alice._client.on('entity_status', packet => {
            burst ||= packet.entityStatus === 17;
        });
        await alice.equip(alice.inventory.items().find(item => item.type === 401), 'hand');
        await alice.activateBlock(alice.blockAt(new Vec3(1, 3, 1)), new Vec3(0, 1, 0));
        await until(() => burst, 'the burst', 5000);
    }],
    ['a banner takes a pattern and keeps it when placed', async () => {
        const made = await craft(['425 1 15', '397 1 4', '351 1 1'], [[1, 425], [2, 397], [3, 351]]);
        const pattern = made.nbt.value.BlockEntityTag.value.Patterns.value.value[0];
        check(pattern.Pattern.value === 'cre' && pattern.Color.value === 1, 'a red creeper');
        await alice.equip(alice.inventory.items().find(item => item.type === 425), 'hand');
        await alice.activateBlock(alice.blockAt(new Vec3(-2, 3, 0)), new Vec3(0, 1, 0));
        await until(() => alice.blockAt(new Vec3(-2, 4, 0)).type === 176, 'the banner');
        const line = await server.command('testforblock -2 4 0 standing_banner -1 {Patterns:[{Pattern:"cre"}]}', /block/);
        check(/Found/.test(line), line);
    }],
    ['a written book is copied and the first one stays', async () => {
        const made = await craft(['387 1 0 {title:"Rules",author:"Alice",pages:["one"]}', '386 1'], [[1, 387], [2, 386]]);
        check(made.nbt.value.generation.value === 1, 'marked as a copy');
        const line = await server.command('clear Alice written_book', /items/);
        check(/ 2 items/.test(line), line);
    }],
    ['a map draws the land and shows the player', async () => {
        await server.command('clear Alice');
        await server.command('give Alice 395 1');
        await until(() => alice.inventory.items().length === 1, 'the map');
        await alice.equip(alice.inventory.items()[0], 'hand');
        await alice.look(0, 1.2, true);
        maps.length = 0;
        alice.activateItem();
        await until(() => alice.heldItem?.type === 358, 'a drawn map');
        const drawn = await until(() => maps.find(map => map.data?.some(color => color >> 2 === 1)), 'grass on the map');
        check(drawn.scale === 0 && drawn.icons.length === 1, 'one arrow');
    }],
    ['bone meal grows a giant mushroom', async () => {
        await server.command('setblock 5 4 5 red_mushroom');
        for(let tries = 0; tries < 30; tries += 1) {
            await server.command('give Alice 351 1 15');
        }

        await server.command('tp Alice 4 4 3');
        await alice.equip(alice.inventory.items().find(item => item.type === 351), 'hand');
        await until(async () => {
            const block = alice.blockAt(new Vec3(5, 4, 5));
            if(block.type === 100) {
                return true;
            }

            await alice.activateBlock(block);
            await sleep(100);

            return false;
        }, 'the mushroom', 8000);
    }]
]);
alice.quit();
await sleep(200);
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
