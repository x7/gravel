import { Server, check, run, sleep, until } from './harness.mjs';
import { isSecond } from './old_client.mjs';
import { OldBot, at, hold, loneChunk, stack, stand } from './old_bot.mjs';

const version = process.argv[2] ?? 'b1.2_01';
const second = isSecond(version);
const server = new Server(`second ${version}`, 25900 + Number(second), {
    top: { version, gamemode: 'survival', difficulty: 'normal' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();

const type = (...lines) => lines.forEach(line => server.process.stdin.write(`${line}\n`));
const seen = (from, name, matches = () => true) => alice.log.slice(from).filter(([known, data]) => known === name && matches(data)).map(([, data]) => data);
const became = (from, spot, id) => seen(from, 'block_change', data => at(data, ...spot) && data.type === id).length > 0;

async function dig(spot, ms) {
    const from = alice.log.length;
    alice.dig(0, ...spot);
    await sleep(ms);
    alice.dig(2, ...spot);
    await sleep(200);

    return became(from, spot, 0);
}

const scenarios = [
    ['beds and repeaters are not there yet', async () => {
        for(const item of ['bed', 'repeater']) {
            const answer = await server.command(`give Alice ${item}`, /./);
            check(/no item|There is no|unknown/i.test(answer) === second, answer);
        }
    }],
    ['blocks break while the game keeps digging', async () => {
        const spot = [20, 4, 0];
        type('setblock 20 4 0 dirt');
        await server.command('clear Alice');
        await stand(server, alice, 20.5, 4, 2.5);
        check(!await dig(spot, 300), 'dirt broke too soon');
        check(await dig(spot, 1100), 'dirt did not break');
    }],
    ['saying that a block is done is not enough', async () => {
        type('setblock 24 4 0 dirt');
        await stand(server, alice, 24.5, 4, 2.5);
        const from = alice.log.length;
        const send = status => alice.client.write('block_dig', { status, location: { x: 24, y: 4, z: 0 }, face: 1 });
        send(0);
        await sleep(1100);
        send(second ? 3 : 2);
        await sleep(300);
        check(became(from, [24, 4, 0], 0) === !second, 'it broke');
        check(!second || became(from, [24, 4, 0], 3), 'the block was not shown again');
    }],
    ['squids give milk', async () => {
        await stand(server, alice, 30.5, 4, 0.5);
        const from = alice.log.length;
        type('summon Squid 32.5 4 0.5');
        const squid = await until(() => seen(from, 'spawn_entity_living', data => data.type === 94)[0], 'a squid');
        await hold(server, alice, 'bucket', stack(325));
        alice.touch(squid.entityId);
        await sleep(300);
        check((alice.slots['0:36']?.blockId === 335) === second, JSON.stringify(alice.slots['0:36']));
    }],
    ['there is one kind of slab', async () => {
        await stand(server, alice, 50.5, 4, 2.5);
        await hold(server, alice, 'diamond_pickaxe', stack(278));
        const from = alice.log.length;
        type('setblock 50 4 0 stone_slab 3');
        await sleep(150);
        check(await dig([50, 4, 0], 900), 'the slab did not break');
        const [drop] = seen(from, 'spawn_item');
        check(drop?.item.itemDamage === [3, 0][Number(second)], JSON.stringify(drop));
    }],
    ['chunks are saved the old way', async () => {
        await stand(server, alice, -20.5, 4, 38.5);
        await server.command('setblock -20 4 40 gold_block');
        alice.leave();
        await sleep(600);
        check(await server.stop() === 0, 'clean stop');
        const load = () => loneChunk(server, 'world', -2, 2).Blocks;
        const idx = (12 * 16 + 8) * 128 + 4;
        check(second ? (load()[idx] & 255) === 41 : !attempt(load), 'the chunk file');
        await server.start();
        const bob = await new OldBot(server, 'Bob').join();
        await stand(server, bob, -20.5, 4, 38.5);
        const answer = await server.command('testforblock -20 4 40 gold_block', /Found|Successfully|is there|not|block/i);
        check(/Found|Successfully|is there/i.test(answer), answer);
        bob.leave();
        await sleep(300);
    }]
];

function attempt(action) {
    try {
        return action();
    } catch {
        return null;
    }
}

const failed = await run(`second ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
