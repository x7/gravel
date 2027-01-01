import { Server, check, run, sleep } from './harness.mjs';
import { isFourth } from './old_client.mjs';
import { OldBot, hold, stack, stand } from './old_bot.mjs';

const version = process.argv[2] ?? 'b1.4_01';
const fourth = isFourth(version);
const server = new Server(`fourth ${version}`, 25850 + Number(fourth), {
    top: { version, gamemode: 'survival', difficulty: 'peaceful' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

const seen = (from, name, matches = () => true) => alice.log.slice(from).filter(([known, data]) => known === name && matches(data)).map(([, data]) => data);
const dropped = (from, id) => seen(from, 'spawn_item', ({ item }) => item.blockId === id).map(({ item }) => item);
const is = async (x, y, z, block, meta = -1) => {
    return /Found|Successfully|is there/i.test(await server.command(`testforblock ${x} ${y} ${z} ${block} ${meta}`, /block|There is|Found|not/i));
};
const put = async (...blocks) => {
    blocks.forEach(block => server.process.stdin.write(`setblock ${block}\n`));
    await sleep(300);
};

async function build(name, id, x, y, z, face = 1, damage = 0) {
    await hold(server, alice, damage ? `${name} 1 ${damage}` : name, stack(id, 1, damage));
    alice.use(x, y, z, face, stack(id, 1, damage));
    await sleep(300);
}

async function digOut(x, y, z, wait = 300) {
    alice.dig(0, x, y, z);
    await sleep(wait);
    alice.dig(2, x, y, z);
    await sleep(300);
}

const scenarios = [
    ['names and words with odd letters arrive whole', async () => {
        bob.say('grüße');
        await alice.next('chat', () => bob.say('hello there'), ({ message }) => message.endsWith('hello there'));
        check(seen(0, 'chat', ({ message }) => message.endsWith('grüße')).length === 1, 'chat');
        check(seen(0, 'named_entity_spawn', ({ playerName }) => playerName === 'Bob').length === 1, 'name');
        await put('4 4 2 standing_sign 0');
        await hold(server, alice, 'sign', stack(323));
        await stand(server, alice, 0.5, 4, 0.5);
        alice.use(0, 3, 2, 1, stack(323));
        await sleep(200);
        const text = { text1: 'one', text2: 'zwölf', text3: '', text4: 'four' };
        const shown = await alice.next('update_sign', () => alice.client.write('update_sign', { location: { x: 0, y: 4, z: 2 }, ...text }));
        check(shown.text1 === 'one' && shown.text2 === 'zwölf', `sign ${JSON.stringify(shown)}`);
    }],
    ['things that were not there yet', async () => {
        for(const [idx, block] of ['golden_rail', 'detector_rail', 'web'].entries()) {
            await put(`${20 + idx} 4 2 ${block}`);
            check(await is(20 + idx, 4, 2, 'air') === fourth, block);
        }
    }],
    ['ladders are dear', async () => {
        await stand(server, alice, 40.5, 4, 0.5);
        await put('40 4 2 crafting_table');
        await hold(server, alice, 'stick 7', stack(280, 7));
        await alice.next('open_window', () => alice.use(40, 4, 2, 1));
        await alice.click(37, stack(280, 7));
        for(const slot of [1, 3, 4, 5, 6, 7, 9]) {
            await alice.click(slot, undefined, 1);
        }

        await sleep(300);
        check(alice.slots[`${alice.window}:0`]?.itemCount === [2, 1][Number(fourth)], `ladders ${JSON.stringify(alice.slots[`${alice.window}:0`])}`);
        alice.close();
    }],
    ['there is one kind of sapling', async () => {
        await stand(server, alice, 60.5, 4, 0.5);
        await build('sapling', 6, 60, 3, 2, 1, 1);
        check(await is(60, 4, 2, 'sapling', Number(!fourth)), 'planted');
        const from = alice.log.length;
        await digOut(60, 4, 2);
        check(dropped(from, 6)[0]?.itemDamage === Number(!fourth), 'dug up');
        await put('62 4 2 sapling 1', '64 4 2 sapling 1');
    }],
    ['only farmers get seeds', async () => {
        const fields = Array.from({ length: 14 }, (_, idx) => `${80 + idx} 4 2`);
        await stand(server, alice, 86.5, 4, 0.5);
        await put(...fields.map(field => field.replace(' 4 ', ' 3 ') + ' farmland 7'), ...fields.map(field => `${field} wheat 7`));
        let from = alice.log.length;
        await put(...fields.map(field => `${field} air 0 destroy`));
        check(dropped(from, 296).length === 14, 'wheat');
        check(dropped(from, 295).length > 0 === !fourth, 'seeds without a player');
        await put(...fields.map(field => `${field} wheat 7`));
        from = alice.log.length;
        for(let x = 83; x < 90; x++) {
            await digOut(x, 4, 2, 50);
        }

        check(dropped(from, 295).length > 0, 'seeds for a player');
    }],
    ['water takes anything', async () => {
        await stand(server, alice, 120.5, 4, 0.5);
        for(const [idx, [name, id, always]] of [['cactus', 81, false], ['yellow_flower', 37, false], ['rail', 66, false], ['torch', 50, true]].entries()) {
            const x = 118 + idx * 2;
            await put(`${x + 1} 4 2 stone`, `${x - 1} 4 2 stone`, `${x} 4 3 stone`, `${x} 4 1 stone`, `${x} 3 2 water`, `${x} 2 2 water`);
            await hold(server, alice, name, stack(id));
            await put(`${x} 4 2 water`);
            alice.use(x, 4, 3, 2, stack(id));
            await sleep(300);
            check(await is(x, 4, 2, name) === (fourth || always), name);
        }
    }],
    ['pumpkins look away', async () => {
        await stand(server, alice, 140.5, 4, 0.5);
        await build('pumpkin', 86, 140, 3, 2);
        check(await is(140, 4, 2, 'pumpkin', [2, 0][Number(fourth)]), 'pumpkin');
    }],
    ['it never rains', async () => {
        const from = alice.log.length;
        const answer = await server.command('weather rain', /./);
        await server.command('toggledownfall', /./);
        await sleep(300);
        check(seen(from, 'game_state_change').length > 0 === !fourth, `rain: ${answer}`);
    }],
    ['currents are weak', async () => {
        await stand(server, alice, 170.5, 4, 0.5);
        const walls = Array.from({ length: 12 }, (_, idx) => [`${165 + idx} 4 2 stone`, `${165 + idx} 4 4 stone`]).flat();
        await put(...walls, '164 4 3 stone', '165 4 3 water');
        await sleep(2200);
        const from = alice.log.length;
        const thing = await alice.next('spawn_item', () => server.command('summon Item 167.5 4.3 3.5 {Item:{id:"minecraft:stone",Count:1b}}'));
        await sleep(1600);
        let { x } = thing;
        seen(from, 'entity_teleport', ({ entityId }) => entityId === thing.entityId).forEach(data => x = data.x);
        const moved = alice.log.slice(from).filter(([name, data]) => data?.entityId === thing.entityId && data.dX).reduce((sum, [, { dX }]) => sum + dX, 0);
        const far = (x - thing.x + moved) / 32;
        check(far > [0.45, 0.08][Number(fourth)] && far < [2, 0.35][Number(fourth)], `drift ${far}`);
    }],
    ['burning pigs stay raw', async () => {
        await stand(server, alice, 200.5, 4, 0.5);
        const from = alice.log.length;
        for(let idx = 0; idx < 8; idx++) {
            await server.command(`summon Pig ${198 + idx}.5 4 4.5 {Fire:200s,Health:1s,HealF:1f}`);
        }

        await sleep(3500);
        const [raw, cooked] = [319, 320].map(id => dropped(from, id).length);
        check(raw > 0 === fourth && cooked > 0 === !fourth, `raw ${raw}, cooked ${cooked}`);
    }],
    ['nobody minds flying', async () => {
        await stand(server, bob, 220.5, 30, 0.5);
        clearInterval(bob.walking);
        for(let idx = 0; idx < 130; idx++) {
            bob.move(220.5, 30, 0.5, false);
            await sleep(50);
        }

        check(bob.log.some(([name]) => name === 'kick_disconnect') === !fourth, 'kick');
    }],
    ['a kick says why', async () => {
        const carl = await new OldBot(server, 'Carl').join();
        const { reason } = await carl.next('kick_disconnect', () => server.command('kick Carl too noisy'));
        carl.leave();
        check(/too noisy/.test(reason), reason);
    }]
];

const failed = await run(`fourth ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
bob.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
