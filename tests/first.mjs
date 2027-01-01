import { Server, check, run, sleep, until } from './harness.mjs';
import { isBeta, isEarly, isFifth, isFirst, isFourth, isSixth } from './old_client.mjs';
import { OldBot, at, hold, stack, stand } from './old_bot.mjs';

const version = process.argv[2] ?? '1.0';
const first = version !== '1.1';
const beta = isBeta(version);
const server = new Server(`first ${version}`, 25800 + ['1.1', '1.0', 'b1.8.1', 'b1.7.3', 'b1.6.6', 'b1.5_01', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.0.2'].indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'normal' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();

const FOUND = /Found|Successfully|is there/i;
const is = async (x, y, z, block, meta = -1) => {
    return FOUND.test(await server.command(`testforblock ${x} ${y} ${z} ${block} ${meta}`, /block|There is|Found|not/i));
};
const row = (count, line) => server.process.stdin.write(Array.from({ length: count }, (_, idx) => `${line(idx)}\n`).join(''));
const heard = (from, name, matches) => alice.log.slice(from).filter(([known, data]) => known === name && matches(data));

async function walk(x, z, blocks) {
    for(let step = 0; step <= blocks * 4; step++) {
        alice.move(x + step / 4, 4, z);
        await sleep(50);
    }
}

const scenarios = [
    ['walking tramples crops only in 1.0', async () => {
        row(40, idx => `setblock ${idx} 3 10 farmland 7`);
        await stand(server, alice, 0.5, 4, 10.5);
        const from = alice.log.length;
        await walk(0.5, 10.5, 39);
        const ruined = heard(from, 'block_change', data => data.location.z === 10 && data.type === 3).length;
        check(first ? ruined > 0 : ruined === 0, `${ruined} ruined`);
    }],
    ['redstone ore lights up underfoot', async () => {
        await server.command('setblock 3 3 14 redstone_ore');
        await server.command('setblock 4 3 14 redstone_ore');
        await stand(server, alice, 0.5, 4, 14.5);
        await alice.next('block_change', () => walk(0.5, 14.5, 6), data => data.location.z === 14 && data.type === 74);
    }],
    ['falling animals trample crops only after 1.0', async () => {
        await stand(server, alice, 0.5, 4, 17.5);
        await server.command('setblock 3 3 20 farmland 7');
        const falls = () => server.command('summon Chicken 3.5 6 20.5');
        if(first) {
            await falls();
            await sleep(400);
            return check(await is(3, 3, 20, 'farmland'), 'still farmland');
        }

        await server.command('summon Cow 3.5 9 20.5');
        await until(() => is(3, 3, 20, 'dirt'), 'dirt');
    }],
    ['gates ignore redstone only in 1.0', async () => {
        await server.command('setblock 5 4 24 fence_gate 0');
        await server.command('setblock 6 4 24 redstone_torch 5');
        await sleep(300);
        check(await is(5, 4, 24, 'fence_gate', first ? 0 : 4), 'gate');
    }],
    ['new powered rails wait for a change only in 1.0', async () => {
        await stand(server, alice, 2.5, 4, 28.5);
        await server.command('setblock 1 4 30 redstone_torch 5');
        await hold(server, alice, 'golden_rail 2', stack(27, 2));
        await alice.next('block_change', () => alice.use(2, 3, 30, 1, stack(27, 2)), data => at(data, 2, 4, 30));
        await sleep(200);
        check(await is(2, 4, 30, 'golden_rail', first ? 0 : 8), 'first rail');
        alice.use(2, 3, 31, 1, stack(27));
        await until(() => is(2, 4, 31, 'golden_rail', 8), 'second rail');
        check(await is(2, 4, 30, 'golden_rail', 8), 'rail after a change');
    }],
    ['sheep give more wool in 1.0', async () => {
        await stand(server, alice, 50.5, 4, 0.5);
        await hold(server, alice, 'shears', stack(359));
        const counts = [];
        for(let idx = 0; idx < 24; idx++) {
            const sheep = await alice.next('spawn_entity_living', () => server.command('summon Sheep 50.5 4 2.5'));
            const from = alice.log.length;
            alice.touch(sheep.entityId);
            await sleep(250);
            const wool = heard(from, 'spawn_item', ({ item }) => item.blockId === 35).length;
            counts.push(wool);
        }

        const [least, most] = first ? [2, 4] : [1, 3];
        check(Math.min(...counts) === least && Math.max(...counts) === most, counts.join(' '));
    }],
    ['golden apples heal for longer in 1.0', async () => {
        await stand(server, alice, 70.5, 4, 0.5);
        await hold(server, alice, 'golden_apple', stack(322));
        const { duration } = await alice.next('entity_effect', () => alice.use(-1, 255, -1, -1, stack(322)));
        check(duration === (first ? 600 : 100), `${duration} ticks`);
    }],
    ['burning arrows set mobs alight only after 1.0', async () => {
        const cow = await alice.next('spawn_entity_living', () => server.command('summon Cow 70.5 4 8.5'));
        const from = alice.log.length;
        await server.command('summon Arrow 70.5 4.7 5.5 {Fire:200s,Motion:[0.0,0.0,1.5]}');
        await sleep(600);
        const flags = heard(from, 'entity_metadata', data => data.entityId === cow.entityId);
        const hurt = heard(from, 'entity_status', data => data.entityId === cow.entityId).length > 0;
        const burns = flags.some(([, { metadata }]) => metadata.some(({ key, value }) => key === 0 && value & 1));
        check(hurt && burns !== first, `hurt ${hurt} burns ${burns}`);
    }],
    ['magma cubes keep their cream only in 1.0', async () => {
        await stand(server, alice, 90.5, 4, 0.5);
        await hold(server, alice, 'diamond_sword', stack(276));
        const from = alice.log.length;
        row(40, () => 'summon LavaSlime 90.5 4 2.5 {Size:1,Health:1s}');
        await sleep(400);
        const born = heard(from, 'spawn_entity_living', data => data.type === 62);
        for(const [, { entityId }] of born) {
            alice.touch(entityId, 1);
        }

        await until(() => heard(from, 'entity_status', data => data.entityStatus === 3).length > 30, 'deaths');
        await sleep(300);
        const cream = heard(from, 'spawn_item', ({ item }) => item.blockId === 378).length;
        check(first ? cream === 0 : cream > 0, `${cream} cream`);
        await server.command('difficulty peaceful');
    }],
    ['sheep eat grass only after 1.0', async () => {
        await stand(server, alice, 110.5, 4, 0.5);
        const from = alice.log.length;
        row(60, () => 'summon Sheep 110.5 4 6.5');
        await sleep(9000);
        const eaten = heard(from, 'block_change', data => data.type === 3 && data.location.x > 90).length;
        check(first ? eaten === 0 : eaten > 0, `${eaten} eaten`);
    }],
    ['every window opens with a short name', async () => {
        await stand(server, alice, 130.5, 4, 0.5);
        const wanted = { crafting_table: 'Crafting', furnace: 'Furnace', dispenser: 'Trap', chest: 'Chest' };
        const open = async (x, title) => {
            const { windowTitle } = await alice.next('open_window', () => alice.use(x, 4, 2, 1));
            check(windowTitle === title, `${windowTitle} instead of ${title}`);
            alice.close();
        };
        await server.command('clear Alice');
        for(const [block, title] of Object.entries(wanted).filter(([block]) => block !== 'dispenser' || !isFirst(version))) {
            await server.command(`setblock 130 4 2 ${block}`);
            await open(130, title);
        }

        await server.command('setblock 131 4 2 chest');
        await open(131, 'Large chest');
        const cart = await alice.next('spawn_entity', () => server.command('summon MinecartChest 133.5 4 1.5'));
        const { windowTitle } = await alice.next('open_window', () => alice.touch(cart.entityId));
        check(windowTitle === 'Minecart', windowTitle);
        alice.close();
    }],
    ['has nothing newer', async () => {
        const missing = first ? ['give Alice spawn_egg 1 92'] : [];
        for(const line of [...missing, 'give Alice redstone_lamp', 'give Alice fire_charge']) {
            await server.command(line, /no item|There is no|unknown/i);
        }
    }],
    ['a portal takes whoever touches it', async () => {
        await stand(server, alice, 150.5, 10, 4.5);
        row(4, idx => `setblock ${150 + idx} 5 0 obsidian\nsetblock ${150 + idx} 9 0 obsidian`);
        row(3, idx => `setblock 150 ${6 + idx} 0 obsidian\nsetblock 153 ${6 + idx} 0 obsidian`);
        await server.command('setblock 151 6 0 fire');
        await stand(server, alice, 151.5, 5.99999999, 0.5);
        const { dimension } = await alice.next('respawn', () => {});
        check(dimension === -1, `dimension ${dimension}`);
    }]
];

const NOT_IN_EARLY = /^(magma cubes|golden apples|gates)/;
const unsheared = scenarios.filter(([name]) => !isSixth(version) || !name.startsWith('sheep give')).filter(([name]) => !isFifth(version) || !name.startsWith('a portal takes'));
const known = unsheared.filter(([name]) => !isEarly(version) || !NOT_IN_EARLY.test(name)).filter(([name]) => !beta || !name.startsWith('magma cubes')).filter(([name]) => !isFourth(version) || !name.startsWith('new powered rails'));
const failed = await run(`first ${version}`, known);
alice.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
