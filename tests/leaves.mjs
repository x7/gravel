import { Server, check, run, sleep } from './harness.mjs';
import { PROTOCOLS } from './old_client.mjs';
import { OldBot, stand } from './old_bot.mjs';

const VERSIONS = ['1.7.10', '1.6.4', '1.2.5', 'b1.8.1', 'b1.7.3', 'b1.5_01', 'b1.4_01', 'b1.2_01', 'b1.1_02', 'b1.0.2'];
const version = process.argv[2] ?? 'b1.0.2';
const server = new Server(`leaves ${version}`, 25910 + VERSIONS.indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'peaceful' }
});
server.speaks = PROTOCOLS[version] ? version : '1.7';
await server.start();
const alice = await new OldBot(server, 'Alice').join();
await stand(server, alice, 8.5, 4, 8.5);

const remembers = version.startsWith('b1.0');
const is = async (x, y, z, block) => /Found|Successfully|is there/i.test(await server.command(`testforblock ${x} ${y} ${z} ${block}`, /block|There is|Found|not/i));
const rows = [[3, 1], [3, 6], [3, 11]];
const heights = { untouched: 6, holed: 13, held: 20, cut: 27 };

async function put(x, y, z, block) {
    await server.command(`setblock ${x} ${y} ${z} ${block}`, /block/i);
}

function clump([x, z], y) {
    return Array.from({ length: 8 }, (_, idx) => [x + idx % 2, y + (idx >> 2), z + (idx >> 1) % 2]);
}

const line = ([x, z], y) => Array.from({ length: 8 }, (_, idx) => [x + idx, y, z]);

async function left(spots) {
    let count = 0;
    for(const spot of spots) {
        count += Number(await is(...spot, 'leaves'));
    }

    return count;
}

const clumps = y => rows.flatMap(row => clump(row, y));
const held = remembers ? 3 : 4;

for(const [x, z] of rows) {
    await put(x - 1, heights.held, z, 'log');
}

for(const spot of [...clumps(heights.untouched), ...clumps(heights.holed), ...clumps(heights.cut), ...rows.flatMap(row => line(row, heights.held))]) {
    await put(...spot, 'leaves');
}

for(const [x, z] of rows) {
    await put(x, heights.holed, z, 'air');
    for(const spot of [[x + 7, heights.held + 2, z], [x + 4, heights.cut, z]]) {
        await put(...spot, 'log');
        await put(...spot, 'air');
    }
}

await sleep(45000);

const scenarios = [
    ['leaves without a log stay until something is cut', async () => {
        const count = await left(clumps(heights.untouched));
        check(remembers ? count < 18 : count === 24, `${count} left`);
    }],
    ['a cut log lets the leaves around it rot', async () => {
        const count = await left(clumps(heights.cut));
        check(count < 20, `${count} left`);
    }],
    ['a missing leaf lets the others rot', async () => {
        const count = await left(clumps(heights.holed));
        check(count < 18, `${count} left`);
    }],
    ['a log holds the leaves near it', async () => {
        const near = rows.flatMap(row => line(row, heights.held).slice(0, held));
        const far = rows.flatMap(row => line(row, heights.held).slice(held));
        const counts = [await left(near), await left(far)];
        check(counts[0] === near.length && counts[1] < far.length, counts);
    }]
];

const failed = await run(`leaves ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
