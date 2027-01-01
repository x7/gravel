import { Server, check, run, sleep } from './harness.mjs';
import { isOldest } from './old_client.mjs';
import { OldBot, stand } from './old_bot.mjs';

const version = process.argv[2] ?? 'b1.3_01';
const third = isOldest(version);
const server = new Server(`third ${version}`, 25860 + Number(third), {
    top: { version, gamemode: 'survival', difficulty: 'easy' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();

const BED = [40, 4, 0];
const seen = (from, name, matches = () => true) => alice.log.slice(from).filter(([known, data]) => known === name && matches(data)).map(([, data]) => data);
const type = (...lines) => lines.forEach(line => server.process.stdin.write(`${line}\n`));

async function silence() {
    const from = alice.log.length;
    alice.use(...BED, 1);
    await sleep(400);
    check(!alice.log.slice(from).some(([name]) => name === 'bed' || name === 'chat'), 'an answer');
}

async function summoned(kind, count) {
    const from = alice.log.length;
    for(let idx = 0; idx < count; idx++) {
        type(`summon ${kind} ${78 + idx % 5} 4 ${3 + idx % 4}`);
    }

    await sleep(800);

    return seen(from, 'spawn_entity_living').map(({ metadata }) => metadata.find(({ key }) => key === 16)?.value);
}

const scenarios = [
    ['things that were not there yet', async () => {
        for(const line of ['give Alice cookie', 'give Alice 95', 'summon Wolf 5 4 5']) {
            const answer = await server.command(line, /./);
            check(/no item|There is no|unknown|not a mob/i.test(answer) === third, answer);
        }
    }],
    ['the game explains beds on its own', async () => {
        type('setblock 40 4 0 bed 0', 'setblock 40 4 1 bed 8');
        await stand(server, alice, 42.5, 4, 0.5);
        await server.command('time set 1000');
        await silence();
        await server.command('time set 14000');
        await stand(server, alice, 44.5, 4, 0.5);
        await silence();
    }],
    ['sheep come in fewer colors', async () => {
        await stand(server, alice, 80.5, 4, 0.5);
        const colors = new Set(await summoned('Sheep', 260));
        check([0, 7, 8, 15].every(color => colors.has(color)), [...colors].join());
        check(colors.has(12) === !third, `brown ${colors.has(12)}`);
        type('kill @e[type=Sheep]');
    }],
    ['slimes keep their size to themselves', async () => {
        const sizes = await summoned('Slime', 5);
        check(sizes.length === 5 && sizes.every(size => (size === undefined) === third), `sizes ${sizes}`);
    }]
];

const failed = await run(`third ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
