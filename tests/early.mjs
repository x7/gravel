import { Server, check, near, run, sleep, until } from './harness.mjs';
import { isEarly, isFirst, isOldest, isSixth } from './old_client.mjs';
import { OldBot, at, hold, stack, stand } from './old_bot.mjs';

const version = process.argv[2] ?? 'b1.7.3';
const early = isEarly(version);
const part = Number(process.argv[3] ?? 1);
const server = new Server(`early ${version} ${part}`, 25870 + ['b1.8.1', 'b1.7.3', 'b1.6.6', 'b1.5_01', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.0.2'].indexOf(version) * 2 + part, {
    top: { version, gamemode: 'survival', difficulty: 'normal' }, world: { monsters: true }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

const heard = (bot, from, name, matches) => bot.log.slice(from).filter(([known, data]) => known === name && matches(data));
const type = (...lines) => server.process.stdin.write(`${lines.join('\n')}\n`);
const is = async (x, y, z, block, meta = -1) => {
    return /Found|Successfully|is there/i.test(await server.command(`testforblock ${x} ${y} ${z} ${block} ${meta}`, /block|There is|Found|not/i));
};
const use = (bot, item) => bot.use(-1, 255, -1, -1, item);
const summon = (kind, spot) => alice.next('spawn_entity_living', () => server.command(`summon ${kind} ${spot}`));

async function fight(z) {
    await stand(server, alice, 0.5, 4, z);
    await stand(server, bob, 0.5, 4, z + 2);
    await sleep(3300);
    await hold(server, alice, 'diamond_sword', stack(276));

    return bob.next('update_health', () => alice.touch(bob.id, 1), data => data.health < 20);
}

async function recover() {
    if(!early || !(alice.last('update_health')?.health < 20)) {
        return;
    }

    await hold(server, alice, 'golden_apple', stack(322));
    await alice.next('update_health', () => use(alice, stack(322)), ({ health }) => health === 20);
}

async function lieDown() {
    await server.command('difficulty peaceful');
    await recover();
    await server.command('time set 14000');
    await server.command('difficulty normal');
    const from = alice.log.length;
    await alice.next('bed', () => alice.use(100, 4, 0, 1));

    return from;
}

async function sleepOnce(walls) {
    const from = await lieDown();
    const wakes = ({ entityId, animation }) => entityId === alice.id && animation === 3;
    await alice.next('animation', () => {}, wakes, 9000);
    const { time } = await alice.next('update_time', () => {});
    const night = Math.abs(Number(time)) % 24000 > 12000;
    const hit = heard(alice, from, 'entity_status', data => data.entityId === alice.id && data.entityStatus === 2).length > 0;
    const near = heard(alice, from, 'spawn_entity_living', ({ type, x, z }) => {
        return [51, 52, 54].includes(type) && Math.hypot(x / 32 - 100, z / 32) < 5;
    });
    const haunted = night && near.length > 0;
    check(!night || haunted || hit, 'nobody at the bed');
    check(!haunted || !walls, 'a visitor in a lit room');

    return haunted;
}

async function sleepTimes(count, walls) {
    let haunted = 0;
    for(let idx = 0; idx < count; idx++) {
        haunted += Number(await sleepOnce(walls));
    }

    return haunted;
}

function launched(bot, from, { entityId, objectData }) {
    const pushed = () => heard(bot, from, 'entity_velocity', data => data.entityId === entityId)[0]?.[1].velocity;

    return objectData?.velocity ?? until(pushed, 'its speed');
}

const food = [
    ['food heals at once and wounds never close alone', async () => {
        const { health } = await fight(0.5);
        await sleep(5000);
        check(bob.last('update_health').health === health, 'healed alone');
        const meals = [['cookie', 357, 1], ['bread', 297, 5]].slice(Number(isOldest(version)));
        let now = health;
        for(const [name, id, points] of meals) {
            await hold(server, bob, name, stack(id));
            now = Math.min(20, now + points);
            await bob.next('update_health', () => use(bob, stack(id)), data => data.health === now, 400);
        }
    }],
    ['stew leaves its bowl and cake gives three', async () => {
        const { health } = await fight(4.5);
        if(!isFirst(version)) {
            await server.command('setblock 0 4 8 cake');
            const cake = Math.min(20, health + 3);
            await bob.next('update_health', () => bob.use(0, 4, 8, 1), data => data.health === cake, 400);
        }

        await hold(server, bob, 'mushroom_stew', stack(282));
        await bob.next('set_slot', () => use(bob, stack(282)), ({ slot, item }) => slot === 36 && item.blockId === 281, 400);
    }],
    ['food does not stack', async () => {
        await server.command('clear Alice');
        const from = alice.log.length;
        await server.command('give Alice bread 3');
        await server.command('give Alice cookie 20');
        await sleep(400);
        const counts = id => heard(alice, from, 'set_slot', ({ item }) => item.blockId === id).map(([, { item }]) => item.itemCount);
        check(counts(297).join() === '1,1,1', `bread ${counts(297)}`);
        check(isOldest(version) || counts(357).sort().join() === '4,8,8', `cookies ${counts(357)}`);
        await server.command('clear Alice');
    }],
    ['bows shoot at once for two hearts', async () => {
        await stand(server, alice, 0.5, 4, 20.5);
        await stand(server, bob, 0.5, 4, 24.5);
        await hold(server, bob, 'golden_apple', stack(322));
        use(bob, stack(322));
        await sleep(400);
        await hold(server, alice, 'bow', stack(261));
        await server.command('give Alice arrow 4');
        await sleep(200);
        const before = bob.last('update_health').health;
        const from = bob.log.length;
        const arrow = await bob.next('spawn_entity', () => use(alice, stack(261)), data => data.type === 60, 400);
        const { health } = await until(() => bob.last('update_health').health < before && bob.last('update_health'), 'a hit', 2500);
        check(before - health === 4, `${before} to ${health}`);
        const { z } = await launched(bob, from, arrow);
        near(z / 8000, 1.5, 0.05, 'speed');
    }],
    ['chests, plates and leaves go down the old way', async () => {
        await stand(server, alice, 20.5, 4, 0.5);
        const put = async (name, id, x, y, block) => {
            await hold(server, alice, name, stack(id));

            return alice.next('block_change', () => alice.use(x, y, 2, 1, stack(id)), data => at(data, x, y + 1, 2) && data.type === block);
        };
        check((await put('chest', 54, 20, 3, 54)).metadata === 0, 'chest');
        check((await put('leaves', 18, 22, 3, 18)).metadata === [8, 0][Number(isSixth(version))], 'leaves');
        await server.command('setblock 18 4 2 fence');
        await hold(server, alice, 'stone_pressure_plate', stack(70));
        alice.use(18, 4, 2, 1, stack(70));
        await sleep(400);
        check(await is(18, 5, 2, 'air'), 'plate on a fence');
    }],
    ['skeletons shoot often and slowly', async () => {
        await server.command('time set 14000');
        await stand(server, alice, 40.5, 4, 0.5);
        await hold(server, alice, 'golden_apple', stack(322));
        await summon('Skeleton', '40.5 4 7.5');
        const from = alice.log.length;
        const isOurs = ({ type, x, z }) => type === 60 && Math.hypot(x / 32 - 40.5, z / 32 - 5) < 4;
        const shots = () => heard(alice, from, 'spawn_entity', isOurs);
        const start = await until(() => shots().length > 0 && Date.now(), 'a shot', 8000);
        await until(() => shots().length > 3, 'more shots', 9000);
        type('difficulty peaceful');
        use(alice, stack(322));
        near((Date.now() - start) / 3, 1500, 200, 'pause');
        const speeds = await Promise.all(shots().slice(0, 4).map(([, arrow]) => launched(alice, from, arrow)));
        near(speeds.reduce((sum, { x, y, z }) => sum + Math.hypot(x, y, z), 0) / speeds.length / 8000, 0.6, 0.15, 'speed');
        type('difficulty normal');
    }],
    ['animals wander off for good', async () => {
        await stand(server, alice, 60.5, 4, 0.5);
        const cow = await summon('Cow', '60.5 4 3.5');
        const isCow = ({ type, x, z }) => type === 92 && Math.hypot(x / 32 - 60.5, z / 32 - 3.5) < 8;
        await server.command('setblock 60 4 6 torch 5');
        await stand(server, bob, 260.5, 4, 0.5);
        await stand(server, alice, 260.5, 4, 0.5);
        await sleep(500);
        const from = alice.log.length;
        await stand(server, alice, 60.5, 4, 0.5);
        await sleep(600);
        check(cow.type === 92 && heard(alice, from, 'spawn_entity_living', isCow).length === 0, 'the cow is back');
    }],
    ['has nothing newer', async () => {
        const items = ['melon', 'ender_pearl', 'rotten_flesh', 'beef', 'chicken', 'fence_gate', 'stonebrick', 'iron_bars', 'vine', 'record_blocks'];
        const mobs = ['Enderman', 'CaveSpider', 'Silverfish', 'Villager'];
        const lines = ['gamemode 1 Alice', 'xp 5 Alice', 'effect Alice 1 5', 'enchant Alice 16 1'];
        await server.command('op Alice');
        for(const line of [...items.map(item => `give Alice ${item}`), ...mobs.map(mob => `summon ${mob} 0 4 0`), ...lines]) {
            const refused = ({ message }) => /no item|There is no|unknown|not a mob/i.test(message);
            await alice.next('chat', () => alice.say(`/${line}`), refused);
        }

        const quiet = ['experience', 'spawn_entity_experience_orb', 'entity_effect', 'player_info'];
        check(!alice.log.some(([name]) => quiet.includes(name)), 'newer packets');
    }]
];

const nights = [
    ['beds in the open bring nightmares', async () => {
        bob.leave();
        await stand(server, alice, 101.5, 4, 0.5);
        await until(async () => {
            await server.command('setblock 100 4 0 bed 0');
            await server.command('setblock 100 4 1 bed 8');

            return is(100, 4, 1, 'bed');
        }, 'a bed');
        const haunted = await sleepTimes(10, false);
        check(haunted > 0, 'ten quiet nights');
        console.log(`${haunted} of 10 nights haunted`);
    }],
    ['nobody comes into a lit room', async () => {
        for(let x = 97; x <= 104; x++) {
            for(let z = -3; z <= 4; z++) {
                const wall = x === 97 || x === 104 || z === -3 || z === 4;
                type(`setblock ${x} 7 ${z} stone`, ...wall ? [4, 5, 6].map(y => `setblock ${x} ${y} ${z} stone`) : []);
            }
        }

        type('setblock 98 4 -2 torch 5', 'setblock 103 4 3 torch 5');
        for(const [x, z] of [[98, -2], [98, 3], [103, -2], [103, 3]]) {
            type(`setblock ${x} 8 ${z} torch 5`);
        }

        await sleep(800);
        check(await sleepTimes(4, true) === 0, 'haunted');
    }]
];

const failed = await run(`early ${version}`, [food, nights][part]);
const broken = [...alice.log, ...bob.log].filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
