import { Server, Vec3, check, run, sleep, until } from './harness.mjs';

const server = new Server('pistons', 25655);
await server.start();
const alice = await server.bot('Alice');
const at = (x, y, z) => alice.blockAt(new Vec3(x, y, z)).type;

async function fresh(...lines) {
    await server.command('fill -8 4 -8 22 12 8 air');
    await server.command('kill @e[type=Item]');
    await Promise.all(lines.map(line => server.command(line)));
    await sleep(300);
}

const power = on => server.command(`setblock -1 5 0 ${on ? 'redstone_block' : 'air'}`);
await server.command('gamemode 1 Alice');
await server.command('tp Alice 3 6 6');

const failed = await run('pistons', [
    ['twelve blocks move, thirteen do not', async () => {
        await fresh('setblock 0 5 0 piston 5', 'fill 1 5 0 12 5 0 stone');
        await power(true);
        await until(() => at(13, 5, 0) === 1 && at(1, 5, 0) === 34, 'the push');
        await fresh('setblock 0 5 0 piston 5', 'fill 1 5 0 13 5 0 stone');
        await power(true);
        await sleep(400);
        check(at(14, 5, 0) === 0 && at(1, 5, 0) === 1, 'nothing moved');
    }],
    ['a sticky piston pulls back, a plain one does not', async () => {
        for(const [block, left] of [['sticky_piston', 1], ['piston', 0]]) {
            await fresh(`setblock 0 5 0 ${block} 5`, 'setblock 1 5 0 stone');
            await power(true);
            await until(() => at(2, 5, 0) === 1, 'the push');
            await power(false);
            await sleep(500);
            check(at(1, 5, 0) === left && at(2, 5, 0) === 1 - left, block);
        }
    }],
    ['slime carries its neighbours both ways', async () => {
        await fresh('setblock 0 5 0 sticky_piston 5', 'setblock 1 5 0 slime', 'setblock 1 6 0 stone', 'setblock 1 5 1 planks');
        await power(true);
        await until(() => at(2, 5, 0) === 165 && at(2, 6, 0) === 1 && at(2, 5, 1) === 5, 'the push');
        await power(false);
        await until(() => at(1, 5, 0) === 165 && at(1, 6, 0) === 1 && at(1, 5, 1) === 5, 'the pull');
        check(at(2, 6, 0) === 0 && at(2, 5, 1) === 0, 'nothing left behind');
    }],
    ['a player on a pressure plate lights a lamp', async () => {
        await fresh('setblock 4 3 4 redstone_lamp', 'setblock 5 4 4 stone_pressure_plate');
        await server.command('setblock 5 3 4 stone');
        await server.command('tp Alice 5 4 4');
        await until(() => at(5, 4, 4) === 70 && alice.blockAt(new Vec3(5, 4, 4)).metadata === 1, 'the plate');
        await until(() => at(4, 3, 4) === 124, 'the lamp');
        await server.command('tp Alice 3 6 6');
        await until(() => at(4, 3, 4) === 123, 'it goes out');
        await server.command('setblock 4 3 4 grass');
    }],
    ['obsidian stops slime and slime throws mobs', async () => {
        await fresh('setblock 0 5 0 piston 5', 'setblock 1 5 0 slime', 'setblock 1 6 0 obsidian', 'setblock 2 5 0 obsidian');
        await power(true);
        await sleep(400);
        check(at(1, 5, 0) === 165, 'it stayed');
        await fresh('setblock 0 5 0 piston 1', 'setblock 0 6 0 slime', 'summon Pig 0.5 7 0.5');
        const pig = await until(() => Object.values(alice.entities).find(entity => entity.name === 'Pig'), 'the pig');
        await power(true);
        await until(() => pig.position.y > 8.5, 'the throw');
    }]
]);
alice.quit();
await sleep(200);
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
