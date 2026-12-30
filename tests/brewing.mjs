import { Server, Vec3, check, run, sleep, until } from './harness.mjs';

const server = new Server('brewing', 25633);
await server.start();
const alice = await server.bot('Alice');

const failed = await run('brewing', [
    ['nether wart and sugar make a speed potion', async () => {
        await server.command('setblock 2 4 2 brewing_stand');
        await server.command('tp Alice 1 4 1');
        for(const item of ['373 1 0', '372 1', '353 1']) {
            await server.command(`give Alice ${item}`);
        }

        await sleep(400);
        const stand = await alice.openBlock(alice.blockAt(new Vec3(2, 4, 2)));
        const move = async (type, slot) => {
            const from = stand.slots.findIndex((item, idx) => idx > 3 && item?.type === type);
            check(from > 0, `has item ${type}`);
            await alice.clickWindow(from, 0, 0);
            await alice.clickWindow(slot, 0, 0);
        };
        await move(373, 0);
        await move(372, 3);
        await until(() => stand.slots[0]?.metadata === 16, 'an awkward potion', 23000);
        await move(353, 3);
        await until(() => (stand.slots[0]?.metadata & 15) === 2, 'a speed potion', 23000);
    }]
]);
alice.quit();
await sleep(200);
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
