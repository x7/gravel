import { Server, check, run, sleep, until } from './harness.mjs';
import { isSixth } from './old_client.mjs';
import { OldBot, at, hold, stack, stand } from './old_bot.mjs';

const version = process.argv[2] ?? 'b1.6.6';
const sixth = isSixth(version);
const server = new Server(`sixth ${version}`, 25790 + Number(sixth), {
    top: { version, gamemode: 'survival', difficulty: 'peaceful' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();

const seen = (from, name, matches) => alice.log.slice(from).filter(([known, data]) => known === name && matches(data));
const is = async (x, y, z, block, meta = -1) => {
    return /Found|Successfully|is there/i.test(await server.command(`testforblock ${x} ${y} ${z} ${block} ${meta}`, /block|There is|Found|not/i));
};
const summon = (kind, spot) => alice.next('spawn_entity_living', () => server.command(`summon ${kind} ${spot}`));
const dropped = (from, id) => seen(from, 'spawn_item', ({ item }) => item.blockId === id).length;
const put = async (...blocks) => {
    for(const block of blocks) {
        await server.command(`setblock ${block}`);
    }

    await sleep(250);
};

async function tap(x, y, z, pause = 400) {
    const from = alice.log.length;
    alice.dig(0, x, y, z);
    await sleep(pause);

    return from;
}

async function build(name, id, x, y, z, damage = 0) {
    await hold(server, alice, damage ? `${name} 1 ${damage}` : name, stack(id, 1, damage));
    alice.use(x, y, z, 1, stack(id, 1, damage));
    await sleep(350);

    return [x, y + 1, z];
}

const scenarios = [
    ['a slap takes the wool off a sheep, once', async () => {
        await stand(server, alice, 0.5, 4, 0.5);
        for(let idx = 0; idx < 4; idx++) {
            const sheep = await summon('Sheep', '0.5 4 2.5');
            const counts = [];
            for(let hit = 0; hit < 2; hit++) {
                const from = alice.log.length;
                alice.touch(sheep.entityId, 1);
                await sleep(700);
                counts.push(dropped(from, 35));
            }

            const wool = sixth ? counts[0] >= 1 && counts[0] <= 3 : counts[0] === 0;
            check(wool && counts[1] === 0, `wool ${counts}`);
        }
    }],
    ['a snowball takes wool too, even from a hurt sheep', async () => {
        for(const fire of [0, 200]) {
            const x = fire / 10 - 19.5;
            await stand(server, alice, x, 4, 0.5);
            await hold(server, alice, 'snowball', stack(332));
            const from = alice.log.length;
            await summon('Sheep', `${x} 4 3.5 {Fire:${fire}s,NoAI:1b}`);
            await sleep(fire && 1100);
            alice.move(x, 4, 0.5);
            alice.use(-1, 255, -1, 255, stack(332));
            await sleep(900);
            check(dropped(from, 35) > 0 === sixth, `wool with fire ${fire}`);
        }
    }],
    ['a sheep that dies alone keeps its wool', async () => {
        const sheep = await summon('Sheep', '0.5 34 2.5');
        const from = alice.log.length;
        const died = ({ entityId, entityStatus }) => entityId === sheep.entityId && entityStatus === 3;
        await until(() => seen(from, 'entity_status', died).length, 'its end');
        await sleep(300);
        check(dropped(from, 35) === Number(!sixth), 'wool');
    }],
    ['tnt burns as soon as it is dug', async () => {
        await stand(server, alice, -39.5, 4, 0.5);
        await put('-40 4 3 tnt');
        const from = await tap(-40, 4, 3);
        const lit = seen(from, 'spawn_entity', ({ type }) => type === 50).length;
        check(lit === Number(sixth), `${lit} lit`);
        check(dropped(from, 46) === Number(!sixth), 'dropped');
    }],
    ['flint lights the spot above tnt', async () => {
        await stand(server, alice, -79.5, 4, 0.5);
        await put('-80 4 3 tnt');
        const from = alice.log.length;
        await hold(server, alice, 'flint_and_steel', stack(259));
        alice.use(-80, 4, 3, 1, stack(259));
        await sleep(150);
        check(seen(from, 'block_change', data => at(data, -80, 5, 3) && data.type === 51).length === Number(sixth), 'fire');
        await put('-80 5 3 air', '-80 4 3 air');
    }],
    ['webs come off at a touch', async () => {
        await stand(server, alice, 28.5, 4, 0.5);
        await server.command('clear Alice');
        await put('28 4 3 web');
        const from = await tap(28, 4, 3);
        check(await is(28, 4, 3, 'air') === sixth, 'web');
        check(dropped(from, 30) === Number(sixth), 'drop');
    }],
    ['a web over the eyes chokes', async () => {
        await stand(server, alice, 32.5, 4, 0.5);
        await server.command('difficulty normal');
        const from = alice.log.length;
        await put('32 5 0 web');
        await sleep(1600);
        check(seen(from, 'update_health', ({ health }) => health < 20).length > 0 === sixth, 'choking');
        await put('32 5 0 air');
        await server.command('difficulty peaceful');
    }],
    ['nothing stands on a fence', async () => {
        await stand(server, alice, 36.5, 4, 0.5);
        for(const [name, id, x] of [['fence', 85, 35], ['torch', 50, 36], ['redstone_torch', 76, 37]]) {
            await put(`${x} 4 3 fence`);
            check(await is(...await build(name, id, x, 4, 3), 'air') === sixth, name);
        }

        check(await is(...await build('fence', 85, 38, 3, 3), 'fence'), 'on the ground');
    }],
    ['leaves forget their kind', async () => {
        await stand(server, alice, 40.5, 4, 0.5);
        const spot = await build('leaves', 18, 40, 3, 3, 1);
        check(await is(...spot, 'leaves', sixth ? 0 : 9), 'kind');
    }],
    ['dust only feeds a repeater head-on', async () => {
        await stand(server, alice, 44.5, 4, 0.5);
        await put('44 4 4 unpowered_repeater 0', '44 4 5 redstone_wire', '43 4 5 redstone_wire', '45 4 5 redstone_wire', '46 4 5 redstone_torch 5');
        await sleep(500);
        check(await is(44, 4, 5, 'redstone_wire', 14), 'dust');
        check(await is(44, 4, 4, 'powered_repeater') !== sixth, 'passing by');
        await put('43 4 5 air', '45 4 5 air', '46 4 5 air', '44 4 6 redstone_wire', '44 4 7 redstone_torch 5');
        await sleep(500);
        check(await is(44, 4, 4, 'powered_repeater'), 'head-on');
    }],
    ['squids stay', async () => {
        await stand(server, alice, 60.5, 4, 0.5);
        await summon('Squid', '60.5 4 3.5');
        await stand(server, alice, 260.5, 4, 0.5);
        await sleep(500);
        const from = alice.log.length;
        await stand(server, alice, 60.5, 4, 0.5);
        await sleep(700);
        check(seen(from, 'spawn_entity_living', ({ type }) => type === 94).length === Number(sixth), 'squid');
    }],
    ['pistons and shears come later', async () => {
        await server.command('op Alice');
        for(const name of ['piston', 'sticky_piston', 'shears']) {
            const refused = ({ message }) => /no item|There is no/i.test(message) === sixth;
            await alice.next('chat', () => alice.say(`/give Alice ${name}`), refused);
        }
    }]
];

const failed = await run(`sixth ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
