import { Server, check, run, sleep, until } from './harness.mjs';
import { PROTOCOLS, isFifth, isFourth, isOne } from './old_client.mjs';
import { OldBot, at, stand } from './old_bot.mjs';

const VERSIONS = ['1.7.10', '1.6.4', '1.2.5', '1.1', 'b1.6.6', 'b1.5_01', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.0.2', 'a1.2.6'];
const version = process.argv[2] ?? '1.6.4';
const server = new Server(`fires ${version}`, 25820 + VERSIONS.indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'normal' }
});
server.speaks = PROTOCOLS[version] ? version : '1.7';
await server.start();
const alice = await new OldBot(server, 'Alice').join();

const hasty = isFifth(version);
const spots = (x, count) => Array.from({ length: count }, (_, idx) => [x + idx % 4 * 16, 2 + Math.floor(idx / 4) * 16]);
const type = blocks => server.process.stdin.write(blocks.map(block => `setblock ${block}\n`).join(''));
const changes = (from, x, y, z) => alice.log.slice(from).filter(([name, data]) => name === 'block_change' && at(data, x, y, z)).map(([, data]) => data.type);
const is = async (x, y, z, block) => /Found|Successfully|is there/i.test(await server.command(`testforblock ${x} ${y} ${z} ${block}`, /block|There is|Found|not/i));

async function lightUp(x, blocks) {
    await stand(server, alice, x + 24.5, 4, 24.5);
    const from = alice.log.length;
    type(blocks);

    return from;
}

const scenarios = [
    ['only burns what burned back then', async () => {
        const classic = PROTOCOLS[version] !== undefined;
        const fuels = [['planks', true], ['wool', true], ['red_flower', !classic]];
        const places = spots(4, fuels.length);
        const from = await lightUp(4, places.flatMap(([x, z], idx) => [`${x} 3 ${z} dirt`, `${x} 4 ${z} ${fuels[idx][0]}`, `${x + 1} 4 ${z} fire 5`]));
        await sleep(2300);
        for(const [idx, [name, feeds]] of fuels.entries()) {
            const [x, z] = places[idx];
            const died = changes(from, x + 1, 4, z).includes(0) && await is(x, 4, z, name);
            check(died === !feeds, `${name} died ${died}`);
        }

        type(places.flatMap(([x, z]) => [`${x} 4 ${z} air`, `${x + 1} 4 ${z} air`]));
    }],
    ['keeps its own pace', async () => {
        await sleep(300);
        const places = spots(100, 12);
        const from = await lightUp(100, places.map(([x, z]) => `${x} 4 ${z} fire 5`));
        const begun = Date.now();
        const ends = {};
        await until(() => {
            places.filter(([x, z]) => changes(from, x, 4, z).includes(0)).forEach(place => ends[place] ??= Date.now() - begun);
            return Object.keys(ends).length === places.length;
        }, 'the last fire to end');
        const times = Object.values(ends);
        const spread = Math.max(...times) - Math.min(...times);
        check(spread > 120 === !isOne(version), `ended within ${spread} ms`);
        check(Math.min(...times) < 1200 === hasty, `took ${times[0]} ms`);
    }],
    ['stays on things that burn', async () => {
        const places = spots(200, 12);
        const from = await lightUp(200, places.flatMap(([x, z]) => [`${x} 3 ${z} log`, `${x} 4 ${z} fire 15`]));
        await sleep(hasty ? 300 : 4500);
        const lost = [];
        for(const [x, z] of places) {
            if(!hasty && changes(from, x, 4, z).at(-1) === 0 && await is(x, 3, z, 'log')) {
                lost.push(x);
            }
        }

        check(lost.length === 0, `${lost.length} went out`);
        type(places.flatMap(([x, z]) => [`${x} 4 ${z} air`, `${x} 3 ${z} stone`]));
    }],
    ['burning tnt can leave a flame', async () => {
        const places = spots(300, 12);
        const from = await lightUp(300, places.flatMap(([x, z]) => [`${x} 3 ${z} stone`, `${x + 1} 3 ${z} netherrack`, `${x + 1} 4 ${z} fire`, `${x} 4 ${z} tnt`]));
        await server.command('gamemode 1 Alice');
        await until(async () => {
            for(const [x, z] of places) {
                if(await is(x, 4, z, 'fire')) {
                    return true;
                }
            }

            return false;
        }, 'a flame where tnt was', 15000);
        const lit = alice.log.slice(from).some(([name, data]) => name === 'spawn_entity' && data.type === 50);
        check(lit, 'tnt is lit');
    }],
    ['rain beside a fire puts it out', async () => {
        const places = spots(400, 12);
        await server.command('weather rain');
        await sleep(300);
        const from = await lightUp(400, places.flatMap(([x, z]) => [`${x} 3 ${z} log`, `${x} 5 ${z} stone`, `${x} 4 ${z} fire`]));
        await sleep(2600);
        const out = places.filter(([x, z]) => changes(from, x, 4, z).includes(0)).length;
        await server.command('weather clear');
        check(out === places.length, `${out} went out`);
    }]
];

if(version === '1.7.10') {
    scenarios.push(['bedrock in the end feeds a fire', async () => {
        await server.command('op Alice');
        await server.command('gamemode 1 Alice');
        await alice.next('respawn', () => alice.say('/world end'));
        await sleep(500);
        const from = alice.log.length;
        for(const block of ['60 60 0 bedrock', '60 61 0 fire 15', '64 60 0 stone', '64 61 0 fire 15']) {
            alice.say(`/setblock ${block}`);
        }

        await sleep(4500);
        const types = [60, 64].map(x => changes(from, x, 61, 0));
        check(types[1].includes(0), `stone: ${types[1]}`);
        check(!types[0].includes(0), `bedrock: ${types[0]}`);
        alice.say('/testforblock 60 61 0 fire');
        await until(() => alice.log.slice(from).some(([name, data]) => name === 'chat' && /Success|found the block/i.test(data.message)), 'a fire on bedrock');
    }]);
}

const known = scenarios.filter(([name]) => !isFourth(version) || !name.startsWith('rain'));
const failed = await run(`fires ${version}`, known);
alice.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
