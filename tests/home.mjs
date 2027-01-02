import { Server, check, run, sleep } from './harness.mjs';
import { OldBot, speakLike, stand } from './old_bot.mjs';
import { PROTOCOLS, isBeta, isFifth, isFour, isOldest, isOne, isSecond, isTwo } from './old_client.mjs';

const VERSIONS = ['1.7.10', '1.4.7', '1.2.5', '1.0', 'b1.8.1', 'b1.6.6', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.0.2', 'a1.2.6'];
const version = process.argv[2] ?? VERSIONS[0];
const ancient = Boolean(PROTOCOLS[version]);
const beta = isBeta(version);
const RESPAWN = { payload: Number(ancient) };
const REACH = isTwo(version) || isOne(version) ? 10 : 5;
const server = new Server(`home ${version}`, 25890 + VERSIONS.indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'easy' }
});
server.speaks = ancient ? version : '1.7';
speakLike(version);
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();

const type = (...lines) => lines.forEach(line => server.process.stdin.write(`${line}\n`));
const distance = (x, z) => Math.hypot(alice.pos.x - x, alice.pos.z - z);

async function makeBed(x) {
    await server.command(`setblock ${x} 4 0 bed 0`);
    await server.command(`setblock ${x} 4 1 bed 8`);
    await server.command('time set 14000');
    await stand(server, alice, x + 2.5, 4, 0.5);
}

const lieDown = x => alice.next('bed', () => alice.use(x, 4, 0, 1), ({ entityId }) => entityId === alice.id);

async function dieAndReturn() {
    await alice.next('update_health', () => server.command('kill Alice'), ({ health }) => health <= 0);
    await alice.next('position', () => alice.client.write('client_command', RESPAWN));
}

const scenarios = [
    ['stands exactly on the ground', async () => {
        const { y, stance } = await alice.next('position', () => server.command('tp Alice 0.5 4 0.5'));
        check(!ancient || Math.abs(y - stance - Math.fround(1.62)) < 1e-12, `${y - stance}`);
    }],
    ['people land around the spawn', async () => {
        const spots = [];
        for(let idx = 0; idx < 12; idx++) {
            await dieAndReturn();
            spots.push([alice.pos.x - 0.5, alice.pos.z - 0.5]);
        }

        const edges = [Math.min(...spots.flat()), Math.max(...spots.flat())];
        check(new Set(spots.map(String)).size > 6, `spots ${spots.join(' ')}`);
        check(edges[0] >= -REACH && edges[1] < REACH && edges[1] - edges[0] > REACH, `edges ${edges}`);
    }],
    ['old games never stand on an even spot', async () => {
        for(const [x, z] of [[0.5, 0.5], [8.5, -8.5], [-3.5, 4.5]]) {
            await alice.next('position', () => server.command(`tp Alice ${x} 6 ${z}`));
            const shift = [alice.pos.x - x, alice.pos.z - z];
            const uneven = shift.every(by => by > 0 && by < 0.05) && shift[0] !== shift[1];
            check(uneven === isFifth(version) && distance(x, z) < 0.05, `off by ${shift}`);
        }
    }],
    ['monsters nearby keep people awake only since 1.0', async () => {
        await makeBed(40);
        await server.command('summon Zombie 46.5 4 1.5 {NoAI:1}');
        const from = alice.log.length;
        alice.use(40, 4, 0, 1);
        await sleep(400);
        const answers = alice.log.slice(from).filter(([name]) => name === 'bed' || name === 'chat');
        const refused = answers.some(([, { message }]) => /monsters/.test(message));
        check(answers.length > 0 && refused === !beta, JSON.stringify(answers));
        await server.command('difficulty peaceful');
        await dieAndReturn();
    }],
    ['a night cut short leaves the old home', async () => {
        await server.command('difficulty easy');
        await makeBed(60);
        await stand(server, bob, 62.5, 4, 1.5);
        await sleep(3200);
        await lieDown(60);
        await alice.next('animation', () => bob.touch(alice.id, 1), ({ entityId, animation }) => entityId === alice.id && animation > 1);
        await dieAndReturn();
        check(distance(0.5, 0.5) < 20, `woke up at ${JSON.stringify(alice.pos)}`);
    }],
    ['a whole night makes a home', async () => {
        await server.command('difficulty peaceful');
        bob.leave();
        await makeBed(80);
        await lieDown(80);
        await alice.next('animation', () => {}, ({ entityId, animation }) => entityId === alice.id && animation > 1, 9000);
        await dieAndReturn();
        const home = distance(79.5, 0.5) < 0.05;
        check(home === !isOldest(version), `woke up at ${JSON.stringify(alice.pos)}`);
    }]
];

const failed = await run(`home ${version}`, isSecond(version) ? scenarios.slice(0, 3) : scenarios);
const broken = [...alice.log, ...bob.log].filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
