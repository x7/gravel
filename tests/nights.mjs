import { Server, run, sleep, until } from './harness.mjs';

const server = new Server('nights', 25653, { top: { gamemode: 'creative' }, world: { monsters: true } });
await server.start();
const alice = await server.bot('Alice');
const type = line => server.process.stdin.write(`${line}\n`);

const zombies = async () => {
    const answer = await server.command('testfor @e[type=Zombie]', /Found|Nobody/);
    const [, count] = answer.match(/Found (\d+) targets/) ?? [];

    return Number(count ?? 0);
};

const scenarios = [
    ['zombies besiege a big village at midnight', async () => {
        await server.command('time set 6000');
        await server.command('tp Alice 0 4 0');
        for(let x = -6; x < 6; x += 1) {
            type(`setblock ${x} 4 8 wooden_door 0`);
            type(`setblock ${x} 5 8 wooden_door 8`);
        }

        for(let idx = 0; idx < 20; idx += 1) {
            type(`summon Villager ${idx % 5} 4 ${10 + Math.floor(idx / 5)}`);
        }

        await server.command('kill @e[type=Zombie]');
        await until(async () => {
            type('kill @e[type=Zombie]');
            type('time set 17999');
            await sleep(600);
            if(await zombies() < 4) {
                return false;
            }

            await sleep(1800);

            return await zombies() >= 14;
        }, 'a siege', 50000);
    }],
];

const failed = await run('nights', scenarios);
alice.quit();
await server.stop();
process.exit(failed ? 1 : 0);
