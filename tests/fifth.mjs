import { Server, check, run, sleep, until } from './harness.mjs';
import { isFifth } from './old_client.mjs';
import { OldBot, at, hold, stack, stand } from './old_bot.mjs';

const version = process.argv[2] ?? 'b1.5_01';
const fifth = isFifth(version);
const server = new Server(`fifth ${version}`, 25810 + Number(fifth), {
    top: { version, gamemode: 'survival', difficulty: 'peaceful' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

const DIAMONDS = '{Items:[{Slot:0b,id:"minecraft:diamond",Count:5b}]}';
const seen = (from, name, matches) => alice.log.slice(from).filter(([known, data]) => known === name && matches(data));
const dropped = (from, id) => seen(from, 'spawn_item', ({ item }) => item.blockId === id).length;
const is = async (x, y, z, block, meta = -1) => {
    return /Found|Successfully|is there/i.test(await server.command(`testforblock ${x} ${y} ${z} ${block} ${meta}`, /block|There is|Found|not/i));
};
const put = async (...blocks) => {
    blocks.forEach(block => server.process.stdin.write(`setblock ${block}\n`));
    await sleep(300);
};
const box = (x, z) => [0, 1, 2, 3].flatMap(idx => [
    `${x + [1, -1, 0, 0][idx]} 4 ${z + [0, 0, 1, -1][idx]} stone`,
    `${x + [1, -1, 0, 0][idx]} 5 ${z + [0, 0, 1, -1][idx]} stone`
]);

async function open(x, y, z) {
    await alice.next('open_window', () => alice.use(x, y, z, 1));
    await sleep(150);
}

async function shift(slot, item) {
    await alice.click(slot, item, 0, 1);
    await sleep(150);
}

async function digBy(wait, x, y, z) {
    const from = alice.log.length;
    alice.dig(0, x, y, z);
    await sleep(wait);
    alice.dig(2, x, y, z);
    await sleep(400);

    return from;
}

const scenarios = [
    ['broken machines keep what is inside', async () => {
        await stand(server, alice, 0.5, 4, 0.5);
        const kinds = [['dispenser', false], ['furnace', false], ['chest', true]];
        for(const [idx, [block, always]] of kinds.entries()) {
            const from = alice.log.length;
            await put(`${idx * 2} 4 5 ${block} 2 replace ${DIAMONDS}`);
            await put(`${idx * 2} 4 5 air 0 destroy`);
            check(dropped(from, 264) > 0 === (always || !fifth), block);
        }
    }],
    ['arrows go back to whoever shot them', async () => {
        await stand(server, alice, 20.5, 4, 0.5);
        await server.command('give Alice bow');
        await hold(server, alice, 'bow', stack(261));
        await server.command('give Alice arrow 1');
        await sleep(200);
        const look = { x: 20.5, stance: 4, y: 5.62, z: 0.5, yaw: 0, pitch: 90, onGround: true };
        alice.client.write('position_look', look);
        alice.use(-1, 255, -1, -1, stack(261));
        await sleep(100);
        await stand(server, alice, 24.5, 4, 0.5);
        await sleep(700);
        const from = bob.log.length;
        await stand(server, bob, 20.5, 4, 0.5);
        await sleep(800);
        const took = bob.log.slice(from).some(([name, data]) => name === 'collect' && data.collectorEntityId === bob.id);
        check(took === !fifth, `bob took it: ${took}`);
        await stand(server, bob, 20.5, 4, 30.5);
        if(fifth) {
            await alice.next('collect', () => stand(server, alice, 20.5, 4, 0.5), data => data.collectorEntityId === alice.id);
        }
    }],
    ['only chests take shift clicks', async () => {
        await stand(server, alice, 40.5, 4, 0.5);
        await hold(server, alice, 'stone', stack(1));
        alice.window = 0;
        await shift(36, fifth ? undefined : stack(1));
        check(await alice.click([9, 36][Number(fifth)], stack(1)), 'own bag');
        alice.close();
        await put(`40 4 2 chest 2 replace ${DIAMONDS}`, `42 4 2 furnace 2 replace ${DIAMONDS}`);
        await server.command('clear Alice');
        await open(40, 4, 2);
        await shift(0, stack(264, 5));
        check(await alice.click([62, 27][Number(fifth)], stack(264, 5)), 'chest');
        alice.close();
        await open(42, 4, 2);
        await shift(0, fifth ? undefined : stack(264, 5));
        check(!fifth || await alice.click(0, stack(264, 5)), 'furnace');
        alice.close();
    }],
    ['mushrooms bear a torch next to them', async () => {
        await put(...box(60, 3), '60 6 3 stone', '61 4 3 torch 5', '62 4 3 stone', '61 5 3 stone', '61 4 4 stone', '61 4 2 stone', '60 4 3 brown_mushroom');
        await sleep(300);
        await put('60 5 3 glass');
        await sleep(300);
        check(await is(60, 4, 3, 'brown_mushroom') === fifth, 'mushroom');
    }],
    ['solid blocks reach the top', async () => {
        await put('80 126 2 stone', '82 126 2 stone', '80 124 0 stone');
        await stand(server, alice, 80.5, 125, 0.5);
        await hold(server, alice, 'stone', stack(1));
        alice.use(80, 126, 2, 1, stack(1));
        await sleep(300);
        check(await is(80, 127, 2, 'stone') === fifth, 'stone');
        await hold(server, alice, 'torch', stack(50));
        alice.use(82, 126, 2, 1, stack(50));
        await sleep(300);
        check(await is(82, 127, 2, 'torch'), 'torch');
    }],
    ['hoes find seeds', async () => {
        await stand(server, alice, 100.5, 4, 0.5);
        await hold(server, alice, 'diamond_hoe', stack(293));
        const from = alice.log.length;
        for(let idx = 0; idx < 90; idx++) {
            server.process.stdin.write('setblock 102 3 2 dirt\nsetblock 102 3 2 grass\n');
            await sleep(60);
            alice.use(102, 3, 2, 1, stack(293));
            await sleep(40);
        }

        const seeds = dropped(from, 295);
        check(fifth ? seeds > 1 && seeds < 30 : seeds === 0, `${seeds} seeds`);
    }],
    ['levers point one way', async () => {
        await stand(server, alice, 120.5, 4, 0.5);
        await put('120 4 2 stone', '122 5 2 stone', '121 4 1 leaves', '124 4 2 stone', '125 4 2 redstone_wire', '128 4 2 stone', '129 4 2 redstone_wire');
        await hold(server, alice, 'lever', stack(69));
        alice.use(120, 4, 2, 1, stack(69));
        await sleep(300);
        check(!fifth || await is(120, 5, 2, 'lever', 6) || await is(120, 5, 2, 'lever', 5), 'on the floor');
        await hold(server, alice, 'lever', stack(69));
        alice.use(122, 5, 2, 0, stack(69));
        await sleep(300);
        check(await is(122, 4, 2, 'lever') === fifth, 'from below');
        await put('124 5 2 lever 14', '128 5 2 lever 13');
        check(await is(125, 4, 2, 'redstone_wire', 15) === !fifth, 'lying across');
        check(await is(129, 4, 2, 'redstone_wire', 15), 'lying along');
    }],
    ['leaves and tnt hold torches', async () => {
        await stand(server, alice, 140.5, 4, 0.5);
        await put('140 4 2 leaves 4', '142 4 2 tnt');
        for(const x of [140, 142]) {
            await hold(server, alice, 'torch', stack(50));
            alice.use(x, 4, 2, 1, stack(50));
            await sleep(300);
            check(await is(x, 5, 2, 'torch') === fifth, `at ${x}`);
        }

        await put('142 5 2 air', '142 4 2 air');
    }],
    ['a jukebox remembers by its data', async () => {
        await stand(server, alice, 160.5, 4, 0.5);
        await put('160 4 2 jukebox');
        await hold(server, alice, 'record_cat', stack(2257));
        alice.use(160, 4, 2, 1, stack(2257));
        await sleep(300);
        check(await is(160, 4, 2, 'jukebox', [1, 2][Number(fifth)]), 'data');
        const from = alice.log.length;
        alice.use(160, 4, 2, 1);
        await sleep(300);
        check(dropped(from, 2257) === 1 && await is(160, 4, 2, 'jukebox', 0), 'taken out');
    }],
    ['fences do not feed a fire, and fire ages fast', async () => {
        await put('180 3 2 stone', '181 4 2 fence', '180 4 2 fire 5', '190 3 2 netherrack', '190 4 2 fire');
        await sleep(1900);
        const old = await is(190, 4, 2, 'fire', 3) || await is(190, 4, 2, 'fire', 4) || await is(190, 4, 2, 'fire', 5);
        check(old === fifth, 'age');
        check(await is(180, 4, 2, 'fire') === !fifth, 'fence');
        await put('180 4 2 air', '190 4 2 air', '181 4 2 air');
    }],
    ['a web does not choke', async () => {
        await stand(server, alice, 200.5, 4, 0.5);
        await server.command('difficulty normal');
        const from = alice.log.length;
        await put('200 5 0 web');
        await sleep(1600);
        check(seen(from, 'update_health', ({ health }) => health < 20).length > 0 === !fifth, 'choking');
        await put('200 5 0 air');
        await server.command('difficulty peaceful');
    }],
    ['glowstone and wooden plates trade places', async () => {
        await stand(server, alice, 220.5, 4, 0.5);
        await server.command('clear Alice');
        await put('220 4 2 glowstone', '222 4 2 wooden_pressure_plate');
        check(dropped(await digBy(1700, 220, 4, 2), 348) === Number(fifth), 'glowstone');
        check(dropped(await digBy(2700, 222, 4, 2), 72) === Number(!fifth), 'plate');
    }],
    ['fishing rods stack', async () => {
        await server.command('clear Alice');
        const from = alice.log.length;
        await server.command('give Alice fishing_rod 5');
        await sleep(300);
        check(seen(from, 'set_slot', ({ item }) => item.blockId === 346 && item.itemCount === 5).length > 0 === fifth, 'rods');
        await server.command('clear Alice');
    }],
    ['a falling pig hurts its rider', async () => {
        await put('240 15 2 stone', '240 15 1 stone');
        await server.command('difficulty normal');
        await stand(server, alice, 240.5, 16, 1.5);
        const pig = await alice.next('spawn_entity_living', () => server.command('summon Pig 240.5 16 2.5 {Saddle:1b,NoAI:0b}'));
        await alice.next('attach_entity', () => alice.touch(pig.entityId), ({ vehicleId }) => vehicleId === pig.entityId);
        const from = alice.log.length;
        await put('240 15 2 air', '240 15 1 air');
        await sleep(2200);
        const hurt = seen(from, 'update_health', ({ health }) => health < 20).length > 0;
        check(hurt === !fifth, `rider hurt: ${hurt}`);
        await server.command('difficulty peaceful');
        alice.touch(pig.entityId);
        await sleep(200);
    }],
    ['powered rails push gently', async () => {
        await stand(server, alice, 260.5, 4, 5.5);
        const rails = Array.from({ length: 16 }, (_, idx) => `${260 + idx} 4 2 golden_rail 1`);
        const torches = Array.from({ length: 16 }, (_, idx) => `${260 + idx} 4 1 redstone_torch 5`);
        await put(...torches, ...rails);
        const from = alice.log.length;
        const cart = await alice.next('spawn_entity', () => server.command('summon MinecartRideable 261.5 4.1 2.5 {Motion:[0.05d,0d,0d]}'));
        await sleep(600);
        const speeds = seen(from, 'entity_velocity', ({ entityId }) => entityId === cart.entityId).map(([, data]) => data.velocity?.x ?? data.velocityX);
        check(speeds.includes(fifth ? 704 : 864), `speeds ${speeds}`);
    }],
    ['boats dive deeper', async () => {
        await stand(server, alice, 300.5, 4, 8.5);
        const pool = Array.from({ length: 98 }, (_, idx) => `${297 + idx % 7} ${1 + Math.floor(idx / 49)} ${-3 + Math.floor(idx / 7) % 7} water`);
        const lid = Array.from({ length: 49 }, (_, idx) => `${297 + idx % 7} 3 ${-3 + Math.floor(idx / 7)} water`);
        await put(...pool, ...lid);
        const boat = await alice.next('spawn_entity', () => server.command('summon Boat 300.5 6 0.5'));
        let height = boat.y;
        let lowest = height;
        const from = alice.log.length;
        await sleep(3000);
        for(const [name, data] of alice.log.slice(from).filter(([, data]) => data?.entityId === boat.entityId)) {
            height = name === 'entity_teleport' ? data.y : height + (/move/.test(name) ? data.dY ?? 0 : 0);
            lowest = Math.min(lowest, height);
        }

        const depth = lowest / 32 - 4;
        check(Math.abs(depth - (fifth ? -0.99 : -0.45)) < 0.06, `dived to ${depth}`);
    }],
    ['portals lead nowhere', async () => {
        await stand(server, bob, 280.5, 4, 0.5);
        const from = bob.log.length;
        await put('280 4 0 portal');
        await sleep(5000);
        check(bob.log.slice(from).filter(([name]) => name === 'respawn').length === Number(!fifth), 'trip');
    }],
    ['creepers hold their breath', async () => {
        await stand(server, alice, 320.5, 4, 0.5);
        await server.command('difficulty hard');
        await server.command('gamemode 0 Alice');
        const from = alice.log.length;
        await server.command('summon Creeper 320.5 4 3');
        await sleep(1000);
        check(seen(from, 'explosion', () => true).length === 0, 'too soon');
        await stand(server, alice, 320.5, 60, 50.5);
        await sleep(600);
        await server.command('difficulty hard');
        await stand(server, alice, 320.5, 4, 0.5);
        const back = Date.now();
        await until(() => seen(from, 'explosion', () => true).length, 'a bang');
        const waited = Date.now() - back;
        check(waited < 1050 === fifth, `waited ${waited}`);
    }]
];

const failed = await run(`fifth ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
bob.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
